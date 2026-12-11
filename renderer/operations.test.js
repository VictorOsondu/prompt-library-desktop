const test = require('node:test');
const assert = require('node:assert/strict');
const { shortcutMessage, quickCopyShortcutMessage, healthMessage } = require('./operations.js');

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

test('quick copy status separates off, conflicts and uncertain registration', () => {
    const active = quickCopyShortcutMessage({ quickcopy_state: 'active', quickcopy_shortcut: 'Alt+Space' }, 'Alt+Space');
    assert.equal(active.warning, false);
    assert.match(active.text, /Alt\+Space/);
    assert.deepEqual(quickCopyShortcutMessage({ quickcopy_state: 'unavailable' }, ''), { warning: false, text: 'Off' });
    assert.deepEqual(quickCopyShortcutMessage({ quickcopy_state: 'unavailable' }, '  '), { warning: false, text: 'Off' });
    const conflict = quickCopyShortcutMessage({ quickcopy_state: 'unavailable' }, 'Alt+Space');
    assert.equal(conflict.warning, true);
    assert.equal(conflict.text, 'This shortcut is already in use, by another app or by Quick Save. Choose a different one.');
    const fallback = quickCopyShortcutMessage({ quickcopy_state: 'fallback', quickcopy_shortcut: '<key>' }, 'Alt+Space');
    assert.equal(fallback.warning, true);
    assert.match(fallback.text, /Quick Copy currently uses <key>/);
    assert.match(quickCopyShortcutMessage({ quickcopy_state: 'needs_attention' }, 'Alt+Space').text, /Restart/);
    assert.equal(quickCopyShortcutMessage({}, 'Alt+Space').warning, true);
});
