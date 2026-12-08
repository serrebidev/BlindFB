const assert = require('node:assert/strict');
const {Tail, VOICE_CALL, VIDEO_CALL, ACCEPT, DECLINE} = require('./chat_voice.js');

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

// Labels seen live on Facebook in English (2026-12-08): the thread header and the incoming-call dialog.
assert.ok(VOICE_CALL.test('Start a voice call') && !VOICE_CALL.test('Start a video call'));
assert.ok(VIDEO_CALL.test('Start a video call') && !VIDEO_CALL.test('Start a voice call'));
assert.ok(ACCEPT.test('Accept') && !ACCEPT.test('Decline'));
assert.ok(DECLINE.test('Decline') && !DECLINE.test('Accept'));
