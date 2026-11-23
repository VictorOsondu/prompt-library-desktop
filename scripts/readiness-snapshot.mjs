import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { lstatSync, readFileSync, readlinkSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function captureSource(root) {
    const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
    const tracked = git('ls-files', '-z').split('\0');
    const untracked = git('ls-files', '-z', '--others', '--exclude-standard').split('\0')
        .filter(name => /^(renderer\/|scripts\/|src-tauri\/src\/|\.github\/|tools\/browser\/|\.node-version$|rust-toolchain\.toml$)/.test(name));
    const names = [...new Set([...tracked, ...untracked])]
        .filter(name => name && !name.startsWith('docs/readiness/evidence/')).sort();
    const files = names.map(name => {
        const path = resolve(root, name);
        let metadata;
        try { metadata = lstatSync(path); }
        catch (error) {
            if (error.code === 'ENOENT') return { path: name, state: 'deleted' };
            throw error;
        }
        const symlink = metadata.isSymbolicLink();
        const bytes = symlink ? Buffer.from(readlinkSync(path)) : readFileSync(path);
        return { path: name, type: symlink ? 'symlink' : 'file', sha256: createHash('sha256').update(bytes).digest('hex') };
    });
    let revision = null;
    try { revision = git('rev-parse', '--verify', '--quiet', 'HEAD'); }
    catch (error) { if (error.status !== 1) throw error; }
    return {
        schema_version: 1,
        git_revision: revision,
        dirty: !!git('status', '--porcelain'),
        source_sha256: createHash('sha256').update(JSON.stringify(files)).digest('hex'),
        environment: { platform: process.platform, architecture: process.arch, node: process.version },
        scope: 'Tracked files and untracked application/test/tooling source; excludes generated evidence and unrelated untracked root files.',
        files,
    };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    console.log(JSON.stringify(captureSource(process.cwd()), null, 2));
}
