const { test } = require('node:test');
const assert = require('node:assert/strict');
const { createQueue } = require('./media.js');
const tick = () => new Promise(resolve => setImmediate(resolve));

test('preview queue bounds concurrency, skips obsolete work and suppresses late results', async () => {
    const queue = createQueue({ concurrency: 2 });
    let current = true;
    let running = 0;
    let peak = 0;
    const finish = [];
    const work = () => { running++; peak = Math.max(peak, running); return new Promise(resolve => finish.push(() => { running--; resolve('preview'); })); };
    const jobs = Array.from({ length: 10 }, () => queue.run(work, () => current));
    await tick();
    assert.equal(peak, 2);
    current = false;
    finish.forEach(resolve => resolve());
    assert.deepEqual(await Promise.all(jobs), Array(10).fill(undefined));
    assert.equal(finish.length, 2);
    assert.equal(await queue.run(() => 'new view'), 'new view');
});

test('queue limit and decoder failures settle without blocking later previews', async () => {
    const queue = createQueue({ concurrency: 1, capacity: 1 });
    let finish;
    const first = queue.run(() => new Promise(resolve => { finish = resolve; }));
    await tick();
    const second = queue.run(() => { throw new Error('damaged image'); });
    await assert.rejects(queue.run(() => 'overflow'), /busy/);
    finish('ok');
    assert.equal(await first, 'ok');
    await assert.rejects(second, /damaged/);
    assert.equal(await queue.run(() => 'recovered'), 'recovered');
});
