import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { inspectWorkflow, inspectBrowserPackage, inspectReleaseSourceWorkflow } from './check-tooling.mjs';

const pins = JSON.parse(readFileSync(new URL('./tooling-pins.json', import.meta.url), 'utf8'));
const action = pins.actions.find(action => action.repository === 'actions/checkout');
test('workflow gate rejects mutable or unreviewed action identities and floating installers', () => {
    assert.deepEqual(inspectWorkflow(`- uses: actions/checkout@${action.sha}`, pins), []);
    for (const workflow of ['- uses: actions/checkout@v4', `- uses: actions/checkout@${'0'.repeat(40)}`, 'run: npm install playwright', 'run: npx playwright install', 'run: cargo install tauri-cli --locked', 'run: cargo install cargo-audit --locked', 'run: cargo install cargo-audit-extra --locked --version 0.22.2', 'run: cargo install tauri-cli --locked --version 2.11.40', '- { uses: actions/checkout@v4 }']) {
        assert.ok(inspectWorkflow(workflow, pins).length, workflow);
    }
});
test('browser gate rejects a mismatched transitive version or missing integrity', () => {
    const manifest = { devDependencies: { playwright: pins.playwright } };
    const lock = { packages: {
        '': { devDependencies: manifest.devDependencies },
        'node_modules/playwright': { version: pins.playwright, integrity: 'sha512-fixture' },
        'node_modules/playwright-core': { version: pins.playwright, integrity: 'sha512-fixture' },
    } };
    assert.deepEqual(inspectBrowserPackage(manifest, lock, pins.playwright), []);
    lock.packages['node_modules/playwright-core'].version = '0.0.1';
    assert.ok(inspectBrowserPackage(manifest, lock, pins.playwright).length);
    lock.packages['node_modules/playwright-core'].version = pins.playwright;
    delete lock.packages['node_modules/playwright-core'].integrity;
    assert.ok(inspectBrowserPackage(manifest, lock, pins.playwright).length);
});

test('release tooling gate requires both the pinned CLI installation and Cargo lock enforcement', () => {
    const tauri = pins.actions.find(action => action.repository === 'tauri-apps/tauri-action');
    const workflow = `- run: cargo install tauri-cli --locked --version ${pins.tauriCli}
- uses: tauri-apps/tauri-action@${tauri.sha}
  with:
    tauriScript: cargo tauri
    args: -- --locked`;
    assert.deepEqual(inspectWorkflow(workflow, pins), []);
    assert.ok(inspectWorkflow(workflow.replace('-- --locked', ''), pins).length);
    assert.ok(inspectWorkflow(workflow.split('\n').slice(1).join('\n'), pins).length);
});

test('audit tooling is accepted only with its exact locked version', () => {
    assert.deepEqual(inspectWorkflow(`run: cargo install cargo-audit --locked --version ${pins.cargoAudit} --no-default-features`, pins), []);
    assert.ok(inspectWorkflow('run: cargo install cargo-audit --version 0.22.2', pins).length);
});

test('release graph cannot regress to independent tag checkouts or omit remote-tag checks', () => {
    const workflow = readFileSync(new URL('../.github/workflows/release.yml', import.meta.url), 'utf8');
    assert.deepEqual(inspectReleaseSourceWorkflow(workflow), []);
    for (const changed of [
        workflow.replace('ref: ${{ needs.resolve.outputs.commit }}', 'ref: ${{ env.RELEASE_TAG }}'),
        workflow.replace('needs: [resolve]', 'needs: []'),
        workflow.replace('run: node scripts/release-source.mjs resolve', 'run: echo skipped'),
        workflow.replace('node scripts/release-source.mjs check-remote', 'echo unchecked'),
    ]) assert.ok(inspectReleaseSourceWorkflow(changed).length);
});
