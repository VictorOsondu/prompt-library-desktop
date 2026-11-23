import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { checkReleaseAssets } from './check-release-assets.mjs';

const sha = value => createHash('sha256').update(value).digest('hex');
async function fixture(run) {
    const directory = mkdtempSync(join(tmpdir(), 'prompt-library-release-assets-'));
    const lock = Buffer.from('synthetic locked dependencies');
    const files = { macos: 'Prompt Library Desktop_1.0.0_universal.dmg', windows: 'Prompt Library Desktop_1.0.0_x64-setup.exe',
        'windows-portable': 'Prompt Library Desktop_1.0.0_x64-portable.zip' };
    const put = (name, value) => writeFileSync(join(directory, name), value);
    for (const [platform, name] of Object.entries(files)) {
        put(name, `synthetic ${platform} installer`);
        put(`SHA256SUMS-${platform}.txt`, `${sha(`synthetic ${platform} installer`)}  ${name}\n`);
    }
    put('prompt-library-sbom.json', JSON.stringify({ bomFormat: 'CycloneDX', components: [{ name: 'fixture' }] }));
    const review = { schema_version: 1, lock_sha256: sha(lock), audit: { vulnerabilities: { found: false, count: 0, list: [] } } };
    put('dependency-security-review.json', JSON.stringify(review));
    const source = { schema_version: 1, tag: 'v1.0.0', version: '1.0.0', commit: '1'.repeat(40), tag_object: '1'.repeat(40), lock_sha256: sha(lock) };
    put('release-source.json', JSON.stringify(source));
    try { await run({ directory, lock, files, put, review, source, check: () => checkReleaseAssets(directory, '1.0.0', lock, source.commit) }); }
    finally { rmSync(directory, { recursive: true, force: true }); }
}

test('assembled installers verify against exact checksum manifests and lockfile', async () => {
    await fixture(async ({ check, directory }) => {
        const result = await check();
        assert.equal(result.installers.length, 3);
        assert.equal(result.installers[0].platform, 'macos');
        assert.equal(result.installers[2].platform, 'windows-portable');
        assert.ok(readFileSync(join(directory, result.installers[0].name)).length);
    });
});

test('assembly refuses altered bytes, missing installers and additional uploaded files', async () => {
    await fixture(async ({ check, put, files }) => {
        put(files.windows, 'tampered');
        await assert.rejects(check(), /checksum mismatch/);
    });
    await fixture(async ({ check, directory, files }) => {
        rmSync(join(directory, files.macos));
        await assert.rejects(check(), /ENOENT/);
    });
    await fixture(async ({ check, directory, files }) => {
        rmSync(join(directory, files['windows-portable']));
        await assert.rejects(check(), /ENOENT/);
    });
    await fixture(async ({ check, put, files }) => {
        put('SHA256SUMS-windows-portable.txt', `${'0'.repeat(64)}  ${files.windows}\n`);
        await assert.rejects(check(), /Invalid windows-portable/);
    });
    await fixture(async ({ check, put }) => {
        put('unreviewed.txt', 'unexpected release upload');
        await assert.rejects(check(), /Unexpected/);
    });
});

test('assembly refuses unsafe manifests and wrong version or architecture', async () => {
    for (const name of ['../outside.dmg', '/absolute.dmg', 'other\nfile.dmg', 'Prompt Library Desktop_1.0.0_aarch64.dmg', 'Prompt Library Desktop_2.0.0_universal.dmg']) {
        await fixture(async ({ check, put }) => {
            put('SHA256SUMS-macos.txt', `${'0'.repeat(64)}  ${name}\n`);
            await assert.rejects(check(), /Invalid macos/);
        });
    }
    for (const tail of ['extra\n', '\n']) {
        await fixture(async ({ check, put, files }) => {
            put('SHA256SUMS-macos.txt', `${'0'.repeat(64)}  ${files.macos}\n${tail}`);
            await assert.rejects(check(), /Invalid macos/);
        });
    }
});

test('assembly refuses symlinked installers and symlinked metadata', { skip: process.platform === 'win32' ? 'Creating file symlinks requires Windows Developer Mode or elevated rights.' : false }, async () => {
    for (const name of ['Prompt Library Desktop_1.0.0_universal.dmg', 'SHA256SUMS-macos.txt']) {
        await fixture(async ({ check, directory, files }) => {
            rmSync(join(directory, name));
            symlinkSync(join(directory, files.windows), join(directory, name));
            await assert.rejects(check(), /Invalid/);
        });
    }
});

test('assembly refuses empty or malformed inventories and unrelated or failing audits', async () => {
    for (const inventory of ['null', '{}', '{broken', ...[[], [null], [{}], ['fixture'], [{ name: ' ' }]].map(components => JSON.stringify({ bomFormat: 'CycloneDX', components }))]) {
        await fixture(async ({ check, put }) => {
            put('prompt-library-sbom.json', inventory);
            await assert.rejects(check());
        });
    }
    for (const mutate of [r => { r.lock_sha256 = '0'.repeat(64); }, r => { r.audit.vulnerabilities.count = 1; }, r => { r.audit.vulnerabilities.found = true; }, r => { r.audit.vulnerabilities.list = [{}]; }]) {
        await fixture(async ({ check, put, review }) => {
            mutate(review);
            put('dependency-security-review.json', JSON.stringify(review));
            await assert.rejects(check(), /Dependency review/);
        });
    }
});

test('assembly refuses missing or mixed release source records even when installers and lock hashes match', async () => {
    for (const field of ['commit', 'tag_object', 'version', 'lock_sha256']) {
        await fixture(async ({ check, put, source }) => {
            const mixed = { ...source, [field]: field === 'tag_object' ? 'invalid' : 'different' };
            put('release-source.json', JSON.stringify(mixed));
            await assert.rejects(check(), /source record/);
        });
    }
    await fixture(async ({ check, directory }) => {
        rmSync(join(directory, 'release-source.json'));
        await assert.rejects(check(), /ENOENT/);
    });
});
