import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { writeChecksums } from './write-checksums.mjs';

test('writes the SHA-256 of the sole installer and rejects ambiguous builds', async () => {
    const root = mkdtempSync(join(tmpdir(), 'prompt-library-checksums-'));
    try {
        const bundle = join(root, 'release', 'bundle', 'nsis');
        mkdirSync(bundle, { recursive: true });
        writeFileSync(join(bundle, 'Prompt Library_1.0.0_x64-setup.exe'), 'installer');
        const output = join(root, 'SHA256SUMS-windows.txt');
        const line = await writeChecksums('windows', root, output);
        assert.match(line, /^[a-f0-9]{64}  Prompt Library_1\.0\.0_x64-setup\.exe\n$/);
        assert.equal(readFileSync(output, 'utf8'), line);
        writeFileSync(join(bundle, 'another-setup.exe'), 'different installer');
        await assert.rejects(writeChecksums('windows', root, join(root, 'other.txt')), /Expected one/);
    } finally {
        rmSync(root, { recursive: true, force: true });
    }
});

test('writes the SHA-256 of the sole portable zip', async () => {
    const root = mkdtempSync(join(tmpdir(), 'prompt-library-checksums-'));
    try {
        const bundle = join(root, 'release', 'bundle', 'portable');
        mkdirSync(bundle, { recursive: true });
        writeFileSync(join(bundle, 'Prompt Library Desktop_1.0.0_x64-portable.zip'), 'zip');
        const output = join(root, 'SHA256SUMS-windows-portable.txt');
        const line = await writeChecksums('windows-portable', root, output);
        assert.match(line, /^[a-f0-9]{64}  Prompt Library Desktop_1\.0\.0_x64-portable\.zip\n$/);
        assert.equal(readFileSync(output, 'utf8'), line);
        writeFileSync(join(bundle, 'other-portable.zip'), 'second zip');
        await assert.rejects(writeChecksums('windows-portable', root, join(root, 'other.txt')), /Expected one/);
    } finally {
        rmSync(root, { recursive: true, force: true });
    }
});
