#!/usr/bin/env node
import { readFileSync } from 'node:fs';

const tag = process.env.RELEASE_TAG;
const version = JSON.parse(readFileSync('package.json', 'utf8')).version;
if (!tag || tag !== `v${version}`) {
    console.error(`Release tag must be v${version}; received ${tag || '(none)'}.`);
    process.exit(1);
}
console.log(`Release tag ${tag} matches the app version.`);
