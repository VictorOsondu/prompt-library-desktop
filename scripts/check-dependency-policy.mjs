import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const TARGETS = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-pc-windows-msvc'];
const FLOORS = { 'libsqlite3-sys': '0.39.0', zip: '9.0.5', 'quick-xml': '0.41.0', anyhow: '1.0.103' };
function atLeast(version, minimum) {
    if (!/^\d+\.\d+\.\d+$/.test(version)) return false;
    const left = version.split('.').map(Number), right = minimum.split('.').map(Number);
    for (let i = 0; i < 3; i++) { if (left[i] !== right[i]) return left[i] > right[i]; }
    return true;
}

export function reviewAudit(audit, scopes, policy, now = new Date()) {
    const errors = [];
    if (audit?.vulnerabilities?.found !== false || audit.vulnerabilities.count !== 0 || audit.vulnerabilities.list?.length !== 0) errors.push('The advisory scan found vulnerabilities or did not complete.');
    if (!audit?.warnings || typeof audit.warnings !== 'object' || Array.isArray(audit.warnings)) errors.push('The audit warning report is missing or invalid.');
    const warnings = Object.entries(audit?.warnings || {}).flatMap(([kind, rows]) => {
        if (!Array.isArray(rows)) { errors.push('An audit warning group is invalid.'); return []; }
        return rows.map(row => ({ ...row, kind }));
    });
    const date = value => {
        if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return NaN;
        const parsed = Date.parse(`${value}T00:00:00Z`);
        return Number.isFinite(parsed) && new Date(parsed).toISOString().slice(0, 10) === value ? parsed : NaN;
    };
    const reviewed = date(policy.reviewed_on), expires = date(policy.expires_on);
    if (policy.schema_version !== 1 || !Number.isFinite(reviewed) || !Number.isFinite(expires) || expires <= reviewed || expires - reviewed > 31 * 86400000 || now.getTime() < reviewed || (warnings.length && now.getTime() >= expires)) errors.push('Dependency warning reviews are invalid or expired; perform a fresh review.');
    if (!scopes.length) errors.push('Supported-platform dependency graphs are missing.');
    for (const scope of scopes) {
        for (const pkg of scope.packages) {
            if (FLOORS[pkg.name] && !atLeast(pkg.version, FLOORS[pkg.name])) errors.push(`${scope.target}: ${pkg.name} ${pkg.version} is below the reviewed security floor.`);
            if (pkg.name === 'tokio' && !(atLeast(pkg.version, '1.53.3') || (atLeast(pkg.version, '1.51.6') && !atLeast(pkg.version, '1.52.0')))) errors.push(`${scope.target}: Tokio is below a patched soundness release.`);
            if ((pkg.name === 'async-executor' && pkg.version === '1.14.0') || (pkg.name === 'clipboard-win' && pkg.version === '5.4.1')) errors.push(`${scope.target}: a previously yanked dependency is still selected.`);
        }
    }
    const reviewedWarnings = [];
    for (const warning of warnings) {
        const pkg = warning.package, id = warning.advisory?.id;
        const review = policy.reviews.find(row => row.id === id && row.kind === warning.kind && row.package === pkg?.name && row.version === pkg?.version);
        if (!review) { errors.push(`Unreviewed dependency warning: ${id || warning.kind} ${pkg?.name || ''} ${pkg?.version || ''}`); continue; }
        const selected = scopes.flatMap(scope => scope.packages.filter(row => row.name === pkg.name && row.version === pkg.version).map(row => ({ target: scope.target, features: row.features })));
        if (review.condition === 'inactive') {
            if (selected.length) errors.push(`${id}: a dependency reviewed as inactive is now used on a supported target.`);
        } else if (review.condition === 'rand_without_log') {
            if (pkg.name !== 'rand' || selected.some(row => !Array.isArray(row.features) || row.features.includes('log'))) errors.push(`${id}: the Rand logging condition is now reachable or unknown.`);
        } else if (review.condition === 'maintenance') {
            if (warning.kind !== 'unmaintained') errors.push(`${id}: a maintenance review cannot approve a soundness/security warning.`);
        } else errors.push(`${id}: unknown review condition.`);
        reviewedWarnings.push({ id, package: pkg.name, version: pkg.version, condition: review.condition, selected, reason: review.reason });
    }
    return { passed: !errors.length, errors, reviewed_warnings: reviewedWarnings };
}

