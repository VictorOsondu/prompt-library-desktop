const test = require('node:test');
const assert = require('node:assert/strict');
const { copyModel, checkedSummary } = require('./recovery.js');

test('retained copy guidance separates validation from forensic material and requires explicit images', () => {
    assert.match(copyModel({ kind: 'portable' }).note, /Not checked/);
    for (const kind of ['database', 'legacy']) {
        assert.equal(copyModel({ kind }).needsImages, true);
        assert.equal(copyModel({ kind }).action, 'Prepare Restore');
    }
    assert.match(copyModel({ kind: 'database' }).note, /may be damaged/);
    assert.equal(copyModel({ kind: 'images' }).action, null);
    assert.equal(copyModel({ kind: 'unknown' }).action, null);
});

test('only validated summaries are described as complete and missing images remain explicit', () => {
    const summary = { folder_count: 1, prompt_count: 2, attachment_count: 3, missing_attachment_count: 0 };
    assert.match(checkedSummary(summary), /^Verified complete:/);
    assert.match(checkedSummary({ ...summary, missing_attachment_count: 4 }), /^Incomplete:.*4 referenced images are missing/);
});
