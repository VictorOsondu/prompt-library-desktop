#!/usr/bin/env node
// The version lives in three files and the release process in README.md depends
// on them matching. When they drift, the workflow builds installers whose
// filenames disagree with the tag that produced them.

import { readFileSync } from 'node:fs';

const versions = {
    'package.json': JSON.parse(readFileSync('package.json', 'utf8')).version,
    'src-tauri/tauri.conf.json': JSON.parse(
        readFileSync('src-tauri/tauri.conf.json', 'utf8')
    ).version,
    // Only the [package] version, not a dependency's.
    'src-tauri/Cargo.toml': readFileSync('src-tauri/Cargo.toml', 'utf8')
        .split(/^\[/m)[1]
        ?.match(/^version\s*=\s*"([^"]+)"/m)?.[1],
};

const missing = Object.entries(versions).filter(([, value]) => !value);
if (missing.length > 0) {
    console.error('Could not read a version from:');
    for (const [file] of missing) console.error(`  ${file}`);
    process.exit(1);
}

if (new Set(Object.values(versions)).size !== 1) {
    console.error('Version mismatch across the manifests:');
    for (const [file, value] of Object.entries(versions)) {
        console.error(`  ${value.padEnd(12)} ${file}`);
    }
    console.error('\nSet all three to the same value before tagging a release.');
    process.exit(1);
}

console.log(`Version ${versions['package.json']} consistent across all three manifests.`);
