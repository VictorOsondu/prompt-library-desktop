import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { assertReleaseCheckout, inspectReleaseSource, resolveReleaseSource, verifyRemoteReleaseSource } from './release-source.mjs';

function fixture(run) {
    const cwd = mkdtempSync(join(tmpdir(), 'prompt-library-release-source-'));
    const git = (...args) => execFileSync('git', args, { cwd, encoding: 'utf8' }).trim();
    const commit = message => {
        git('add', '.');
        git('-c', 'user.name=Acceptance Fixture', '-c', 'user.email=fixture@example.invalid', 'commit', '-qm', message);
        return git('rev-parse', 'HEAD');
    };
    try {
        git('init', '-q', '-b', 'main');
        mkdirSync(join(cwd, 'src-tauri'));
        writeFileSync(join(cwd, 'package.json'), '{"version":"1.0.0"}\n');
        const lock = Buffer.from('synthetic lock\n');
        writeFileSync(join(cwd, 'src-tauri/Cargo.lock'), lock);
        const first = commit('first fixture version');
        git('update-ref', 'refs/remotes/origin/main', first);
        git('tag', 'v1.0.0', first);
        run({ cwd, git, commit, first, lock });
    } finally { rmSync(cwd, { recursive: true, force: true }); }
}

test('source resolution selects exact lightweight or annotated tag bytes rather than workflow checkout version', () => {
    fixture(({ cwd, git, commit, first, lock }) => {
        writeFileSync(join(cwd, 'package.json'), '{"version":"1.1.0"}\n');
        const second = commit('later workflow version');
        git('update-ref', 'refs/remotes/origin/main', second);
        const source = resolveReleaseSource(cwd, 'v1.0.0', 'workflow_dispatch');
        assert.equal(source.commit, first);
        assert.equal(source.version, '1.0.0');
        assert.equal(source.lock_sha256, createHash('sha256').update(lock).digest('hex'));
        git('tag', '-d', 'v1.0.0');
        git('-c', 'user.name=Acceptance Fixture', '-c', 'user.email=fixture@example.invalid', 'tag', '-a', 'v1.0.0', first, '-m', 'annotated fixture');
        const annotated = resolveReleaseSource(cwd, 'v1.0.0', 'push', first);
        assert.equal(annotated.commit, first);
        assert.notEqual(annotated.tag_object, first);
        assert.equal(resolveReleaseSource(cwd, 'v1.0.0', 'push', annotated.tag_object).commit, first);
    });
});

test('resolution rejects moved push tags, off-main commits, invalid inputs and version mismatch', () => {
    fixture(({ cwd, git, commit, first }) => {
        for (const tag of ['main', 'refs/tags/v1.0.0', '--help', 'v1.0.0\ncommit=bad', 'v1.0.0\n']) {
            assert.throws(() => resolveReleaseSource(cwd, tag, 'workflow_dispatch'), /exact stable/);
        }
        assert.throws(() => resolveReleaseSource(cwd, 'v1.0.0', 'pull_request'), /Unsupported/);
        assert.throws(() => resolveReleaseSource(cwd, 'v1.0.0', 'push', undefined), /moved/);
        git('tag', 'v2.0.0', first);
        assert.throws(() => resolveReleaseSource(cwd, 'v2.0.0', 'workflow_dispatch'), /version/);
        writeFileSync(join(cwd, 'new.txt'), 'new content with the same version');
        const second = commit('moved candidate');
        git('tag', '-f', 'v1.0.0', second);
        assert.throws(() => resolveReleaseSource(cwd, 'v1.0.0', 'push', first), /moved/);
        assert.throws(() => resolveReleaseSource(cwd, 'v1.0.0', 'workflow_dispatch'));
        git('update-ref', 'refs/remotes/origin/main', second);
        assert.equal(resolveReleaseSource(cwd, 'v1.0.0', 'workflow_dispatch').commit, second);
        assert.throws(() => assertReleaseCheckout(cwd, first), /resolved release commit/);
        assert.doesNotThrow(() => assertReleaseCheckout(cwd, second));
    });
});

