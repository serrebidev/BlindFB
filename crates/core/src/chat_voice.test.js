const assert = require('node:assert/strict');
const {Tail, yankOnNewRows} = require('./chat_voice.js');

const row = (id, voice = false, mine = false) => ({id, voice, mine});
const tail = new Tail();
assert.deepEqual(tail.update([row('old', true), row('anchor')]), {added: [], play: []});
assert.deepEqual(tail.update([row('history', true), row('old', true), row('anchor')]), {added: [], play: []});
assert.deepEqual(tail.update([row('anchor'), row('new'), row('own', true, true), row('newer', true)]), {
    added: [row('new'), row('own', true, true), row('newer', true)], play: ['newer'],
});
assert.deepEqual(tail.update([row('new', true), row('own', true, true), row('newer', true)]), {
    added: [row('new', true)], play: ['new'],
});
assert.deepEqual(tail.update([row('new', true), row('own', true, true), row('newer', true)]), {added: [], play: []});
assert.deepEqual(tail.update([row('unrelated', true)]), {added: [], play: []});
assert.deepEqual(tail.update([row('unrelated', true), row('after-gap', true)]), {
    added: [row('after-gap', true)], play: ['after-gap'],
});

// Messenger L3 regression: pulse must not force-scroll the page to the
// bottom on every pulse. yankOnNewRows is the scroll step pulse() runs
// after tail.update(): it may yank only when that pulse found new rows.
const scroller = (over = {}) => ({scrollTop: 0, clientHeight: 100, scrollHeight: 1000, ...over});

// Pulse with no new rows leaves scrollTop alone (page stays mid-history).
{
    const s = scroller();
    assert.equal(yankOnNewRows(s, [], false), false);
    assert.equal(s.scrollTop, 0);
}
// Pulse with a new row still scrolls to (anchors at) the bottom.
{
    const s = scroller();
    assert.equal(yankOnNewRows(s, [row('new')], false), true);
    assert.equal(s.scrollTop, s.scrollHeight);
}
// A new row while playing does not yank (pulse defers detection anyway).
{
    const s = scroller();
    assert.equal(yankOnNewRows(s, [row('new')], true), false);
    assert.equal(s.scrollTop, 0);
}
// Already at the bottom: nothing to do, even with a new row.
{
    const s = scroller({scrollTop: 900});
    assert.equal(yankOnNewRows(s, [row('new')], false), false);
    assert.equal(s.scrollTop, 900);
}
// No scroller (no log on the page): safe no-op.
assert.equal(yankOnNewRows(null, [row('new')], false), false);

// End-to-end pulse sequence over Tail + the scroll step, as pulse() runs
// it: baseline rows, then a scrolled-up pulse with no new rows (no yank),
// then a pulse where a new row arrived (yank, row reported for autoplay).
{
    const t = new Tail();
    const s = scroller();
    t.update([row('a'), row('b', true)]);
    let added = t.update([row('a'), row('b', true)]).added;
    assert.equal(yankOnNewRows(s, added, false), false);
    assert.equal(s.scrollTop, 0);
    added = t.update([row('a'), row('b', true), row('c', true)]).added;
    assert.deepEqual(added, [row('c', true)]);
    assert.equal(yankOnNewRows(s, added, false), true);
    assert.equal(s.scrollTop, s.scrollHeight);
}
