#!/usr/bin/env node
import { createHash } from 'node:crypto';
import { createReadStream, existsSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function installerDirectories(platform, targetRoot) {
    if (platform === 'macos') {
        return [
            join(targetRoot, 'universal-apple-darwin', 'release', 'bundle', 'dmg'),
            join(targetRoot, 'release', 'bundle', 'dmg'),
        ];
    }
    if (platform === 'windows') {
        return [join(targetRoot, 'release', 'bundle', 'nsis')];
    }
    throw new Error('Choose macos or windows for the checksum manifest.');
}

export async function writeChecksums(platform, targetRoot, outputPath) {
    const installers = installerDirectories(platform, targetRoot)
        .filter(directory => existsSync(directory))
        .flatMap(directory => readdirSync(directory, { withFileTypes: true })
            .filter(entry => entry.isFile() &&
                (platform === 'macos' ? entry.name.endsWith('.dmg') : entry.name.endsWith('-setup.exe')))
            .map(entry => join(directory, entry.name)))
        .sort();
    if (installers.length !== 1) {
        throw new Error(`Expected one ${platform} installer; found ${installers.length}.`);
    }

    const installer = installers[0];
    const hash = createHash('sha256');
    for await (const chunk of createReadStream(installer)) hash.update(chunk);
    const line = `${hash.digest('hex')}  ${installer.split(/[\\/]/).pop()}\n`;
    writeFileSync(outputPath, line, { flag: 'wx' });
    return line;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const [, , platform, targetRoot = 'src-tauri/target'] = process.argv;
    writeChecksums(platform, targetRoot, `SHA256SUMS-${platform}.txt`)
        .then(line => process.stdout.write(line))
        .catch(error => {
            console.error(error.message);
            process.exitCode = 1;
        });
}
