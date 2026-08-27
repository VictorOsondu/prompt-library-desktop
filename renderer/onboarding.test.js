const test = require('node:test');
const assert = require('node:assert/strict');
const { getEmptyStateModel, getPromptEditorCopy } = require('./onboarding.js');

test('a completely empty library gets a first-prompt welcome', () => {
    const model = getEmptyStateModel({ folderPromptCount: 0, totalPromptCount: 0, query: '' });
    assert.equal(model.mode, 'first-run');
    assert.equal(model.primaryLabel, 'Create Your First Prompt');
    assert.equal(model.showRestore, true);
});

test('an empty search result is distinct from an empty folder', () => {
    const search = getEmptyStateModel({ folderPromptCount: 0, totalPromptCount: 3, query: 'missing' });
    const folder = getEmptyStateModel({ folderPromptCount: 0, totalPromptCount: 3, query: '' });
    assert.equal(search.mode, 'search');
    assert.equal(search.primaryLabel, 'Clear Search');
    assert.equal(folder.mode, 'folder');
});

test('the first prompt editor uses explicit guidance', () => {
    const first = getPromptEditorCopy({ editing: false, firstPrompt: true });
    const edit = getPromptEditorCopy({ editing: true, firstPrompt: false });
    assert.equal(first.title, 'Create your first prompt');
    assert.equal(first.saveLabel, 'Create First Prompt');
    assert.equal(edit.saveLabel, 'Save Changes');
});

test('offers the starter pack only on first run', () => {
    const firstRun = getEmptyStateModel({ folderPromptCount: 0, totalPromptCount: 0, query: '' });
    assert.strictEqual(firstRun.showStarter, true);

    const emptyFolder = getEmptyStateModel({ folderPromptCount: 0, totalPromptCount: 12, query: '' });
    assert.strictEqual(emptyFolder.showStarter, false);

    const noMatches = getEmptyStateModel({ folderPromptCount: 0, totalPromptCount: 12, query: 'zzz' });
    assert.strictEqual(noMatches.showStarter, false);
});
