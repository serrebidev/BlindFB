const assert = require('node:assert/strict');
const {Tail, VOICE_CALL, VIDEO_CALL, ACCEPT, DECLINE, decorate} = require('./chat_voice.js');

const row = (id, voice = false, mine = false) => ({id, voice, mine});
const tail = new Tail();
assert.deepEqual(tail.update([row('old', true), row('anchor')]), {added: [], play: []});
assert.deepEqual(tail.update([]), {added: [], play: []});
assert.deepEqual(tail.update([row('old', true), row('anchor')]), {added: [], play: []});
const empty = new Tail();
empty.update([]);
assert.deepEqual(empty.update([row('first', true), row('first', true)]), {
    added: [row('first', true)], play: ['first'],
});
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

// BlindFB #92: the backend's rich-attachment description rides into the row.
assert.deepEqual(decorate({
    id: 'm1', t: '9:12 PM', from: 'Karen',
    text: 'One rich content attachment attached',
    xma: 'Shared link: Big Buck Bunny. YouTube',
}, false), {
    id: 'm1', time: '9:12 PM', sender: 'Karen', mine: false,
    text: 'One rich content attachment attached', attachment: '',
    rich: 'Shared link: Big Buck Bunny. YouTube', link: '', reactions: '', voice: false,
});
assert.equal(decorate({text: 'hi'}, false).rich, '');

// BlindFB #107: the backend's open target for an attachment rides into
// the row, so Enter on the row can open it.
assert.equal(
    decorate({link: 'https://www.facebook.com/photo/?fbid=12345'}, false).link,
    'https://www.facebook.com/photo/?fbid=12345',
);
assert.equal(decorate({text: 'hi'}, false).link, '');

// Labels seen live on Facebook in English (2026-12-08): the thread header and the incoming-call dialog.
assert.ok(VOICE_CALL.test('Start a voice call') && !VOICE_CALL.test('Start a video call'));
assert.ok(VIDEO_CALL.test('Start a video call') && !VIDEO_CALL.test('Start a voice call'));
assert.ok(ACCEPT.test('Accept') && !ACCEPT.test('Decline'));
assert.ok(DECLINE.test('Decline') && !DECLINE.test('Accept'));
