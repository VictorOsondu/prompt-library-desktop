const test = require('node:test');
const assert = require('node:assert/strict');
const { shortcutMessage, healthMessage } = require('./operations.js');

test('shortcut status distinguishes preference conflicts, unavailable and uncertain registration', () => {
    assert.equal(shortcutMessage({ shortcut_state: 'active', active_shortcut: 'Ctrl+S' }).warning, false);
    const fallback = shortcutMessage({ shortcut_state: 'fallback', active_shortcut: '<key>' });
    assert.equal(fallback.warning, true);
    assert.match(fallback.text, /currently uses <key>/);
    assert.match(shortcutMessage({ shortcut_state: 'unavailable' }).text, /main window/);
    assert.match(shortcutMessage({ shortcut_state: 'needs_attention' }).text, /Restart/);
    assert.equal(shortcutMessage({ shortcut_state: 'unknown' }).warning, true);
});

test('health checks never call missing, damaged or backup-degraded libraries healthy', () => {
    const health = { database_ok: true, prompt_count: 0, attachment_count: 0, automatic_backup_count: 1 };
    assert.equal(healthMessage(health, '0 B').warning, false);
    for (const patch of [{ missing_attachment_count: 1 }, { unusable_attachment_count: 1 }, { backup_warning: 'PRIVATE PATH' }, { database_ok: false }]) {
        const result = healthMessage({ ...health, ...patch }, '0 B');
        assert.equal(result.warning, true);
        assert.match(result.text, /^Needs attention/);
        assert.ok(!result.text.includes('PRIVATE PATH'));
    }
    assert.match(healthMessage({ ...health, unusable_attachment_count: 2 }, '0 B').text, /did not change your files/);
});
