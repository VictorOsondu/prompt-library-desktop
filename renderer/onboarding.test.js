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
