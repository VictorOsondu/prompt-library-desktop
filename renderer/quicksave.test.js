const { test } = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');

async function quickSaveHarness(createPrompt) {
    const elements = new Map();
    const element = id => {
        if (!elements.has(id)) elements.set(id, {
            value: '', disabled: false, textContent: '', style: {},
            classList: { toggle() {}, add() {}, remove() {} },
            addEventListener() {}, replaceChildren() {}, focus() {},
        });
        return elements.get(id);
    };
    const timers = [];
    const context = vm.createContext({
        navigator: {}, console,
        document: {
            documentElement: { setAttribute() {} },
            getElementById: element, createElement: () => ({}), addEventListener() {},
        },
        window: { __TAURI__: { core: { invoke: async command => {
            if (command === 'get_settings') return { theme: 'dark' };
            if (command === 'get_folders') return [{ id: 'default', name: 'My Prompts', prompts: [] }];
            if (command === 'create_prompt') return createPrompt();
        } } } },
        localStorage: { getItem() {}, setItem() {} },
        setTimeout: callback => { timers.push(callback); },
    });
    vm.runInContext(fs.readFileSync(path.join(__dirname, 'quicksave.js'), 'utf8'), context);
    await vm.runInContext('init()', context);
    element('qsFolder').value = 'default';
    element('qsText').value = 'My unsaved instructions';
    return { context, element, timers, save: () => vm.runInContext('savePrompt()', context) };
}

test('quick save accepts one submission while pending and waiting to close', async () => {
    let calls = 0;
    let finish;
    const harness = await quickSaveHarness(() => {
        calls++;
        return new Promise(resolve => { finish = resolve; });
    });
    const first = harness.save();
    await harness.save();
    assert.equal(calls, 1);
    assert.equal(harness.element('qsSave').disabled, true);
    for (const id of ['qsName', 'qsText', 'qsFolder', 'qsCancel', 'qsClose']) assert.equal(harness.element(id).disabled, true, id);
    assert.equal(harness.element('qsSaveLabel').textContent, 'Saving...');
    finish([]);
    await first;
    await harness.save();
    assert.equal(calls, 1);
    assert.equal(harness.element('qsToastMessage').textContent, 'Saved');
});

test('failed quick save retains the draft, reports failure, and allows retry', async () => {
    let calls = 0;
    const harness = await quickSaveHarness(async () => {
        if (++calls === 1) throw 'Disk full: your prompt was not saved';
        return [];
    });
    await harness.save();
    assert.equal(harness.element('qsText').value, 'My unsaved instructions');
    assert.equal(harness.element('qsSave').disabled, false);
    for (const id of ['qsName', 'qsText', 'qsFolder', 'qsCancel', 'qsClose']) assert.equal(harness.element(id).disabled, false, id);
    assert.match(harness.element('qsToastMessage').textContent, /Disk full/);
    await harness.save();
    assert.equal(calls, 2);
    assert.equal(harness.element('qsToastMessage').textContent, 'Saved');
});
