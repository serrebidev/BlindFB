const assert = require('node:assert/strict');
const {Tail} = require('./chat_voice.js');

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

// Polish Messenger: the voice clip's toggle is "Odtwórz", in no PLAY/PAUSE
// wordlist in chat_voice.js. The clip is recognised by shape alone — a seek
// slider plus a toggle button in the message row.
(async () => {
    const fs = require('node:fs');
    const vm = require('node:vm');
    let playing = false;
    const toggleBtn = {
        getAttribute: name => name === 'aria-label' ? (playing ? 'Wstrzymaj' : 'Odtwórz') : name === 'aria-pressed' ? String(playing) : null,
        click() { playing = !playing; },
    };
    const rowEl = {
        isConnected: true,
        querySelector: selector => selector.includes('slider') ? {getAttribute: () => '10'} : selector.includes('data-message-id') ? {getAttribute: () => 'm1'} : null,
        querySelectorAll: selector => selector.includes('button') ? [toggleBtn] : [],
    };
    const logEl = {querySelectorAll: selector => selector.includes('article') ? [rowEl] : []};
    const F = {
        visible: () => true, enabled: () => true, clean: t => String(t || '').trim(),
        waitFor: async fn => { const v = fn(); return v || null; }, sleep: async () => {},
        parseMessage: () => ({id: 'm1', from: 'Ann', text: '', t: '', mine: false}),
        read: async () => ({msgs: [{id: 'm1', from: 'Ann'}], complete: true}),
        mergeChunks: (...chunks) => chunks.flat(), settleBottom: async () => {}, scroller: () => null,
        threadReady: async () => true,
    };
    const document = {querySelector: selector => selector.includes('log') ? logEl : null, querySelectorAll: () => []};
    const window = {__fb: F};
    const location = {origin: 'https://www.facebook.com', pathname: '/messages/t/123/'};
    vm.runInNewContext(fs.readFileSync(__dirname + '/chat_voice.js', 'utf8'), {window, document, location});
    const api = window.__blindfbChatVoice;
    assert.equal(JSON.stringify(await api('open', 'https://www.facebook.com/messages/t/123')), '{}');
    const out = await api('read', 5);
    assert.equal(out.rows[0].voice, true, 'Polish voice clip recognised by shape (slider + toggle)');
    assert.equal(JSON.stringify(await api('play', 'm1')), '{}');
    assert.equal(playing, true, 'Polish toggle pressed by shape');
})().catch(error => {console.error(error); process.exitCode = 1;});