test('source records bind version, commit, tag object and exact lock bytes', () => {
    fixture(({ cwd, first, lock }) => {
        const source = resolveReleaseSource(cwd, 'v1.0.0', 'workflow_dispatch');
        assert.doesNotThrow(() => inspectReleaseSource(source, '1.0.0', lock, first));
        for (const [field, value] of [['schema_version', 2], ['commit', 'f'.repeat(40)], ['tag', 'main'], ['version', '2.0.0'], ['tag_object', first + '\n'], ['lock_sha256', '0'.repeat(64)]]) {
            assert.throws(() => inspectReleaseSource({ ...source, [field]: value }, '1.0.0', lock, first), /source record/);
        }
        assert.throws(() => inspectReleaseSource(source, '1.0.0', Buffer.from('different lock'), first), /source record/);
        assert.throws(() => inspectReleaseSource(source, '1.0.0', lock, undefined), /source record/);
    });
});

const source = { tag: 'v1.0.0', commit: '1'.repeat(40), tag_object: '2'.repeat(40) };
test('remote verification peels annotated tags and checks lightweight references without branch ambiguity', () => {
    const seen = [];
    verifyRemoteReleaseSource(source, 'owner/project', endpoint => {
        seen.push(endpoint);
        if (endpoint.includes('/ref/')) return { ref: 'refs/tags/v1.0.0', object: { type: 'tag', sha: source.tag_object } };
        return { sha: source.tag_object, object: { type: 'commit', sha: source.commit } };
    });
    assert.deepEqual(seen, ['repos/owner/project/git/ref/tags/v1.0.0', `repos/owner/project/git/tags/${source.tag_object}`]);
    verifyRemoteReleaseSource({ ...source, tag_object: source.commit }, 'owner/project', () => ({ ref: 'refs/tags/v1.0.0', object: { type: 'commit', sha: source.commit } }));
});

test('remote verification fails closed for moved/deleted tags, wrong objects, cycles and API errors', () => {
    for (const object of [{ type: 'commit', sha: '3'.repeat(40) }, { type: 'blob', sha: source.tag_object }]) {
        assert.throws(() => verifyRemoteReleaseSource(source, 'owner/project', () => ({ ref: 'refs/tags/v1.0.0', object })));
    }
    for (const repository of ['../wrong', 'owner/..', 'owner/project\n']) {
        assert.throws(() => verifyRemoteReleaseSource(source, repository, () => assert.fail('must not request')), /identity/);
    }
    assert.throws(() => verifyRemoteReleaseSource(source, 'owner/project', () => { throw new Error('API unavailable'); }), /API unavailable/);
    assert.throws(() => verifyRemoteReleaseSource(source, 'owner/project', () => ({ ref: 'refs/heads/v1.0.0', object: { type: 'tag', sha: source.tag_object } })), /changed/);
    for (const object of [{ type: 'commit', sha: '3'.repeat(40) }, { type: 'tag', sha: source.tag_object }, { type: 'commit', sha: source.commit + '\n' }]) {
        let calls = 0;
        assert.throws(() => verifyRemoteReleaseSource(source, 'owner/project', endpoint => {
            calls++;
            if (endpoint.includes('/ref/')) return { ref: 'refs/tags/v1.0.0', object: { type: 'tag', sha: source.tag_object } };
            return { sha: source.tag_object, object };
        }), /verified release commit/);
        assert.equal(calls, 2);
    }
});

test('resolve CLI emits immutable output and refuses to overwrite a prior source record', () => {
    fixture(({ cwd, first }) => {
        const output = join(cwd, 'workflow-output');
        const env = { ...process.env, RELEASE_TAG: 'v1.0.0', GITHUB_EVENT_NAME: 'push', GITHUB_SHA: first, GITHUB_OUTPUT: output };
        const script = fileURLToPath(new URL('./release-source.mjs', import.meta.url));
        execFileSync(process.execPath, [script, 'resolve'], { cwd, env });
        assert.equal(readFileSync(output, 'utf8'), `commit=${first}\n`);
        assert.equal(JSON.parse(readFileSync(join(cwd, 'release-source.json'), 'utf8')).commit, first);
        assert.throws(() => execFileSync(process.execPath, [script, 'resolve'], { cwd, env, stdio: 'pipe' }));
    });
});
