const assert = require('node:assert/strict');
const vm = require('node:vm');
const script = require('node:fs').readFileSync(__dirname + '/photo_parent.js', 'utf8');
const url = 'https://www.facebook.com/example/posts/123';
const link = (innerText, extra = {}) => ({
  innerText, href: url, closest: () => null, getAttribute: () => null, ...extra
});
async function parent(...links) {
  const document = { querySelectorAll: () => links };
  const window = { __fb: { waitFor: fn => fn(), visible: a => !a.hidden, clean: s => s.trim() } };
  return JSON.parse(await vm.runInNewContext(script, { document, window }));
}
(async () => {
  for (const label of ['Gönderiyi gör', 'View post', 'Voir la publication', 'Xem bài viết']) {
    assert.equal(await parent(link(label)), url);
  }
  const tr = link('Gönderiyi gör');
  assert.equal(await parent(link('', { getAttribute: () => 'Gönderiyi gör' })), url);
  assert.equal(await parent(tr, tr), url);
  assert.equal(await parent(tr, link('View post', { href: url + '4' })), null);
  assert.equal(await parent(link('Gönderiyi gör', { hidden: true })), null);
  assert.equal(await parent(link('Gönderiyi gör', { closest: () => true })), null);
  assert.equal(await parent(link('Gönderiyi gör ve paylaş')), null);
  assert.equal(await parent(), null);
})().catch(error => { console.error(error); process.exitCode = 1; });