function run(command, args) {
    const result = spawnSync(command, args, { encoding: 'utf8', timeout: 60000, maxBuffer: 64 * 1024 * 1024 });
    if (result.error || result.status !== 0) throw new Error(`${command} failed: ${result.error?.message || result.stderr.trim()}`);
    return result.stdout.trim();
}

function main() {
    const args = process.argv.slice(2);
    if (args.length !== 2 || args[0] !== '--database') throw new Error('Usage: node scripts/check-dependency-policy.mjs --database <fresh official RustSec git checkout>. Run cargo fetch --locked first.');
    const database = resolve(args[1]);
    const origin = run('git', ['-C', database, 'config', '--get', 'remote.origin.url']);
    if (origin.toLowerCase() !== 'https://github.com/rustsec/advisory-db.git' || run('git', ['-C', database, 'status', '--porcelain', '--untracked-files=all'])) throw new Error('Use a clean official RustSec database checkout.');
    const databaseCommit = run('git', ['-C', database, 'rev-parse', 'HEAD']);
    if (!/^[a-f0-9]{40}$/.test(databaseCommit)) throw new Error('The advisory database commit is invalid.');
    const pins = JSON.parse(readFileSync('scripts/tooling-pins.json', 'utf8'));
    const version = run('cargo-audit', ['--version']);
    if (version !== `cargo-audit ${pins.cargoAudit}`) throw new Error(`Install cargo-audit ${pins.cargoAudit} with --locked.`);
    const hash = () => createHash('sha256').update(readFileSync('src-tauri/Cargo.lock')).digest('hex');
    const lockSha = hash();
    const result = spawnSync('cargo', ['audit', '--file', 'src-tauri/Cargo.lock', '--db', database, '--no-fetch', '--no-yanked', '--json'], { encoding: 'utf8', timeout: 60000, maxBuffer: 8 * 1024 * 1024 });
    if (result.error) throw result.error;
    const audit = JSON.parse(result.stdout);
    if (result.status !== 0 && !audit.vulnerabilities?.found) throw new Error(`The advisory scan failed: ${result.stderr.trim()}`);
    const policy = JSON.parse(readFileSync('scripts/dependency-reviews.json', 'utf8'));
    const relevant = new Set([...Object.keys(FLOORS), 'tokio', 'async-executor', 'clipboard-win', ...policy.reviews.map(row => row.package)]);
    const scopes = TARGETS.map(target => {
        const metadata = JSON.parse(run('cargo', ['metadata', '--locked', '--offline', '--manifest-path', 'src-tauri/Cargo.toml', '--format-version', '1', '--filter-platform', target]));
        const nodes = new Map(metadata.resolve.nodes.map(node => [node.id, node]));
        return { target, packages: metadata.packages.filter(pkg => nodes.has(pkg.id) && relevant.has(pkg.name)).map(pkg => ({ name: pkg.name, version: pkg.version, features: nodes.get(pkg.id).features })) };
    });
    if (hash() !== lockSha) throw new Error('Cargo.lock changed during the audit; rerun it.');
    const review = reviewAudit(audit, scopes, policy);
    console.log(JSON.stringify({ schema_version: 1, recorded_utc: new Date().toISOString(), lock_sha256: lockSha, tool: version, database_commit: databaseCommit, database_origin: origin, audit, scopes, warning_review_expires_on: policy.expires_on, ...review, limitations: 'Advisory scan against the supplied clean snapshot. CI fetches it freshly. Registry yanked checks are skipped; known previously yanked versions are rejected. Metadata/feature checks do not establish native platform acceptance.' }, null, 2));
    if (!review.passed) { console.error(review.errors.join('\n')); process.exitCode = 1; }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    try { main(); } catch (error) { console.error(error.message); process.exitCode = 1; }
}
