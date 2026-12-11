const test = require('node:test');
const assert = require('node:assert/strict');
const { addTags } = require('./tags.js');

test('adds one trimmed tag', () => {
    assert.deepEqual(addTags(['writing'], '  research '), ['writing', 'research']);
});

test('splits pasted comma separated text', () => {
    assert.deepEqual(addTags([], 'writing, research,, client work'), ['writing', 'research', 'client work']);
});

test('ignores blanks and repeats regardless of case', () => {
    assert.deepEqual(addTags(['Writing'], ' , writing, WRITING'), ['Writing']);
});

test('leaves the original list unchanged', () => {
    const tags = ['writing'];
    addTags(tags, 'research');
    assert.deepEqual(tags, ['writing']);
});
