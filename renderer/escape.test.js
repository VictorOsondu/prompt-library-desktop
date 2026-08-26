const test = require('node:test');
const assert = require('node:assert');
const { escapeHtml } = require('./escape.js');

test('escapes the characters that open a tag', () => {
    assert.strictEqual(escapeHtml('<img src=x>'), '&lt;img src=x&gt;');
    assert.strictEqual(escapeHtml('a & b'), 'a &amp; b');
});

test('escapes quotes so a value cannot terminate an attribute', () => {
    // The regression this module exists for: a prompt, folder, or attachment name
    // carrying a quote used to close the attribute it was interpolated into and
    // add an event handler, in a webview that exposes the full Tauri IPC surface.
    const payload = 'x" onerror="alert(1)';
    const escaped = escapeHtml(payload);

    assert.ok(!escaped.includes('"'), 'double quotes must not survive escaping');
    assert.strictEqual(escaped, 'x&quot; onerror=&quot;alert(1)');

    // The payload text survives inside the attribute, which is harmless. What
    // matters is that it adds no quotes of its own, so the attribute still ends
    // where the template says it does.
    const attribute = `<img src="" data-filename="${escaped}">`;
    assert.strictEqual(
        (attribute.match(/"/g) || []).length,
        4,
        'the payload must not add quotes to the surrounding markup'
    );
});

test('escapes single quotes and backticks', () => {
    assert.strictEqual(escapeHtml("a' onclick='b"), 'a&#39; onclick=&#39;b');
    assert.strictEqual(escapeHtml('a` b'), 'a&#96; b');
});

test('escapes ampersands before the entities it introduces', () => {
    assert.strictEqual(escapeHtml('&lt;'), '&amp;lt;');
});

test('renders nullish input as an empty string', () => {
    assert.strictEqual(escapeHtml(null), '');
    assert.strictEqual(escapeHtml(undefined), '');
    assert.strictEqual(escapeHtml(0), '0');
});
