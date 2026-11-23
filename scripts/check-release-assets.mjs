import { createHash } from 'node:crypto';
import { createReadStream, lstatSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { assertReleaseCheckout, inspectReleaseSource } from './release-source.mjs';

function metadata(directory, name) {
    const path = join(directory, name);
    const stat = lstatSync(path);
    if (!stat.isFile() || stat.size === 0 || stat.size > 16 * 1024 * 1024) {
        throw new Error(`Invalid release metadata: ${name}`);
    }
    return readFileSync(path, 'utf8');
}

export async function checkReleaseAssets(directory, version, lockBytes, expectedCommit) {
    if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Invalid release version.');
    const names = readdirSync(directory);
    const expected = ['SHA256SUMS-macos.txt', 'SHA256SUMS-windows.txt', 'SHA256SUMS-windows-portable.txt',
        'prompt-library-sbom.json', 'dependency-security-review.json', 'release-source.json'];
    inspectReleaseSource(JSON.parse(metadata(directory, 'release-source.json')), version, lockBytes, expectedCommit);
    const verified = [];
    for (const [platform, suffix] of [['macos', '_universal.dmg'], ['windows', '_x64-setup.exe'],
        ['windows-portable', '_x64-portable.zip']]) {
        const manifest = metadata(directory, `SHA256SUMS-${platform}.txt`);
        // Exactly one basename: no path traversal, control characters, extra lines
        // or shell-specific checksum escaping. Names may contain spaces.
        const match = /^([a-f0-9]{64})  ([A-Za-z0-9][A-Za-z0-9 ._()-]*)\n$/.exec(manifest);
        if (!match || match[0] !== manifest || !match[2].endsWith(`_${version}${suffix}`)) {
            throw new Error(`Invalid ${platform} checksum manifest or installer identity.`);
        }
        const name = match[2];
        const path = join(directory, name);
        const stat = lstatSync(path);
        if (!stat.isFile() || stat.size === 0) throw new Error(`Invalid installer: ${name}`);
        const digest = createHash('sha256');
        for await (const chunk of createReadStream(path)) digest.update(chunk);
        const actual = digest.digest('hex');
        if (actual !== match[1]) throw new Error(`Installer checksum mismatch: ${name}`);
        expected.push(name);
        verified.push({ platform, name, sha256: actual });
    }
    if (names.length !== expected.length || names.some(name => !expected.includes(name))) {
        throw new Error('Unexpected or missing release assets.');
    }
    const sbom = JSON.parse(metadata(directory, 'prompt-library-sbom.json'));
    if (sbom?.bomFormat !== 'CycloneDX' || !Array.isArray(sbom.components) || !sbom.components.length ||
        sbom.components.some(component => typeof component?.name !== 'string' || !component.name.trim())) {
        throw new Error('Missing CycloneDX component inventory.');
    }
    const review = JSON.parse(metadata(directory, 'dependency-security-review.json'));
    const lockSha = createHash('sha256').update(lockBytes).digest('hex');
    const vulnerabilities = review.audit?.vulnerabilities;
    if (review.schema_version !== 1 || review.lock_sha256 !== lockSha ||
        vulnerabilities?.found !== false || vulnerabilities?.count !== 0 ||
        !Array.isArray(vulnerabilities?.list) || vulnerabilities.list.length !== 0) {
        throw new Error('Dependency review does not identify this clean lockfile audit.');
    }
    return { version, commit: expectedCommit, lock_sha256: lockSha, installers: verified,
        limitations: 'Asset integrity and basic metadata checks only. Native acceptance, publisher trust, SBOM completeness and warning review remain separate gates.' };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const version = JSON.parse(readFileSync('package.json', 'utf8')).version;
    assertReleaseCheckout(process.cwd(), process.env.RELEASE_COMMIT);
    checkReleaseAssets(process.argv[2] || 'release-assets', version, readFileSync('src-tauri/Cargo.lock'), process.env.RELEASE_COMMIT)
        .then(result => console.log(JSON.stringify(result, null, 2)))
        .catch(error => { console.error(error.message); process.exitCode = 1; });
}
