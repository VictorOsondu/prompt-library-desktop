import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function inspectWorkflow(text, pins) {
    const problems = [];
    for (const line of text.split('\n').filter(line => !line.trimStart().startsWith('#') && /\buses[\"']?\s*:/.test(line))) {
        if (!/^\s*(?:-\s+)?uses:\s*[^\s#]+/.test(line)) problems.push('Use the standard block syntax for action steps so their identities can be checked.');
    }
    const actions = [...text.matchAll(/^\s*(?:-\s+)?uses:\s*([^\s#]+)/gm)].map(match => match[1]);
    const known = new Map(pins.actions.map(action => [action.repository.toLowerCase(), action.sha]));
    for (const action of actions) {
        if (action.startsWith('./')) continue;
        const match = /^([^@]+)@([a-f0-9]{40})$/.exec(action);
        if (!match || known.get(match[1].toLowerCase()) !== match[2]) problems.push(`Action needs a verified immutable pin: ${action}`);
    }
    const count = repository => actions.filter(action => action.toLowerCase().startsWith(`${repository.toLowerCase()}@`)).length;
    const nodeFiles = [...text.matchAll(/^\s*node-version-file:\s*['"]?\.node-version['"]?\s*$/gm)].length;
    if (count('actions/setup-node') !== nodeFiles || /^\s*node-version:/m.test(text)) problems.push('Every setup-node step must use .node-version.');
    const rust = [...text.matchAll(/^\s*toolchain:\s*['"]?([\d.]+)['"]?\s*$/gm)].map(match => match[1]);
    if (count('dtolnay/rust-toolchain') !== rust.length || rust.some(version => version !== pins.rust)) problems.push('Every Rust setup must use the exact reviewed toolchain.');
    if (/npm install|npx\s/.test(text)) problems.push('Use locked browser tooling; floating npm/npx installs are forbidden in workflows.');
    for (const line of text.split('\n').filter(line => /cargo install\s/.test(line))) {
        const match = /cargo install (tauri-cli|cargo-cyclonedx|cargo-audit)(?=\s|$)/.exec(line);
        const expected = { 'tauri-cli': pins.tauriCli, 'cargo-cyclonedx': pins.cyclonedx, 'cargo-audit': pins.cargoAudit }[match?.[1]];
        if (!match || !line.includes('--locked') || line.match(/--version\s+(\S+)/)?.[1] !== expected) problems.push(`Cargo build tool needs a reviewed exact version: ${line.trim()}`);
    }
    if (count('tauri-apps/tauri-action') && !/^\s*tauriScript: cargo tauri\s*$/m.test(text)) problems.push('Tauri must use the explicitly installed CLI.');
    if (count('tauri-apps/tauri-action') && !new RegExp(`cargo install tauri-cli --locked --version ${pins.tauriCli.replaceAll('.', '\\.')}\\s*$`, 'm').test(text)) problems.push('The release must install the pinned Tauri CLI before building.');
    if (count('tauri-apps/tauri-action') && !/^\s*args:.* -- --locked\s*$/m.test(text)) problems.push('Release builds must pass --locked to Cargo.');
    return problems;
}

export function inspectBrowserPackage(manifest, lock, expected) {
    const problems = [];
    if (manifest.devDependencies?.playwright !== expected) problems.push('Playwright must use the exact reviewed version.');
    if (lock.packages?.['']?.devDependencies?.playwright !== expected) problems.push('Browser manifest and lockfile disagree.');
    for (const name of ['playwright', 'playwright-core']) {
        const entry = lock.packages?.[`node_modules/${name}`];
        if (entry?.version !== expected || !/^sha512-/.test(entry?.integrity || '')) problems.push(`Missing locked version/integrity for ${name}.`);
    }
    return problems;
}

export function inspectReleaseSourceWorkflow(text) {
    const blocks = [...text.matchAll(/^  ([a-z][a-z0-9_-]*):\s*\n([\s\S]*?)(?=^  [a-z][a-z0-9_-]*:\s*\n|(?![\s\S]))/gm)];
    const jobs = new Map(blocks.map(match => [match[1], match[2]]));
    const problems = [];
    const resolver = jobs.get('resolve') || '';
    if (!resolver.includes('ref: ${{ github.sha }}') || !resolver.includes('fetch-depth: 0') ||
        !resolver.includes('run: node scripts/release-source.mjs resolve') ||
        !resolver.includes('commit: ${{ steps.source.outputs.commit }}') ||
        !resolver.includes('name: release-metadata-source')) problems.push('Resolve and retain one immutable release source before downstream work.');
    for (const name of ['supply', 'verify', 'layout', 'build', 'metadata']) {
        const job = jobs.get(name) || '';
        const refs = [...job.matchAll(/^          ref: (.+)$/gm)].map(match => match[1]);
        if (!/^    needs: \[[^\n]*\bresolve\b[^\n]*\]/m.test(job) ||
            !job.includes('RELEASE_COMMIT: ${{ needs.resolve.outputs.commit }}') ||
            refs.length !== 1 || refs[0] !== '${{ needs.resolve.outputs.commit }}' ||
            !job.includes('run: node scripts/release-source.mjs check')) {
            problems.push(`${name} must depend on, check out and verify the resolved release commit.`);
        }
    }
    const assembly = jobs.get('metadata') || '';
    const lines = assembly.split('\n').map(line => line.trim());
    const create = lines.findIndex(line => line.startsWith('gh release create '));
    if (create < 0 || lines[create - 1] !== 'node scripts/release-source.mjs check-remote' ||
        lines[create + 1] !== 'node scripts/release-source.mjs check-remote') {
        problems.push('Draft creation must be bracketed by remote release-tag checks.');
    }
    return problems;
}

export function checkTooling(root) {
    const json = path => JSON.parse(readFileSync(resolve(root, path), 'utf8'));
    const pins = json('scripts/tooling-pins.json');
    const problems = [];
    if (readFileSync(resolve(root, '.node-version'), 'utf8').trim() !== pins.node) problems.push('Node version file differs from the reviewed version.');
    const rust = readFileSync(resolve(root, 'rust-toolchain.toml'), 'utf8').match(/^channel\s*=\s*"([^"]+)"/m)?.[1];
    if (rust !== pins.rust) problems.push('Rust version file differs from the reviewed version.');
    problems.push(...inspectBrowserPackage(json('tools/browser/package.json'), json('tools/browser/package-lock.json'), pins.playwright));
    for (const name of ['ci', 'release']) {
        const text = readFileSync(resolve(root, `.github/workflows/${name}.yml`), 'utf8');
        problems.push(...inspectWorkflow(text, pins).map(problem => `${name}: ${problem}`));
        if (name === 'release') problems.push(...inspectReleaseSourceWorkflow(text));
    }
    return problems;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const problems = checkTooling(process.cwd());
    if (problems.length) {
        console.error(problems.join('\n'));
        process.exitCode = 1;
    } else console.log('CI actions, build tools, runtimes and browser lockfile match reviewed pins.');
}
