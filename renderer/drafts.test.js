const { test } = require('node:test');
const assert = require('node:assert/strict');
const { promptSnapshot, folderSnapshot } = require('./drafts.js');
test('an editor snapshot survives later library row and array changes', () => {
    const prompt = { id: 'p', name: 'Before', text: 'Original', tags: ['old'], images: ['old.png'], favorite: true, created_at: 'before', updated_at: 'before' };
    const snapshot = promptSnapshot(prompt);
    prompt.text = 'Restored text'; prompt.tags.push('new'); prompt.images.splice(0); prompt.updated_at = 'after';
    assert.equal(snapshot.text, 'Original'); assert.deepEqual(snapshot.tags, ['old']); assert.deepEqual(snapshot.images, ['old.png']); assert.equal(snapshot.updated_at, 'before');
    assert.equal(promptSnapshot(null), null);
});
test('folder confirmation keeps the reviewed scope when Quick Save adds another prompt', () => {
    const folder = { id: 'f', name: 'Before', prompts: [{ id: 'p1' }] };
    const snapshot = folderSnapshot(folder);
    folder.name = 'After'; folder.prompts.push({ id: 'p2' });
    assert.deepEqual(snapshot, { id: 'f', name: 'Before', promptIds: ['p1'] });
    assert.deepEqual(folderSnapshot(folder).promptIds, ['p1', 'p2']);
});
