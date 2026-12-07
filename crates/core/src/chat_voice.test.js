const assert = require('node:assert/strict');
const {Tail, isVoice} = require('./chat_voice.js');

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

// Voice detection (Messenger M4): any single voice-player control is
// enough — Facebook mounts the player lazily, so a row seen mid-render
// may have only the slider, only a play/pause button, or only <audio>.
const el = name => ({
    getAttribute: key => (key === 'aria-label' ? name : null),
    innerText: '',
});
const fakeRow = ({slider = false, audio = false, buttons = []} = {}) => ({
    querySelector: selector => {
        if (selector === 'audio') return audio ? {} : null;
        if (selector === '[role=slider][aria-valuemax]') return slider ? {} : null;
        return null;
    },
    querySelectorAll: selector => (selector === 'button,[role=button]' ? buttons : []),
});

// The old rule (slider AND play/pause) — kept as a regression guard.
assert.equal(isVoice(fakeRow({slider: true, buttons: [el('Play')]})), true);
assert.equal(isVoice(fakeRow({slider: true, buttons: [el('Pause')]})), true);
// Each control on its own now counts.
assert.equal(isVoice(fakeRow({slider: true})), true, 'slider alone is voice');
assert.equal(isVoice(fakeRow({buttons: [el('Play')]})), true, 'play button alone is voice');
assert.equal(isVoice(fakeRow({buttons: [el('Pause')]})), true, 'pause button alone is voice');
assert.equal(isVoice(fakeRow({buttons: [el('Play audio')]})), true, 'play-audio button alone is voice');
assert.equal(isVoice(fakeRow({audio: true})), true, 'audio element alone is voice');
// Ordinary rows stay non-voice.
assert.equal(isVoice(fakeRow({})), false, 'empty row is not voice');
assert.equal(isVoice(fakeRow({buttons: [el('React'), el('Reply'), el('More actions')]})), false,
    'ordinary message buttons are not voice');
assert.equal(isVoice(null), false);
assert.equal(isVoice(undefined), false);
