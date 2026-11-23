import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { captureSource } from './readiness-snapshot.mjs';

test('source identity includes pending code changes and excludes unrelated user files and generated evidence', () => {
    const root = mkdtempSync(join(tmpdir(), 'readiness-snapshot-'));
    try {
        execFileSync('git', ['init', '-q'], { cwd: root });
        mkdirSync(join(root, 'renderer'));
        writeFileSync(join(root, 'renderer/new.js'), 'first');
        writeFileSync(join(root, 'AGENT.md'), 'user-owned file');
        const first = captureSource(root);
        assert.equal(first.git_revision, null);
        assert.deepEqual(first.files.map(file => file.path), ['renderer/new.js']);
        writeFileSync(join(root, 'AGENT.md'), 'changed user-owned file');
        mkdirSync(join(root, 'docs/readiness/evidence'), { recursive: true });
        writeFileSync(join(root, 'docs/readiness/evidence/result.json'), '{}');
        assert.equal(captureSource(root).source_sha256, first.source_sha256);
        writeFileSync(join(root, 'renderer/new.js'), 'second');
        assert.notEqual(captureSource(root).source_sha256, first.source_sha256);
        execFileSync('git', ['add', 'renderer/new.js', 'docs/readiness/evidence/result.json'], { cwd: root });
        const tracked = captureSource(root);
        assert.deepEqual(tracked.files.map(file => file.path), ['renderer/new.js']);
        rmSync(join(root, 'renderer/new.js'));
        assert.deepEqual(captureSource(root).files, [{ path: 'renderer/new.js', state: 'deleted' }]);
        writeFileSync(join(root, '.node-version'), '24.22.2');
        writeFileSync(join(root, 'rust-toolchain.toml'), '[toolchain]');
        mkdirSync(join(root, 'tools/browser'), { recursive: true });
        writeFileSync(join(root, 'tools/browser/package-lock.json'), '{}');
        const pinned = captureSource(root);
        assert.deepEqual(pinned.files.map(file => file.path), [
            '.node-version', 'renderer/new.js', 'rust-toolchain.toml', 'tools/browser/package-lock.json',
        ]);
        writeFileSync(join(root, '.node-version'), 'different runtime');
        assert.notEqual(captureSource(root).source_sha256, pinned.source_sha256);


    } finally { rmSync(root, { recursive: true, force: true }); }
});
