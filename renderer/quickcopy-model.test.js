const test = require('node:test');
const assert = require('node:assert/strict');
const {
    collectPrompts,
    filterPrompts,
    moveSelection,
} = require('./quickcopy-model.js');

const folders = [
    { id: 'a', name: 'Work', prompts: [
        { id: '1', name: 'Email reply', text: 'Reply politely', tags: ['email'], favorite: false, updated_at: '2026-12-01T00:00:00Z' },
        { id: '2', name: 'Summary', text: 'Summarise {{topic}}', tags: [], favorite: true, updated_at: '2026-11-01T00:00:00Z' },
    ] },
    { id: 'b', name: 'Personal', prompts: [
        { id: '1', name: 'Email reply', text: 'Reply politely', tags: ['email'], favorite: false, updated_at: '2026-12-01T00:00:00Z' },
        { id: '3', name: 'Blog intro', text: 'Write an intro', tags: ['writing'], favorite: false, updated_at: '2026-12-05T00:00:00Z' },
    ] },
];

test('collectPrompts dedupes by id and ranks favourites, then newest', () => {
    assert.deepEqual(collectPrompts(folders).map(p => p.id), ['2', '3', '1']);
});

test('collectPrompts tolerates missing or malformed input', () => {
    assert.deepEqual(collectPrompts(null), []);
    assert.deepEqual(collectPrompts([{ prompts: null }]), []);
    assert.deepEqual(collectPrompts([null, { prompts: [null, { name: 'no id' }] }]), []);
});

test('filterPrompts matches name, tags and text, case-insensitively, name first', () => {
    const all = collectPrompts(folders);
    assert.deepEqual(filterPrompts(all, 'EMAIL').map(p => p.id), ['1']);
    assert.deepEqual(filterPrompts(all, 'write').map(p => p.id), ['3']);
    assert.deepEqual(filterPrompts(all, 'polite').map(p => p.id), ['1']);
    assert.deepEqual(filterPrompts(all, '  ').map(p => p.id), ['2', '3', '1']);
});

test('filterPrompts ranks name matches above tag and text matches', () => {
    const prompts = [
        { id: 'text', name: 'Alpha', text: 'Draft a plan', tags: [] },
        { id: 'tag', name: 'Beta', text: 'Nothing here', tags: ['planning'] },
        { id: 'name', name: 'Plan the week', text: 'Organise tasks', tags: [] },
    ];
    assert.deepEqual(filterPrompts(prompts, 'plan').map(p => p.id), ['name', 'tag', 'text']);
});

test('moveSelection wraps and handles empty lists', () => {
    assert.equal(moveSelection(0, 1, 3), 1);
    assert.equal(moveSelection(2, 1, 3), 0);
    assert.equal(moveSelection(0, -1, 3), 2);
    assert.equal(moveSelection(0, 1, 0), -1);
    assert.equal(moveSelection(-1, 1, 3), 0);
    assert.equal(moveSelection(-1, -1, 3), 2);
});
