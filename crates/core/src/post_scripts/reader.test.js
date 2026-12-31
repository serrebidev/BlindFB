// Dependency-free DOM fixtures; never connects to Facebook or submits anything.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
require('./identities.test.js');
// labels.js is injected before reader.js, as the Rust side does.
const source = ['labels.js', 'questions.js', 'identities.js', 'reader.js'].map(file => fs.readFileSync(__dirname + '/' + file, 'utf8')).join('\n');
const W = require('./labels.js');
const ARTICLE = '[role=article][aria-label]';
const EDITOR = '[role=textbox][contenteditable=true],textarea';

function fixture(mode = false) {
  const watch = mode === true || mode === 'watch-fr', isReel = mode === 'reel' || mode === 'reel-count' || mode === 'reel-fr' || mode === 'reel-et' || mode === 'video-reel' || mode === 'untitled';
  const french = mode === 'reel-fr' || mode === 'watch-fr';
  let comments = [], focus, editor;
  const boxes = [];
  let opened = !watch, paused = false;
  let expanded = false;
  let expanding = false;
  const video = {muted: false, querySelectorAll: () => [], pause() { paused = true; }, getBoundingClientRect: () => ({height: 100, top: 0})};
  const expand = {getAttribute: () => french ? expanded ? 'Voir moins' : 'En voir plus' : expanded ? 'See less' : 'See more', isConnected: true,
    closest: () => mode === 'slow' ? {} : null,
    click() {if (mode === 'slow') expanding = true; else expanded = true;}};
  const author = {innerText: 'Reel author', href: 'https://www.facebook.com/author', closest: () => null, getAttribute: () => ''};
  const reelCard = {isConnected: true, closest: () => null, contains: () => true, querySelectorAll: selector => selector === 'a[href]' ? [author] : selector === '[role=button][aria-label]' ? (mode === 'reel-et' ? [moreOptions, openComments] : [openComments]) : selector === '[role=button],button' ? [expand] : []};
  // Estonian Facebook: words labels.js does not know. "More options" also expands, as a popup menu.
  const moreOptions = {closest: () => null, getAttribute: name => ({'aria-label': 'Veel valikuid', 'aria-expanded': 'false', 'aria-haspopup': 'menu'})[name] ?? null, click() { throw Error('pressed the menu'); }};
  video.parentElement = isReel ? reelCard : null;
  const openComments = {closest: () => null, getAttribute: name => mode === 'reel-et' ? ({'aria-label': 'Kommenteeri, 3 kommentaari', 'aria-expanded': 'false'})[name] ?? null : mode === 'reel-fr' ? 'Commenter, 1,9 K commentaires' : mode === 'watch-fr' ? 'Laissez un commentaire' : mode === 'reel-count' ? 'Comment, 6 comments' : isReel ? 'Comment' : 'Leave a comment', click() {opened = true;}};
  const cards = [{contains: () => false}, {contains: () => false}];
  // A YouTube clip shared into a post: Facebook wraps it in l.facebook.com/l.php?u=.
  const sharedVideo = {href: 'https://l.facebook.com/l.php?u=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3Dabc&h=AT0', getAttribute: () => '', closest: () => null, innerText: 'A video'};
  // A link-preview card: Facebook gives it a bare "?__cft__" href until it is focused.
  let cardHref = '?__cft__[0]=x';
  const linkCard = {get href() { return new URL(cardHref, 'https://www.facebook.com/a/posts/1').href; }, innerText: 'LOFT – Free Vintage Reverb Plugin',
    getAttribute: name => name === 'href' ? cardHref : '', closest: () => null,
    focus() { cardHref = 'https://13x.audio/products/loft?fbclid=abc'; }, blur() {}};
  const messages = mode === 'shared' || mode === 'shared-source' || mode === 'ambiguous' ? ['Poster text', 'Shared original'].map(text => ({text, closest: () => null, contains: () => false})) : [{closest: () => null, contains: () => false}];
  if (mode === 'shared') messages.push({text: 'Hidden template', visible: false, closest: () => null, contains: () => false});
  let repliesShown = false;
  const viewReplies = {innerText: '', isConnected: true, closest: () => null,
    getAttribute: () => repliesShown ? 'Hide replies' : 'View 1 reply',
    click() { if (!repliesShown) { repliesShown = true; const reply = article('2', comments[0]); reply.lines[2] = 'A hidden reply'; } }};
  let moreShown = false;
  const viewMore = {innerText: '', isConnected: true, closest: () => null,
    getAttribute: () => moreShown ? '' : 'Zobrazit další komentáře',
    click() { if (!moreShown) { moreShown = true; const extra = article('2'); extra.lines[2] = 'A later comment'; } }};
  // "Most relevant" sort: one comment is filtered out until "All comments" is chosen.
  let menuOpen = false, allShown = false;
  // Live shape (2026-11-17): no aria-label; the trigger text ends in U+FEFF and each menu item
  // is its name over a description line.
  const sortButton = {get innerText() { return (allShown ? 'All comments' : 'Most relevant') + '﻿'; }, isConnected: true, closest: () => null,
    getAttribute: () => null,
    click() { if (!allShown) menuOpen = !menuOpen; }};
  const allOption = {innerText: 'All comments\nShow all comments, including potential spam.', get isConnected() {return menuOpen;}, closest: () => null,
    getAttribute: () => null,
    click() { menuOpen = false; if (!allShown) { allShown = true; const extra = article('2'); extra.lines[2] = 'A filtered comment'; } }};
  // A load-more button Facebook never answers: the click changes nothing.
  const stuckButton = {innerText: '', isConnected: true, closest: () => null,
    getAttribute: () => 'View more comments', click() {}};
  const reactionButton = {closest: () => null, getAttribute: name => name === 'aria-label' ? "Remove Love from Post author's post" : name === 'aria-pressed' ? 'true' : ''};
  const photoLink = {href: 'https://www.facebook.com/photo/?fbid=123&fbclid=tracking', closest: () => null,
    getAttribute: () => '', querySelector: () => ({alt: 'A mountain'})};
  const commentPhoto = {...photoLink, href: 'https://www.facebook.com/photo/?fbid=456', closest: () => ({})};
  const root = {isConnected: true, getAttribute: () => mode === 'ambiguous' ? 'main' : 'dialog', contains: e => e === root || e === list || comments.includes(e) || cards.includes(e) || boxes.includes(e),    querySelector: selector => selector.includes('profile_name') ? profile : isReel && selector.includes('contenteditable') ? {} : null,
    querySelectorAll: selector => selector === 'video' && mode === 'embedded-video' ? [embeddedVideo] : selector === '[data-ad-rendering-role=like_button]' ? [reactionButton] : selector === ARTICLE ? comments : selector === 'a[href]' && mode === 'post-photo' ? [photoLink, photoLink, commentPhoto] : selector === 'a[href]' && mode === 'external-video' ? [sharedVideo] : selector === 'a[href]' && mode === 'card' ? [linkCard] : selector === '[data-ad-rendering-role=profile_name]' && mode === 'shared-source' ? profiles : selector === '[role=button],button' && mode === 'slow' ? [expand] : selector === '[role=button],button' && mode === 'replies' ? [viewReplies] : selector === '[role=button],button' && mode === 'more' ? [viewMore] : selector === '[role=button],button' && mode === 'sorted' ? [sortButton] : selector === '[role=menuitem],[role=option],[role=button],button' && mode === 'sorted' ? (menuOpen ? [allOption] : []) : selector === '[role=button],button' && mode === 'stuck' ? [stuckButton] : selector === 'a[href]' && mode === 'story' ? [{href: 'https://www.facebook.com/alice', innerText: 'Alice', closest: () => null, getAttribute: () => ''}] : selector === '[dir=auto]' && mode === 'story' ? [{innerText: '2h', closest: () => null}, {innerText: 'Sunset over the bay', closest: () => null}] : selector === 'img' && mode === 'story' ? [{alt: 'A sunset', naturalWidth: 1080, closest: () => null}] : selector.includes('story_message') ? watch ? [] : messages : selector.includes('text-align') && watch ? [{closest: () => null, contains: () => false}] : selector === EDITOR ? boxes : []};
  const profile = {innerText: 'Post author', closest: () => null, parentElement: {parentElement: {parentElement: {querySelectorAll: () => []}}}};
  let revealed = false;
  const sourceLink = {get href() {return revealed ? 'https://www.facebook.com/bistro/posts/2?__cft__[0]=tracking' : 'https://www.facebook.com/a/posts/1?__cft__[0]=tracking';},
    getAttribute: () => revealed ? '/bistro/posts/2' : '?__cft__[0]=tracking', closest: () => null,
    focus() {revealed = true;}, blur() {}};
  const headerLink = (href, comment = false) => ({href, getAttribute: () => href, closest: () => comment ? {} : null});
  profile.parentElement.parentElement.parentElement.querySelectorAll = () => [headerLink('https://www.facebook.com/a/posts/1'), headerLink('https://www.facebook.com/alice')];
  const profiles = [profile, {innerText: 'Big Feast Bistro + Retail', closest: () => null,
    parentElement: {parentElement: {parentElement: {querySelectorAll: () => [sourceLink,
      headerLink('https://www.facebook.com/bistro'),
      headerLink('https://www.facebook.com.evil/bistro/posts/2'),
      headerLink('https://www.facebook.com/bistro/posts/2?comment_id=3'),
      headerLink('https://www.facebook.com/bistro/posts/3', true)]}}}},
    {innerText: 'Hidden template', visible: false, closest: () => null},
    {innerText: 'Comment author', closest: () => ({}), parentElement: {parentElement: {parentElement: {querySelectorAll() {throw Error('Do not inspect comment headers');}}}}}];
  const embeddedVideo = {...video, closest: () => null};
  const embeddedFiber = {stateNode: embeddedVideo, return: {memoizedProps: {coreVideoPlayerMetaData: {videoFBID: '456'}}}};
  const mount = {'__reactContainer$fixture': {child: {stateNode: video, sibling: embeddedFiber,
    return: {memoizedProps: {coreVideoPlayerMetaData: {videoFBID: '999'}}}}}};
  const document = {
    querySelectorAll: selector => selector === '[id^="mount_"]' && mode === 'embedded-video' ? [mount] : selector === 'video' ? [video] : selector === '[role=button][aria-label]' ? [openComments] : (selector === '[role=dialog]' && watch || selector === '[role=complementary]' && isReel) && opened ? [root] : [],
    querySelector: () => opened ? {closest: () => root} : null,
    createTreeWalker(article) {
      let index = 0;
      const lines = article === reelCard ? mode === 'untitled' ? ['Reel author'] : ['Reel author', expanded ? 'Entire reel caption' : 'Short caption…', 'See less', '::-webkit-scrollbar {width: 7px;}'] : article.lines;
      return {nextNode() {
        if (index >= lines.length) return null;
        const at = index++;
        const line = lines[at];
        // A line is plain text, or {text|alt, block} when it shares a text block with its neighbours.
        if (line.alt) return {nodeType: 1, tagName: 'IMG', alt: line.alt, closest: selector => selector === '[dir=auto]' ? line.block : article.closest(selector), getAttribute: () => ''};
        if (line.text !== undefined) return {nodeValue: line.text, parentElement: {closest: selector => selector === '[dir=auto]' ? line.block || null : line.button && selector === '[role=button],button' ? {innerText: line.text} : line.hidden && selector.includes('[aria-hidden=true]') ? {} : article.closest(selector)}};
        return {nodeValue: line, parentElement: article === reelCard && at >= 2 ? {closest: () => true} : article};
      }};
    },
    get activeElement() { return focus; }
  };
  // Document order of comments and boxes, for compareDocumentPosition.
  const order = [];
  const place = element => {
    element.compareDocumentPosition = other => order.indexOf(other) > order.indexOf(element) ? 4 : 2;
    order.push(element);
    return element;
  };
  const list = {contains: e => comments.includes(e) || list === e || boxes.includes(e) && e.inList, parentElement: root};
  // Issue #39: a dialog comment pane with no load-more button at all; each
  // scroll to the bottom loads one more comment, three times, then no more.
  if (mode === 'scroll') {
    let batches = 0;
    Object.defineProperties(list, {
      scrollHeight: {get: () => 1000},
      clientHeight: {value: 100},
      scrollTop: {set: () => { if (batches < 3) { batches++; article(String(comments.length + 1)); } }}
    });
  }
  function article(id, parent = null) {
    const element = {
      lines: ['Comment author', '1h', 'Complete comment body'], isConnected: true,
      getAttribute: () => 'Comment author', closest: selector => selector === ARTICLE ? element : null,
      contains: e => e === element,
      parentElement: {closest: () => parent, contains: e => e === element, parentElement: list},
      querySelectorAll: selector => selector === 'a[href]' ? [{closest: () => element, href: `https://www.facebook.com/a/posts/1?comment_id=${parent ? (parent.parentId || parent.id) : id}${parent ? '&reply_comment_id=' + id : ''}`}]
        : selector === EDITOR ? editor && editor.parent === element ? [editor] : [] : element.actions || [], id
    };
    if (parent) element.parentId = parent.parentId || parent.id;
    comments.push(element);
    return place(element);
  }
  function box(parent, name, inList) {
    const made = place({parent, inList, innerText: '', isConnected: true, closest: () => parent, scrollIntoView() {}, getAttribute: () => name, blur() { if (focus === made) focus = null; }});
    boxes.push(made);
    editor = made;
    return made;
  }
  const makeEditor = (parent, name = 'Write a comment') => box(parent, name, parent !== null);
  const replyBox = name => box(null, name, true);
  // Pressing Reply focuses the given box, and Facebook may prefill it with a name.
  const replyAction = (owner, target, prefill = '', text = 'Reply') => ({closest: () => owner, getAttribute: () => text, click() { target.innerText = prefill; focus = target; }});
  let named = null, collapsed = false, now = 0;
  const F = {
    canon: href => {const url = new URL(href); return url.pathname;},
    profilePath: href => {const m = /^\/([A-Za-z0-9.]{3,})\/?$/.exec(new URL(href).pathname); return m ? '/' + m[1] : null;},
    clean: text => text.trim(), TIME: /^\d+h$/, visible: element => element.visible !== false, enabled: () => true,
    vtext: scope => scope === reelCard ? ['Reel author', expanded ? 'Entire reel caption' : 'Short caption…', 'See more', 'Following', '::-webkit-scrollbar {width: 7px;}'] : ['Post author', '1h'],
    postText: element => element === reelCard ? ['Reel author', expanded ? 'Entire reel caption' : 'Short caption…', 'See more', 'Following'].join('\n') : mode === 'slow' && !expanded ? 'Short caption… See more' : element.text || 'Entire post text',
    postRoot: () => root,
    postCards: () => mode === 'ambiguous' ? cards : [root], waitFor: async (predicate, timeout) => {
      const found = predicate();
      if (!found && expanding) {expanded = true; expanding = false; return predicate();}
      if (!found) now += timeout || 0;
      return found;
    }, sleep: async () => {},
    // The reader names the box it wants; the fixture gives one ref per matching textbox.
    pageSnapshot: name => {
      const matches = named || boxes.filter(element => element.getAttribute() === name);
      return matches.map((element, index) => `ref${index}\ttextbox\t${name}\t[redacted]`).join('\n');
    },
    pageTarget: ref => {
      const matches = named || boxes.filter(element => element.getAttribute() === F.lastName);
      focus = matches[Number(ref.slice(3))] || editor;
    }
  };
  const snapshot = F.pageSnapshot;
  F.pageSnapshot = name => { F.lastName = name; return snapshot(name); };
  let onMutation;
  class MutationObserver {
    constructor(callback) { onMutation = callback; }
    observe() {}
    disconnect() { onMutation = undefined; }
  }
  const scan = document.querySelectorAll;
  document.querySelectorAll = selector => selector === '[role=menuitem],[role=option],[role=button],button' && mode === 'sorted'
    ? root.querySelectorAll(selector) : scan(selector);
  const window = {__fb: F};
  vm.runInNewContext(source, {window, document, MutationObserver, location: {href: mode === 'video-reel' ? 'https://www.facebook.com/reel/123/' : 'https://www.facebook.com/a/posts/1'}, Node: {DOCUMENT_POSITION_PRECEDING: 2, DOCUMENT_POSITION_FOLLOWING: 4}, NodeFilter: {SHOW_TEXT: 4, SHOW_ELEMENT: 1}, URL, Date: {now: () => now}, innerHeight: 600,
    getSelection: () => ({selectAllChildren() {}, collapseToEnd() { collapsed = true; }})});
  return {api: window.__blindfbPost, F, document, scope: isReel ? reelCard : root, article, makeEditor, replyBox, replyAction, remove: e => {e.isConnected = false;}, snapshot: value => { named = value; }, mutate: () => onMutation?.(), get focused() {return focus;}, get collapsed() {return collapsed;}, set comments(value) {comments = value;}, get paused() {return paused;}, get timeSpentWaiting() {return now;}};
}

// Facebook's CometUFIReactButtonBase exposes React only while the Like button has
// keyboard focus, and calls it "Change <reaction> reaction" after a selection.
function reactionFixture({watch = false, selected = 'none', focusOnly = false, duplicate = false, confirm = true} = {}) {
  const f = fixture(watch || 'reel');
  let opened = false, focused = false, clicks = 0;
  const title = kind => kind[0].toUpperCase() + kind.slice(1);
  const button = {closest: () => null, getAttribute: name => name === 'aria-label'
    ? selected === 'none' ? watch ? "React with Like to Post author's post" : 'Like, 434 reactions'
      : 'Remove ' + title(selected) + (watch ? " from Post author's post" : ', 435 reactions')
    : null,
    focus() { focused = true; },
    click() { clicks++; if (confirm) selected = selected === 'none' ? 'like' : 'none'; }};
  const trigger = {closest: () => null, get visible() {return !focusOnly || focused;},
    getAttribute: name => name === 'aria-label' ? selected === 'none' ? watch ? "React to Post author's post" : 'React' : 'Change ' + title(selected) + ' reaction' : null,
    click() { opened = true; }};
  const choices = ['like', 'love', 'care', 'haha', 'wow', 'sad', 'angry'].map(kind => ({
    getAttribute: () => title(kind), click() { clicks++; if (confirm) selected = kind; opened = false; }
  }));
  const picker = {getAttribute: () => 'Reactions', querySelectorAll: () => choices};
  const query = f.scope.querySelectorAll;
  f.scope.querySelectorAll = selector => selector === '[role=button][aria-label]'
    ? [...query(selector), button, trigger, ...(duplicate ? [trigger] : [])]
    : selector === '[data-ad-rendering-role=like_button]' ? [button] : query(selector);
  const dialogs = f.document.querySelectorAll;
  f.document.querySelectorAll = selector => selector === '[role=dialog]' && opened ? [picker] : dialogs(selector);
  return {...f, get selected() {return selected;}, get clicks() {return clicks;}};
}

(async () => {
  for (const layout of ['reused', 'replaced', 'menu', 'fallback', 'unchanged', 'rerendered', 'late', 'none']) {
    const f = fixture();
    await f.api.initialize('https://www.facebook.com/a/posts/1');
    const post = f.scope;
    post.closest = () => null;
    let routeClicks = 0, shareClicks = 0, layers = [post];
    const controls = new Map();
    const button = (owner, name, click = () => {}) => ({
      isConnected: true, getAttribute: key => key === 'aria-label' ? name : null,
      closest: selector => selector.includes('[role=dialog]') ? owner : null, click
    });
    const layer = role => ({
      isConnected: true, getAttribute: key => key === 'role' ? role : null,
      closest: () => null, contains: () => false, querySelectorAll: () => []
    });
    const menu = layer('menu');
    const editor = layout === 'reused' ? post : layer('dialog');
    const submit = button(editor, 'Share now', () => { shareClicks++; editor.isConnected = false; });
    const privacy = button(editor, 'Edit privacy, Sharing with Friends');
    const showEditor = () => {
      controls.set(editor, layout === 'reused' ? [trigger, submit, privacy] : [submit, privacy]);
      layers = [editor];
    };
    const route = button(menu, 'Share to Feed', () => { routeClicks++; showEditor(); });
    const trigger = button(post, 'Partager', () => {
      if (layout === 'unchanged') return;
      if (layout === 'rerendered') {
        controls.set(post, [button(post, 'Partager', () => shareClicks++)]);
        return;
      }
      controls.set(post, []);
      if (layout === 'menu') { controls.set(menu, [route]); layers = [post, menu]; }
      else {
        if (layout === 'replaced') post.isConnected = false;
        showEditor();
      }
    });
    // Facebook draws a post's action buttons seconds after the post itself (live 2026-12-30).
    controls.set(post, layout === 'late' || layout === 'none' ? [] : [trigger]);
    for (const node of new Set([post, menu, editor])) {
      const query = node.querySelectorAll;
      node.querySelectorAll = selector => selector.includes('[role=button]')
        ? controls.get(node) || [] : query(selector);
    }
    f.document.querySelectorAll = selector => selector === '[role=button],button'
      ? layers.flatMap(node => controls.get(node) || []) : selector.includes('[role=dialog]')
        ? layers.filter(node => node !== menu || selector.includes('[role=menu]')) : [];
    f.F.pageSnapshot = name => `ref\tbutton\t${name}\t`;
    f.F.waitFor = async find => {
      const now = find();
      if (now) return now;
      if (layout === 'late' && !routeClicks && !controls.get(post).length && layers[0] === post) controls.set(post, [trigger]);
      return find();
    };
    if (layout === 'none') {
      await assert.rejects(f.api.shareTarget(), /no unique Share button/);
      continue;
    }
    assert.equal(JSON.parse(await f.api.shareTarget()), 'ref');
    if (layout !== 'fallback') trigger.click(); // The trusted browser click has already happened.
    if (layout === 'unchanged' || layout === 'rerendered') {
      await assert.rejects(f.api.shareOpen(true), /did not open its share dialog/);
    } else {
      assert.equal(JSON.parse(await f.api.shareOpen(layout !== 'fallback')).audience, 'Friends', layout);
      assert.equal(routeClicks, layout === 'menu' ? 1 : 0);
    }
    assert.equal(shareClicks, 0, 'opening a share must never publish');
    if (layout === 'reused' || layout === 'replaced') {
      assert.equal(await f.api.shareNow(), 'shared');
      assert.equal(shareClicks, 1, 'only explicit confirmation publishes the fixture');
    }
  }

  // The choice window in a language labels.js has no share-sheet words for
  // (Brandon's Estonian Facebook; Russian likewise): no row matches
  // "Share to Feed", so the window must be recognised by its shape and its
  // first row pressed, or sharing fails for every post.
  for (const shareText of [
    {trigger: 'Jaga kasutaja Post author postitust',
     rows: ['Jaga uudisvoos', 'Jaga oma loos', 'Saada Messengeris', 'Jaga grupis', 'Jaga sõbra profiilil'],
     privacy: 'Muuda privaatsust. Jagamine: Sõbrad.', audience: 'Sõbrad', submit: 'Jaga'},
    {trigger: 'Поделиться публикацией пользователя Post author',
     rows: ['Поделиться в ленте', 'Поделиться в истории', 'Отправить в Messenger', 'Поделиться в группе', 'Поделиться на странице друга'],
     privacy: 'Изменить конфиденциальность. Аудитория: Друзья.', audience: 'Друзья', submit: 'Поделиться'},
  ]) {
    const f = fixture();
    await f.api.initialize('https://www.facebook.com/a/posts/1');
    const post = f.scope;
    post.closest = () => null;
    let routeClicks = 0, wrongClicks = 0, shareClicks = 0, layers = [post];
    const controls = new Map();
    const button = (owner, name, click = () => {}) => ({
      isConnected: true, getAttribute: key => key === 'aria-label' ? name : null,
      closest: selector => selector.includes('[role=dialog]') ? owner : null, click
    });
    const layer = role => ({
      isConnected: true, getAttribute: key => key === 'role' ? role : null,
      closest: () => null, contains: () => false, querySelectorAll: () => []
    });
    const menu = layer('menu');
    const editor = layer('dialog');
    const submit = button(editor, shareText.submit, () => { shareClicks++; editor.isConnected = false; });
    const privacy = button(editor, shareText.privacy);
    const showEditor = () => { controls.set(editor, [submit, privacy]); layers = [editor]; };
    const rows = shareText.rows.map((name, index) => button(menu, name,
      index === 0 ? () => { routeClicks++; showEditor(); } : () => { wrongClicks++; }));
    const trigger = button(post, shareText.trigger, () => { controls.set(post, []); controls.set(menu, rows); layers = [post, menu]; });
    controls.set(post, [trigger]);
    for (const node of new Set([post, menu, editor])) {
      const query = node.querySelectorAll;
      node.querySelectorAll = selector => selector.includes('[role=button]')
        ? controls.get(node) || [] : query(selector);
    }
    f.document.querySelectorAll = selector => selector === '[role=button],button'
      ? layers.flatMap(node => controls.get(node) || []) : selector.includes('[role=dialog]')
        ? layers.filter(node => node !== menu || selector.includes('[role=menu]')) : [];
    f.F.pageSnapshot = name => `ref\tbutton\t${name}\t`;
    f.F.waitFor = async find => find() || find();
    assert.equal(JSON.parse(await f.api.shareTarget()), 'ref');
    trigger.click(); // The trusted browser click has already happened.
    assert.equal(JSON.parse(await f.api.shareOpen(true)).audience, shareText.audience);
    assert.equal(routeClicks, 1, 'the first choice row opens the editor');
    assert.equal(wrongClicks, 0, 'no other share target is pressed');
    assert.equal(shareClicks, 0, 'opening a share must never publish');
    assert.equal(await f.api.shareNow(), 'shared');
    assert.equal(shareClicks, 1, 'only explicit confirmation publishes the fixture');
  }

  const photoLinks = fs.readFileSync(__dirname + '/photo-links.js', 'utf8');
  const link = (href, excluded = false) => ({href, closest: () => excluded ? {} : null});
  const postWithPhotos = {
    closest: () => null,
    querySelectorAll: () => [
      link('https://www.facebook.com/photo/?fbid=123&fbclid=tracking'),
      link('https://www.facebook.com/photo.php?fbid=123&set=pcb.5'),
      link('https://www.facebook.com/photo/?fbid=987', true),
      link('https://example.org/photo/?fbid=999'),
      link('https://www.facebook.com/photo/?fbid=321&set=pcb.5'),
    ],
  };
  const location = {pathname: '/a/posts/1', href: 'https://www.facebook.com/a/posts/1'};
  const result = await vm.runInNewContext(photoLinks, {
    URL, location, window: {__fb: {waitFor: async find => find(), postRoot: () => postWithPhotos, visible: () => true}},
  });
  assert.deepEqual(JSON.parse(result), [
    'https://www.facebook.com/photo/?fbid=123',
    'https://www.facebook.com/photo/?fbid=321&set=pcb.5',
  ]);
  for (const [text, expected] of [
    ['React with Like to Love\'s post', 'none'], ["Remove Love from Like's post", 'love'],
    ['Réagir avec J’aime à la publication de X', 'none'], ['Retirer J’adore de la publication de X', 'love'],
    ['Поставить Нравится публикации X', 'none'], ['Удалить Супер из публикации X', 'love'],
    ['Удалить реакцию "Нравится"', 'like'], ['Eemalda Armastan kasutaja X postitusest', 'love']
  ]) assert.equal(W.reelReaction(text, null), expected, text);
  for (const options of [{focusOnly: true}, {selected: 'love'}, {watch: true}, {watch: true, selected: 'love'}]) {
    const f = reactionFixture(options);
    await f.api.initialize(options.watch ? 'https://www.facebook.com/page/videos/123/' : 'https://www.facebook.com/reel/123/');
    await f.api.reelReact('wow');
    assert.equal(f.selected, 'wow', JSON.stringify(options));
    assert.equal(f.clicks, 1);
    await f.api.reelReact('wow');
    assert.equal(f.clicks, 1, 'repeating a confirmed reaction must not toggle it');
    await f.api.reelReact('none');
    assert.equal(f.selected, 'none');
  }
  const uncertain = reactionFixture({confirm: false});
  await uncertain.api.initialize('https://www.facebook.com/reel/123/');
  await assert.rejects(uncertain.api.reelReact('like'), /did not confirm the reaction/);
  const duplicateReaction = reactionFixture({duplicate: true});
  await duplicateReaction.api.initialize('https://www.facebook.com/reel/123/');
  await assert.rejects(duplicateReaction.api.reelReact('love'), /no unique React button/);
  assert.equal(duplicateReaction.clicks, 0, 'ambiguous controls must never change a reaction');
  const ownState = JSON.parse(await fixture().api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(ownState.reaction_label, "Remove Love from Post author's post");
  assert.equal(ownState.reaction_pressed, true);
  const estonian = fixture();
  const estonianComment = estonian.article('81');
  let estonianLike = 'Meeldib', likeClicks = 0;
  const likeButton = {closest: () => estonianComment, isConnected: true, className: '',
    getAttribute: name => name === 'aria-label' ? estonianLike : null,
    click() { likeClicks++; estonianLike = estonianLike === 'Meeldib' ? 'Eemalda Meeldib' : 'Meeldib'; }};
  estonianComment.actions = [likeButton,
    {closest: () => estonianComment, getAttribute: () => 'Reageeri'}];
  const unliked = JSON.parse(await estonian.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(unliked.comments[0].reaction_label, 'Meeldib');
  const liked = JSON.parse(await estonian.api.like('81', 'like'));
  assert.equal(liked.comments[0].reaction_label, 'Eemalda Meeldib');
  await estonian.api.like('81', 'like');
  assert.equal(likeClicks, 1, 'retry must preserve the selected reaction');
  await estonian.api.like('81', 'none');
  assert.equal(likeClicks, 2);
  estonianComment.actions.push({...likeButton});
  await assert.rejects(estonian.api.like('81', 'like'), /no unique Like button/);
  assert.equal(likeClicks, 2, 'ambiguous buttons must not change a reaction');
  const slow = fixture('slow');
  assert.equal(JSON.parse(await slow.api.initialize('https://www.facebook.com/a/posts/1')).text, 'Entire post text');
  const shared = fixture('shared');
  assert.equal(JSON.parse(await shared.api.initialize('https://www.facebook.com/a/posts/1')).text, 'Poster text\nShared original');
  const sourced = JSON.parse(await fixture('shared-source').api.initialize('https://www.facebook.com/a/posts/1'));
  // The source's name link also rides along, marked as a profile for the app to open.
  assert.equal(sourced.share.source, 'Big Feast Bistro + Retail');
  assert.equal(sourced.share.same, false);
  assert.equal(sourced.share.kind, 'post');
  assert.deepEqual(sourced.links, [{label: 'Post author', url: 'https://www.facebook.com/alice', profile: '/alice'}, {label: 'Big Feast Bistro + Retail', originalAuthor: 'Big Feast Bistro + Retail', url: 'https://www.facebook.com/bistro/posts/2'},
    {label: 'Big Feast Bistro + Retail', url: 'https://www.facebook.com/bistro', profile: '/bistro'}]);
  // Same name alone, a group link, a tag and a second URL for the
  // current post do not establish a reshare.
  const sharingCase = async (paths, owner = 'bistro') => {
    const f = fixture('shared-source');
    const [, source] = f.scope.querySelectorAll('[data-ad-rendering-role=profile_name]');
    const link = path => ({href: 'https://www.facebook.com/' + path,
      getAttribute: () => '/' + path, closest: () => null});
    f.F.canon = href => new URL(href).pathname + new URL(href).search;
    const profilePath = f.F.profilePath;
    f.F.profilePath = href => new URL(href).pathname === '/photo/' ? null : profilePath(href);
    source.parentElement.parentElement.parentElement.querySelectorAll = () =>
      [link(owner), ...paths.map(link)];
    return JSON.parse(await f.api.initialize('https://www.facebook.com/a/posts/1')).share;
  };
  for (const paths of [[], ['a/posts/1'], ['bistro/posts/1'], ['groups/123/posts/2'],
      ['other/posts/2'], ['bistro/posts/2', 'bistro/posts/3']]) {
    assert.deepEqual(await sharingCase(paths), {});
  }
  assert.equal((await sharingCase(['alice/posts/2'], 'alice')).same, true);
  assert.equal((await sharingCase(['bistro/videos/2'])).kind, 'video');
  assert.equal((await sharingCase(['reel/2'])).kind, 'reel');
  assert.equal((await sharingCase(['photo/?fbid=2'])).kind, 'photo');
  const orderedShare = fixture('shared-source');
  const shareQuery = orderedShare.scope.querySelectorAll;
  const profileSelector = '[data-ad-rendering-role=profile_name]';
  const messageSelector = '[data-ad-rendering-role=story_message]';
  const [sharer, source] = shareQuery(profileSelector);
  const [own, original] = shareQuery(messageSelector);
  const [like] = shareQuery('[data-ad-rendering-role=like_button]');
  const order = [sharer, own, source, original, like];
  for (const element of order) {
    element.compareDocumentPosition = other => order.indexOf(element) < order.indexOf(other) ? 4 : 2;
  }
  orderedShare.scope.querySelectorAll = selector => selector === profileSelector ? [sharer, source] : shareQuery(selector);
  const ordered = JSON.parse(await orderedShare.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(ordered.author, 'Post author');
  assert.equal(ordered.share.caption, 'Poster text');
  assert.equal(ordered.share.original, 'Shared original');
  assert.equal(ordered.text, 'Poster text\nBig Feast Bistro + Retail\nShared original');
  // A comment's own links ride along with it: the redirect unwraps, the
  // author link and the comment permalink stay out.
  const linkedFixture = fixture();
  const linkedComment = linkedFixture.article('9');
  linkedComment.querySelectorAll = selector => selector === 'a[href]' ? [
    {closest: () => linkedComment, href: 'https://www.facebook.com/comment.author', getAttribute: () => '/comment.author', innerText: 'Comment author'},
    {closest: () => linkedComment, href: 'https://www.facebook.com/a/posts/1?comment_id=9', getAttribute: () => '/a/posts/1?comment_id=9', innerText: '1h'},
    {closest: () => linkedComment, href: 'https://l.facebook.com/l.php?u=https%3A%2F%2Fexample.com%2Fstory%3Fa%3D1&h=xyz', getAttribute: () => 'https://l.facebook.com/l.php?u=x', innerText: 'example.com/story'},
    {closest: () => linkedComment, href: 'https://othersite.org/page?fbclid=zz', getAttribute: () => 'https://othersite.org/page?fbclid=zz', innerText: 'Other Site'},
    // Another site's pages may use Facebook's UI shapes: they are real links.
    {closest: () => linkedComment, href: 'https://www.tiktok.com/hashtag/cats', getAttribute: () => 'https://www.tiktok.com/hashtag/cats', innerText: '#cats'},
    {closest: () => linkedComment, href: 'https://example.org/story?comment_id=42', getAttribute: () => 'https://example.org/story?comment_id=42', innerText: 'story'},
    {closest: () => linkedComment, href: 'https://www.facebook.com/hashtag/news', getAttribute: () => '/hashtag/news', innerText: '#news'},
  ] : [];
  linkedFixture.article('10');
  const linkedDetail = JSON.parse(await linkedFixture.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.deepEqual(linkedDetail.comments.find(c => c.id === '9').links, [
    {label: 'example.com/story', url: 'https://example.com/story?a=1'},
    {label: 'Other Site', url: 'https://othersite.org/page'},
    {label: '#cats', url: 'https://www.tiktok.com/hashtag/cats'},
    {label: 'story', url: 'https://example.org/story?comment_id=42'},
  ]);
  assert.deepEqual(linkedDetail.comments.find(c => c.id === '10').links, []);
  // Issue #84: comment identity comes from the author header only. A profile
  // link in the body (a mention) names someone else and must not become the
  // commenter's reference; two authors sharing a name resolve independently.
  const mentionFixture = fixture();
  const mentionComment = mentionFixture.article('11');
  mentionComment.querySelectorAll = selector => selector === 'a[href]' ? [
    {closest: () => mentionComment, href: 'https://www.facebook.com/a/posts/1?comment_id=11', getAttribute: () => '/a/posts/1?comment_id=11', innerText: '1h'},
    {closest: () => mentionComment, href: 'https://www.facebook.com/mentioned.person', getAttribute: () => '/mentioned.person', innerText: 'Mentioned Person'},
  ] : [];
  mentionComment.lines[2] = 'Thanks Mentioned Person';
  const mentionDetail = JSON.parse(await mentionFixture.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(mentionDetail.comments[0].author, 'Comment author');
  assert.equal(mentionDetail.comments[0].author_ref, null, 'a mentioned profile must not stand in for an unlinked author');
  const headerFixture = fixture();
  const headerComment = headerFixture.article('12');
  headerComment.querySelectorAll = selector => selector === 'a[href]' ? [
    {closest: () => headerComment, href: 'https://www.facebook.com/mentioned.person', getAttribute: () => '/mentioned.person', innerText: 'Mentioned Person'},
    {closest: () => headerComment, href: 'https://www.facebook.com/comment.author', getAttribute: () => '/comment.author', innerText: 'Comment author'},
    {closest: () => headerComment, href: 'https://www.facebook.com/a/posts/1?comment_id=12', getAttribute: () => '/a/posts/1?comment_id=12', innerText: '1h'},
  ] : [];
  const headerDetail = JSON.parse(await headerFixture.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(headerDetail.comments[0].author_ref, '/comment.author', 'the header link wins over a body mention');
  const twinFixture = fixture();
  const twinLinked = twinFixture.article('13');
  twinLinked.lines[0] = 'Same Name';
  twinLinked.querySelectorAll = selector => selector === 'a[href]' ? [
    {closest: () => twinLinked, href: 'https://www.facebook.com/first.person', getAttribute: () => '/first.person', innerText: 'Same Name'},
    {closest: () => twinLinked, href: 'https://www.facebook.com/a/posts/1?comment_id=13', getAttribute: () => '/a/posts/1?comment_id=13', innerText: '1h'},
  ] : [];
  const twinPlain = twinFixture.article('14');
  twinPlain.lines[0] = 'Same Name';
  const twinDetail = JSON.parse(await twinFixture.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(twinDetail.comments.find(c => c.id === '13').author_ref, '/first.person');
  assert.equal(twinDetail.comments.find(c => c.id === '14').author_ref, null, 'an unlinked author sharing a name keeps no reference');
  const ambiguous = fixture('ambiguous');
  await assert.rejects(ambiguous.api.initialize('https://www.facebook.com/a/posts/1'), /More than one post/);
  const reel = fixture('reel');
  const reeled = JSON.parse(await reel.api.initialize('https://www.facebook.com/reel/123/'));
  assert.equal(reeled.text, 'Entire reel caption');
  assert.equal(reeled.author, 'Reel author');
  assert.equal(reeled.video, 'https://www.facebook.com/reel/123/');
  const counted = JSON.parse(await fixture('reel-count').api.initialize('https://www.facebook.com/reel/123/'));
  assert.equal(counted.text, 'Entire reel caption');
  // A French Facebook account: "Commenter, 1,9 K commentaires" and "En voir plus".
  const french = JSON.parse(await fixture('reel-fr').api.initialize('https://www.facebook.com/reel/123/'));
  assert.equal(french.text, 'Entire reel caption');
  assert.equal(french.author, 'Reel author');
  // A language labels.js has no words for: the Comment button is found by what it does.
  const unknownWords = JSON.parse(await fixture('reel-et').api.initialize('https://www.facebook.com/reel/123/'));
  assert.equal(unknownWords.text, 'Entire reel caption');
  assert.equal(unknownWords.video, 'https://www.facebook.com/reel/123/');
  // Facebook sends a /videos/ link on to the reel viewer.
  const redirected = JSON.parse(await fixture('video-reel').api.initialize('https://www.facebook.com/page/videos/123/'));
  assert.equal(redirected.text, 'Entire reel caption');
  assert.equal(redirected.video, 'https://www.facebook.com/page/videos/123/');
  const watchedFr = JSON.parse(await fixture('watch-fr').api.initialize('https://www.facebook.com/page/videos/123/'));
  assert.equal(watchedFr.text, 'Entire post text');
  const untitled = fixture('untitled');
  assert.equal(JSON.parse(await untitled.api.initialize('https://www.facebook.com/reel/123/')).text, '');
  // A story opens in the reader (issue #89): author, time and overlay text,
  // no comments, and no video for a photo story (the app offers the viewer).
  const storyDetail = JSON.parse(await fixture('story').api.initialize('https://www.facebook.com/stories/10156970495512889/?source=notification'));
  assert.equal(storyDetail.author, 'Alice');
  assert.equal(storyDetail.time, '2h');
  assert.equal(storyDetail.text, 'Sunset over the bay');
  assert.deepEqual(storyDetail.comments, []);
  assert.equal(storyDetail.video, null);
  assert.equal(JSON.parse(await untitled.api.setTitle('Dedicated To Bart Simpson')).text, 'Dedicated To Bart Simpson');
  assert.equal(JSON.parse(await untitled.api.read()).text, 'Dedicated To Bart Simpson');
  assert.equal(JSON.parse(await reel.api.setTitle('Other title')).text, 'Entire reel caption');
  const embedded = JSON.parse(await fixture('embedded-video').api.initialize('https://www.facebook.com/groups/example/posts/123/'));
  assert.equal(embedded.video, 'https://www.facebook.com/watch/?v=456');
  const sharedVideo = JSON.parse(await fixture('external-video').api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(sharedVideo.video, 'https://www.youtube.com/watch?v=abc');
  assert.deepEqual(sharedVideo.links, [{label: 'A video', url: 'https://www.youtube.com/watch?v=abc'}]);
  const carded = JSON.parse(await fixture('card').api.initialize('https://www.facebook.com/a/posts/1'));
  assert.deepEqual(carded.links, [{label: 'LOFT – Free Vintage Reverb Plugin', url: 'https://13x.audio/products/loft'}]);
  const watch = fixture(true);
  const watched = JSON.parse(await watch.api.initialize('https://www.facebook.com/page/videos/123/'));
  assert.equal(watched.author, 'Post author');
  assert.equal(watched.text, 'Entire post text');
  assert.equal(watch.paused, true);

  // Facebook draws a post's comments seconds after the post (live 2026-12-30): an empty pane
  // is not a post without comments until its comment box is there too.
  const late = fixture(), lateWait = late.F.waitFor;
  late.F.waitFor = async (predicate, timeout) => {
    if (!late.scope.querySelectorAll(ARTICLE).length) { late.article('1'); late.article('2', late.scope.querySelectorAll(ARTICLE)[0]); }
    return lateWait(predicate, timeout);
  };
  late.makeEditor(null);
  const behind = late.document.querySelectorAll;
  late.document.querySelectorAll = selector => selector === ARTICLE ? [{}] : behind(selector);
  const lateDetail = JSON.parse(await late.api.initialize('https://www.facebook.com/a/posts/1?comment_id=1&reply_comment_id=2'));
  assert.deepEqual(lateDetail.comments.map(comment => comment.id), ['1', '2'], 'comments drawn after the post must be read');
  const pane = fixture(), paneScan = pane.scope.querySelectorAll;
  pane.scope.querySelectorAll = selector => selector === '[data-ad-rendering-role=comment_button]' ? [{closest: () => null}] : paneScan(selector);
  const never = JSON.parse(await pane.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(never.comments_incomplete, true, 'a pane that never drew is not a post without comments');
  const off = JSON.parse(await fixture().api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(off.comments_incomplete, undefined, 'a post without a comment button has comments turned off');
  const quiet = fixture();
  quiet.makeEditor(null);
  assert.equal(JSON.parse(await quiet.api.initialize('https://www.facebook.com/a/posts/1')).comments_incomplete, undefined, 'a comment box and no comments is a complete, empty list');

  // Facebook's own count, a bare number on the comment button, says when every comment is here.
  const counting = (mode, count) => {
    const f = fixture(mode), scan = f.scope.querySelectorAll;
    f.scope.querySelectorAll = selector => selector === '[data-ad-rendering-role=comment_button]' ? [{innerText: '', closest: selector => selector === '[role=button]' ? {innerText: count} : null}] : scan(selector);
    return f;
  };
  const counted2 = counting('sorted', '1');
  counted2.article('1');
  const countedDetail = JSON.parse(await counted2.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.deepEqual([countedDetail.comments.length, countedDetail.comments_incomplete], [1, undefined], 'all comments shown: complete, and the sort is left alone');
  const short = counting('sorted', '2');
  short.article('1');
  assert.equal(JSON.parse(await short.api.initialize('https://www.facebook.com/a/posts/1')).comments.length, 2, 'fewer than counted: show all comments');
  const uncounted = counting('sorted', '');
  uncounted.article('1');
  assert.equal(JSON.parse(await uncounted.api.initialize('https://www.facebook.com/a/posts/1')).comments.length, 2, 'a count that is not drawn yet proves nothing');
  const promised = counting(false, '3');
  promised.makeEditor(null);
  assert.equal(JSON.parse(await promised.api.initialize('https://www.facebook.com/a/posts/1')).comments_incomplete, true, 'counted comments that never drew are not an empty list');

  // See more is ignored until the page has woken up.
  const asleep = fixture('slow'), asleepScan = asleep.scope.querySelectorAll;
  let clicks = 0;
  const sleepy = {isConnected: true, innerText: 'See more', closest: () => ({}), getAttribute: () => null, click() { if (++clicks === 3) sleepy.innerText = 'See less'; }};
  asleep.scope.querySelectorAll = selector => selector === '[role=button],button' ? [sleepy] : asleepScan(selector);
  await asleep.api.initialize('https://www.facebook.com/a/posts/1');
  assert.equal(clicks, 3, 'See more is clicked until it opens');

  // A comment can hold a pasted link to another comment; its own timestamp link names it.
  const pasted = fixture(), quoting = pasted.article('1'), ownLinks = quoting.querySelectorAll;
  quoting.querySelectorAll = selector => selector !== 'a[href]' ? ownLinks(selector) : [
    {closest: () => quoting, innerText: 'see this', href: 'https://www.facebook.com/b/posts/9?comment_id=99'},
    {closest: () => quoting, innerText: '1h', href: 'https://www.facebook.com/a/posts/1?comment_id=1'}];
  assert.equal(JSON.parse(await pasted.api.initialize('https://www.facebook.com/a/posts/1')).comments[0].id, '1');

  let f = fixture(), parent = f.article('1');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  await assert.rejects(f.api.prepare('missing', 'hello'), /changed or disappeared/);
  f.remove(parent);
  await assert.rejects(f.api.prepare('1', 'hello'), /changed or disappeared/);

  f = fixture(); parent = f.article('1');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  parent.lines[2] = 'Edited after selection';
  await assert.rejects(f.api.prepare('1', 'hello'), /changed or disappeared/);

  f = fixture(); parent = f.article('1');
  parent.actions = [1, 2].map(() => ({closest: () => parent, getAttribute: () => 'Reply'}));
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  await assert.rejects(f.api.prepare('1', 'hello'), /unique Reply action/);

  f = fixture(); parent = f.article('1');
  f.makeEditor(null); // A top-level editor must never satisfy a reply.
  parent.actions = [{closest: () => parent, getAttribute: () => 'Reply', click() {}}];
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  await assert.rejects(f.api.prepare('1', 'hello'), /inside the selected comment thread/);

  f = fixture(); parent = f.article('1');
  const box = f.makeEditor(parent);
  parent.actions = [f.replyAction(parent, box)];
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  assert.equal(await f.api.prepare('1', 'hello'), '"hello"');
  box.innerText = 'hello';
  assert.equal(f.api.check(), true);
  box.innerText = '';
  const wrong = f.article('2'); wrong.lines[2] = 'hello';
  await assert.rejects(f.api.confirm(), /not confirmed in the selected thread/);

  await f.api.read();
  await f.api.prepare('1', 'hello'); box.innerText = 'hello'; f.api.check(); box.innerText = '';
  const right = f.article('3', parent); right.lines[2] = 'hello';
  assert.equal(JSON.parse(await f.api.confirm()).comments.find(c => c.id === '3').parent_id, '1');

  // Michal's Czech/Slovak Facebook labels the Reply button Odpovědět / Odpovedať:
  // prepare() must find it as the comment's unique Reply action (it previously
  // matched nothing and threw "no unique Reply action").
  for (const word of ['Odpovědět', 'Odpovedať', 'Yanıtla']) {
    f = fixture(); parent = f.article('1');
    const czBox = f.makeEditor(parent);
    parent.actions = [f.replyAction(parent, czBox, '', word)];
    await f.api.initialize('https://www.facebook.com/a/posts/1');
    assert.equal(await f.api.prepare('1', 'hello'), '"hello"', word);
  }

  // Live layout: reply boxes sit beside the comments, outside every article, one per open thread.
  f = fixture(); parent = f.article('1');
  const replyBox = f.replyBox('Reply as Me');
  const next = f.article('2');
  const otherBox = f.replyBox('Reply as Me');
  const main = f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  // Reply boxes left open never make the top-level comment ambiguous.
  assert.equal(await f.api.prepare(null, 'top'), '"top"');
  assert.equal(f.focused, main);
  main.innerText = 'top';
  assert.equal(f.api.check(), true);
  main.innerText = '';
  parent.actions = [f.replyAction(parent, replyBox)];
  assert.equal(await f.api.prepare('1', 'hello'), '"hello"');
  assert.equal(f.focused, replyBox);
  replyBox.innerText = 'hello';
  assert.equal(f.api.check(), true);
  replyBox.innerText = '';
  // Facebook may drop a reply's own box once it is sent.
  f.remove(replyBox);
  const sent = f.article('4', parent); sent.lines[2] = 'hello';
  assert.equal(JSON.parse(await f.api.confirm()).comments.find(c => c.id === '4').parent_id, '1');
  replyBox.isConnected = true;

  // Focus inside another thread, or on the top-level box, is refused.
  await f.api.read();
  parent.actions = [f.replyAction(parent, otherBox)];
  await assert.rejects(f.api.prepare('1', 'hello'), /inside the selected comment thread/);
  next.actions = [f.replyAction(next, main)];
  await assert.rejects(f.api.prepare('2', 'hello'), /inside the selected comment thread/);
  // A reply on the last thread still finds the box after it.
  next.actions = [f.replyAction(next, otherBox)];
  assert.equal(await f.api.prepare('2', 'hello'), '"hello"');

  // Facebook can render the one composer twice (in-flow and a sticky bar):
  // same name, neither enclosing the other. It is still one composer, and a
  // top-level comment must land (Brandon hit "No unique comment box" on this).
  f = fixture(); f.article('1');
  const dupe = f.makeEditor(null, 'Comment as Me');
  f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  assert.equal(await f.api.prepare(null, 'top'), '"top"');
  assert.equal(f.focused, dupe);
  dupe.innerText = 'top';
  assert.equal(f.api.check(), true);
  dupe.innerText = '';

  // Two differently named boxes stay ambiguous: nothing is sent.
  f = fixture(); f.article('1');
  f.makeEditor(null, 'Comment as Me');
  f.makeEditor(null, 'Write a comment');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  await assert.rejects(f.api.prepare(null, 'top'), /No unique comment box/);

  // Only a reply box showing: a top-level comment must not land in it, but the reply may.
  f = fixture(); parent = f.article('1');
  const lone = f.replyBox('Reply as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  await assert.rejects(f.api.prepare(null, 'top'), /No unique comment box/);
  parent.actions = [f.replyAction(parent, lone)];
  assert.equal(await f.api.prepare('1', 'hello'), '"hello"');

  // Replying inside an open thread: Facebook prefills the person's name, which is kept.
  f = fixture(); parent = f.article('1');
  const reply = f.article('2', parent);
  const named = f.replyBox('Reply to Comment author');
  f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  reply.actions = [f.replyAction(reply, named, 'Comment author ')];
  assert.equal(await f.api.prepare('2', 'hello'), '"hello"');
  assert.equal(f.collapsed, true);
  named.innerText = 'Comment author hello';
  assert.equal(f.api.check(), true);
  named.innerText = '';
  // A reply to a reply joins the thread's top comment and shows the name in its text.
  const threaded = f.article('5', parent); threaded.lines[2] = 'Comment author'; threaded.lines[3] = 'hello';
  assert.equal(JSON.parse(await f.api.confirm()).comments.find(c => c.id === '5').parent_id, '1');
  // A name with no space after it gets one.
  await f.api.read();
  reply.actions = [f.replyAction(reply, named, 'Comment author')];
  assert.equal(await f.api.prepare('2', 'hello'), '" hello"');
  // Anything else already in the box is a draft and is never overwritten.
  await f.api.read();
  reply.actions = [f.replyAction(reply, named, 'my unsent words')];
  await assert.rejects(f.api.prepare('2', 'hello'), /already contains a draft/);

  // Live 2026-11-19: the reply box names the commenter ("Reply as Me"), not the person
  // replied to; the prefilled name is the selected comment's author.
  f = fixture(); parent = f.article('1');
  const asMe = f.replyBox('Reply as Me');
  f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  parent.actions = [f.replyAction(parent, asMe, 'Comment author ')];
  assert.equal(await f.api.prepare('1', 'hello'), '"hello"');
  await f.api.read();
  parent.actions = [f.replyAction(parent, asMe, 'my unsent words')];
  await assert.rejects(f.api.prepare('1', 'hello'), /already contains a draft/);

  // Recorded live: Facebook draws emoji as pictures, so they are read back from the alt text.
  const block = {};
  const emojiLines = [{text: 'Comment author'}, {text: ' · '}, {text: '1h'}, {text: 'Nice work ', block}, {alt: '\u{1F44D}', block}, {text: ' thanks', block}, {text: 'Like'}, {text: 'Reply'}];
  f = fixture(); parent = f.article('1');
  const emojiBox = f.replyBox('Reply as Me');
  f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  parent.actions = [f.replyAction(parent, emojiBox)];
  await f.api.prepare('1', 'Nice work \u{1F44D} thanks');
  const emojiReply = f.article('6', parent); emojiReply.lines = emojiLines;
  assert.equal(JSON.parse(await f.api.confirm()).comments.find(c => c.id === '6').text, 'Nice work \u{1F44D} thanks');
  // Only an emoji: the comment still has text.
  const onlyEmoji = f.article('7'); onlyEmoji.lines = [{text: 'Comment author'}, {text: '1h'}, {alt: '\u{1F44D}', block}, {text: 'Like'}];
  // A picture that is not an emoji stays out.
  const pictured = f.article('8'); pictured.lines = [{text: 'Comment author'}, {text: '1h'}, {text: 'Look', block}, {alt: 'May be an image of a dog', block}];
  // Facebook's hidden full-date tooltip stays out of the text.
  const tr = f.article('11');
  tr.lines = ['Author', '1h', {text: 'Yanıtla', block}, {text: 'Yanıtla', button: true}];
  const dated = f.article('10'); dated.lines = [{text: 'Comment author'}, {text: 'Thursday, November 12, 2026 at 3:48 PM', hidden: true}, {text: '1h'}, {text: 'Body', block}];
  const read = JSON.parse(await f.api.read()).comments;
  assert.equal(read.find(c => c.id === '11').text, 'Yanıtla');
  assert.equal(read.find(c => c.id === '10').text, 'Body');
  assert.equal(read.find(c => c.id === '10').time, '1h');
  assert.equal(read.find(c => c.id === '7').text, '\u{1F44D}');
  assert.equal(read.find(c => c.id === '8').text, 'Look');

  // Facebook can reshape what was typed; punctuation and emoji are not compared.
  f = fixture(); parent = f.article('1');
  const shaped = f.replyBox('Reply as Me');
  f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  parent.actions = [f.replyAction(parent, shaped)];
  await f.api.prepare('1', 'hi :) see https://example.com/a');
  const converted = f.article('9', parent); converted.lines = [{text: 'Comment author'}, {text: '1h'}, {text: 'hi ', block}, {alt: '\u{1F642}', block}, {text: ' see example.com/a', block}];
  assert.equal(JSON.parse(await f.api.confirm()).comments.find(c => c.id === '9').parent_id, '1');
  // A long comment is cut off behind See more; its start is enough.
  await f.api.read();
  const long = 'a long reply '.repeat(20);
  await f.api.prepare('1', long);
  const cut = f.article('10', parent); cut.lines[2] = 'a long reply a long reply a long reply a long reply… See more';
  assert.ok(JSON.parse(await f.api.confirm()).comments.find(c => c.id === '10'));
  // Different words are still not this comment.
  await f.api.read();
  await f.api.prepare('1', 'hello');
  const other = f.article('11', parent); other.lines[2] = 'somebody else';
  await assert.rejects(f.api.confirm(), /not confirmed in the selected thread/);

  // Recorded live: while "Posting..." the permalink holds a temporary client id, not yet accepted.
  f = fixture();
  f.makeEditor(null, 'Comment as Me');
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  await f.api.prepare(null, 'hello');
  const posting = f.article('client:483'); posting.lines = ['Comment author', 'hello', 'Posting...'];
  await assert.rejects(f.api.confirm(), /not confirmed in the selected thread/);

  // Two open boxes can share one name; only the focused one is filled.
  f = fixture(); parent = f.article('1');
  const twin = f.replyBox('Reply to Comment author');
  const mine = f.replyBox('Reply to Comment author');
  f.makeEditor(null, 'Comment as Me');
  f.snapshot([twin, mine]);
  await f.api.initialize('https://www.facebook.com/a/posts/1');
  parent.actions = [f.replyAction(parent, mine)];
  assert.equal(await f.api.prepare('1', 'hello'), '"hello"');
  assert.equal(f.focused, mine);
  // French words from docs/fr-labels.md.
  assert.equal(W.reelReaction('J’aime, 28 réactions', null), 'none');
  assert.equal(W.reelReaction('J’aime, 28 réactions', 'true'), 'like');
  assert.equal(W.reelReaction('Retirer J’adore, 29 réactions', null), 'love');
  assert.equal(W.reelReaction('J’adore, 29 réactions', null), 'love');
  assert.equal(W.reelReaction('Like', null), 'none');
  assert.equal(W.reelReaction('Remove Haha', null), 'haha');
  assert.equal(W.reelReaction('Réagir', null), null);
  assert.equal(W.reelReaction('Commenter, 2 commentaires', null), null);
  // A comment's Like button, read live 2026-11-15 and from Facebook's CometUFIReactionLink.
  for (const text of ['Like', 'Remove Like', 'Remove Love', 'Нравится', 'Удалить реакцию "Нравится"', 'Удалить реакцию "Ух ты!"', 'Retirer J’adore']) assert.ok(W.commentLike.test(text), text);
  for (const text of ['React', 'Отреагировать', 'Change Love reaction', 'Hide or report this']) assert.ok(!W.commentLike.test(text), text);
  assert.ok(W.commentUnliked.test('Нравится') && !W.commentUnliked.test('Remove Like'));
  for (const text of ['Ответить', 'Отредактировано']) assert.ok(W.commentAction.test(text), text);
  for (const text of ['8 ч.', '1 мин.', '3 дн.', 'Только что']) assert.ok(W.time.test(text), text);
  for (const text of ['Посмотреть 2 ответа', 'Посмотреть 1 ответ', 'Посмотреть все ответы']) assert.ok(W.viewReplies.test(text), text);
  assert.ok(W.reply.test('Ответить') && W.replyStart.test('Ответить') && !W.replyStart.test('Ответитьx'));
  for (const text of ['Commenter', 'Commenter, 2 commentaires', 'Commenter, 1,9 K commentaires', 'Comment, 1.2K comments']) assert.ok(W.comment.test(text), text);
  for (const text of ['Partager la publication de X', 'Partager, 4 partages', "Share X's post, 18 shares"]) assert.ok(W.share.test(text), text);
  for (const text of ['1,9 K', '40,1 K', '4 890', '4\u202f890', 'Compte vérifié', 'Vous suivez JECK', 'Suivre', '·']) assert.ok(W.captionNoise.test(text), text);
  for (const text of ['il y a 10 heures', '8 h', '1 j', '1 sem.', '2 ans', 'À l’instant', 'Hier à 14:05']) assert.ok(W.time.test(text), text);
  for (const text of ['J’aime', "J'aime", 'Répondre', 'Modifié', 'Voir la traduction']) assert.ok(W.commentAction.test(text), text);
  assert.ok(W.nextReel.test('Carte suivante'));
  // Estonian and Russian Facebook, as read live.
  for (const text of ['Kommenteeri', 'Kommenteeri, 10 kommentaari', 'Комментировать, 10 комментария']) assert.ok(W.comment.test(text), text);
  for (const text of ['Jaga kasutaja The Verge postitust', 'Jaga, 2 jagamist', 'Поделиться, 2 репоста']) assert.ok(W.share.test(text), text);
  assert.ok(!W.share.test('Jagatud sihtrühmaga Avalik'));
  for (const text of ['Share now', 'Поделиться']) assert.ok(W.shareNow.test(text), text);
  for (const text of ['Поделиться в группе', 'Jaga, 2 jagamist']) assert.ok(!W.shareNow.test(text), text);
  assert.equal(('Muuda privaatsust. Jagamine: Sinu sõbrad.'.match(W.sharingWith) || [])[1], 'Sinu sõbrad');
  assert.equal(('Изменить конфиденциальность. Аудитория: Ваши друзья.'.match(W.sharingWith) || [])[1], 'Ваши друзья');
  for (const text of ['Muuda privaatsust. Jagamine: Sinu sõbrad.', 'Изменить конфиденциальность. Аудитория: Ваши друзья.']) assert.ok(W.editPrivacy.test(text), text);
  for (const text of ['Sule', 'Закрыть']) assert.ok(W.close.test(text), text);
  for (const text of ['Loobu', 'Сбросить']) assert.ok(W.discardDraft.test(text), text);
  for (const text of ['Reaktsioonid', 'Реакции']) assert.ok(W.reactionsDialog.test(text), text);
  for (const text of ['Järgmine kaart', 'Следующая карточка']) assert.ok(W.nextReel.test(text), text);
  assert.ok(W.reply.test('Vasta') && W.replyStart.test('Vasta') && !W.replyStart.test('Vastamata'));
  for (const text of ['Meeldib', 'Vasta', 'Muudetud', 'Kuva tõlge', 'Kuva algses keeles (vene keel)', 'Показать оригинал (Украинский)']) assert.ok(W.commentAction.test(text), text);
  for (const text of ['Kuva tõlge', 'Показать перевод']) assert.ok(W.seeTranslation.test(text), text);
  for (const text of ['Kuva algses keeles (vene keel)', 'Показать оригинал (Украинский)']) assert.ok(W.hideTranslation.test(text), text);
  for (const text of ['Kuva 1 vastus', 'Kuva 3 vastust', 'Kuva veel vastuseid', 'Kuva veel 1 vastus', 'Kuva eelmised vastused', 'Показать 1 ответ', 'Показать ещё 1 ответ', 'Смотреть скрытые ответы', 'Посмотреть ответы']) assert.ok(W.viewReplies.test(text), text);
  assert.ok(W.viewMoreComments.test('Смотреть скрытые комментарии'));
  for (const text of ['Kuva kommentaarid ja reaktsioonid', 'Скрыть комментарии и реакции']) assert.ok(!W.viewMoreComments.test(text), text);
  for (const text of ['Самые актуальные', 'Kõige asjakohasemad']) assert.ok(W.commentSort.test(text), text);
  for (const text of ['Äsja', '5 t', '2 p', '3 näd', '8 a tagasi', '8 г.']) assert.ok(W.time.test(text), text);
  for (const text of ['Kuva rohkem', 'Показать больше']) assert.ok(W.seeMore.test(text), text);
  assert.ok(W.seeMore.test('En voir plus'));
  // "See more" in a language labels.js does not know: the button after text cut with "…".
  assert.ok(W.cutShort({parentElement: {innerText: 'Я проверил информацию… Ещё'}}, 'Ещё'));
  assert.ok(!W.cutShort({parentElement: {innerText: 'Done. Ещё'}}, 'Ещё'));
  {
    // One line split over inline spans (a translated phrase, a mention) reads as one line;
    // a new block or a <br> starts the next. Emoji pictures stay with their words.
    const el = (display, parent = null) => ({display, parentElement: parent, closest: () => null});
    const scope = el('block'), p1 = el('block', scope), span = el('inline', p1), p2 = el('block', scope);
    const nodes = [{nodeValue: 'dates (with', parentElement: p1}, {nodeValue: 'out the wat', parentElement: span}, {nodeValue: 'erfall):', parentElement: p1},
      {nodeType: 1, tagName: 'IMG', alt: '😀', ...el('inline', p1)}, {nodeType: 1, tagName: 'BR'}, {nodeValue: 'next line', parentElement: p1}, {nodeValue: 'Second', parentElement: p2}];
    const context = {document: {createTreeWalker: () => ({nextNode: () => nodes.shift() || null})}, NodeFilter: {SHOW_TEXT: 4, SHOW_ELEMENT: 1}, getComputedStyle: e => ({display: e.display}), window: {}};
    vm.runInNewContext(fs.readFileSync(__dirname + '/labels.js', 'utf8'), context);
    assert.deepEqual([...context.window.__blindfbLabels.textLines(scope, () => true)], ['dates (without the waterfall):😀', 'next line', 'Second']);
  }
  assert.ok(W.manyReels.test('JECK a publié 3 nouveaux reels.'));
  assert.equal(('Partagé avec : Public'.match(W.sharingWith) || [])[1], 'Public');
  // Issue #22: replies hidden behind "View replies" load automatically on read.
  const collapsed = fixture('replies');
  collapsed.article('1');
  const collapsedDetail = JSON.parse(await collapsed.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(collapsedDetail.comments.length, 2);
  assert.equal(collapsedDetail.comments.find(c => c.id === '2').parent_id, '1');
  assert.equal(collapsedDetail.comments.find(c => c.id === '2').text, 'A hidden reply');
  for (const text of ['View replies', 'View 1 reply', 'View 12 replies', 'View more replies', 'Afficher les réponses', 'Voir 2 réponses']) assert.ok(W.viewReplies.test(text), text);
  for (const text of ['Hide replies', 'View comment', 'See more']) assert.ok(!W.viewReplies.test(text), text);
  // Issue #30: Michal's Czech/Slovak Facebook never matched viewReplies, so replies
  // stayed hidden for him even after issue #22. Every count declension must match,
  // and the Hide forms must not (they would collapse replies again).
  for (const text of ['Zobrazit odpovědi', 'Zobrazit 1 odpověď', 'Zobrazit 3 odpovědi', 'Zobrazit 12 odpovědí', 'Zobrazit další odpovědi', 'Zobrazit více odpovědí', 'Zobrazit předchozí odpovědi', 'Zobraziť odpovede', 'Zobraziť 1 odpoveď', 'Zobraziť 4 odpovede', 'Zobraziť 12 odpovedí', 'Zobraziť ďalšie odpovede', 'Zobraziť viac odpovedí', 'Zobraziť predchádzajúce odpovede']) assert.ok(W.viewReplies.test(text), text);
  for (const text of ['Skrýt odpovědi', 'Skryť odpovede', 'Zobrazit komentáře', 'Odpovědět', 'Odpovedať']) assert.ok(!W.viewReplies.test(text), text);
  // Those two words are the Reply action itself: the reply patterns must match
  // them exactly, and must not match the reply-count nouns.
  for (const text of ['Odpovědět', 'Odpovedať', 'Yanıtla']) assert.ok(W.reply.test(text), text);
  for (const text of ['Zobrazit odpovědi', 'Odpovědi', 'Odpovedať sa']) assert.ok(!W.reply.test(text), text);
  for (const text of ['View more comments', 'View previous comments', 'View 10 comments', 'View 5 more comments', 'Voir plus de commentaires', 'Afficher plus de commentaires', 'Xem thêm bình luận', 'Zobrazit další komentáře', 'Zobrazit 7 komentářů', 'Zobrazit 1 komentář', 'Zobraziť ďalšie komentáre', 'Zobraziť 7 komentárov']) assert.ok(W.viewMoreComments.test(text), text);
  for (const text of ['Hide comments', 'Most relevant', 'Newest comments', 'View replies', 'Zobrazit odpovědi']) assert.ok(!W.viewMoreComments.test(text), text);
  // Issue #30: later top-level comments load on read too, in Michal's language.
  const more = fixture('more');
  more.article('1');
  const moreDetail = JSON.parse(await more.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(moreDetail.comments.length, 2);
  assert.equal(moreDetail.comments.find(c => c.id === '2').text, 'A later comment');
  assert.equal(moreDetail.comments.find(c => c.id === '2').parent_id, null);
  // Issue #39: 11 of 94 comments shown. The dialog pane loads on scroll and
  // offers no button, so a button-only loader stopped at the first batch and
  // called it complete. Scrolling must load the rest, with no incomplete flag.
  const photos = fixture('post-photo');
  const shortPost = fixture('card');
  assert.equal(JSON.parse(await shortPost.api.readLinks()).preview, undefined);
  const [body] = shortPost.scope.querySelectorAll(messageSelector);
  body.text = 'Başlık\n  ' + '🌿'.repeat(300);
  const expanded = JSON.parse(await shortPost.api.readLinks(true)).preview;
  assert.equal(expanded, 'Başlık ' + '🌿'.repeat(244));
  body.closest = () => true;
  assert.equal(JSON.parse(await shortPost.api.readLinks(true)).preview, undefined);
  assert.equal(JSON.parse(await fixture('shared').api.readLinks(true)).preview, undefined);
  const preview = JSON.parse(await fixture('card').api.readLinks());
  assert.deepEqual(preview.links, [{
    label: 'LOFT – Free Vintage Reverb Plugin', url: 'https://13x.audio/products/loft'
  }]);
  const sharedReel = fixture('post-photo');
  const reelQuery = sharedReel.scope.querySelectorAll;
  const reelLink = {
    href: 'https://www.facebook.com/reel/456/?fbclid=tracking',
    innerText: 'Watch the reel', getAttribute: () => '', closest: () => null,
  };
  sharedReel.scope.querySelectorAll = selector => selector === 'a[href]' ? [reelLink] : reelQuery(selector);
  assert.deepEqual(JSON.parse(await sharedReel.api.readLinks()).links, [{
    label: 'Watch the reel', url: 'https://www.facebook.com/reel/456/'
  }]);
  const photoDetail = JSON.parse(await photos.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.deepEqual(photoDetail.links, [{label: 'A mountain', url: 'https://www.facebook.com/photo/?fbid=123'}]);
  const sharedPhoto = fixture('post-photo');
  const originalQuery = sharedPhoto.scope.querySelectorAll;
  const header = {lines: ['Original author', 's', 'S', 'r'], closest: () => null,
    querySelector: selector => selector.includes('profile_name') ? {} : null};
  const hiddenTitle = {visible: false, lines: ['Hidden title'], parentElement: header, closest: () => null};
  sharedPhoto.scope.querySelectorAll = selector => selector === '[data-ad-rendering-role=title]' ? [hiddenTitle] :
    selector === '[data-ad-rendering-role=story_message]' ? [] : originalQuery(selector);
  const sharedPhotoDetail = JSON.parse(await sharedPhoto.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(sharedPhotoDetail.text, '', 'an unrelated hidden title must not pull header fragments into the caption');
  assert.deepEqual(sharedPhotoDetail.links, photoDetail.links);
  const paged = fixture('more');
  paged.article('1');
  const firstBatch = JSON.parse(await paged.api.initialize('https://www.facebook.com/a/posts/1', 1));
  assert.deepEqual(firstBatch.comments.map(c => c.id), ['1']);
  assert.equal(firstBatch.comments_incomplete, true);
  const nextBatch = JSON.parse(await paged.api.loadMore());
  assert.deepEqual(nextBatch.comments.map(c => c.id), ['1', '2']);
  assert.equal(nextBatch.comments_incomplete, undefined);
  const scrolled = fixture('scroll');
  scrolled.article('1');
  const scrolledDetail = JSON.parse(await scrolled.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(scrolledDetail.comments.length, 4);
  assert.equal(scrolledDetail.comments_incomplete, true, 'first open defers the full scroll check');
  const scrolledComplete = JSON.parse(await scrolled.api.loadMore());
  assert.equal(scrolledComplete.comments.length, 4);
  assert.equal(scrolledComplete.comments_incomplete, undefined);
  // Michal: a post counting 18 comments listed only 12. Facebook's default
  // "Most relevant" sort hides the rest and leaves no load-more button, so
  // read() switches to "All comments" when the sort control is unambiguous.
  const sorted = fixture('sorted');
  sorted.article('1');
  const sortedDetail = JSON.parse(await sorted.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(sortedDetail.comments.length, 2);
  assert.equal(sortedDetail.comments.find(c => c.id === '2').text, 'A filtered comment');
  // Live 2026-12-30: the new sort empties the list, then refills it about 5 s later.
  const refilled = fixture('sorted'), refillWait = refilled.F.waitFor;
  const listed = [refilled.article('1')];
  let emptied = false;
  refilled.F.waitFor = async (predicate, timeout) => {
    const all = refilled.scope.querySelectorAll(ARTICLE);
    if (all.length > listed.length && !emptied) { emptied = true; all.forEach(element => { element.visible = false; }); }
    if (emptied && timeout >= 10000) all.forEach(element => { element.visible = true; });
    return refillWait(predicate, timeout);
  };
  assert.equal(JSON.parse(await refilled.api.initialize('https://www.facebook.com/a/posts/1')).comments.length, 2, 'the re-sorted list must be back before it is read');
  for (const mounted of [false, true]) {
    const delayedSort = fixture('sorted');
    delayedSort.article('1');
    const scanSort = delayedSort.scope.querySelectorAll;
    let scans = 0, ready = false, option;
    delayedSort.scope.querySelectorAll = selector => {
      const elements = scanSort(selector);
      if (selector !== '[role=menuitem],[role=option],[role=button],button') return elements;
      scans++;
      if (!mounted && !ready) return [];
      option = elements[0];
      option.visible = ready;
      return elements;
    };
    delayedSort.F.waitFor = async find => {
      const result = find();
      if (result || ready) return result;
      for (let poll = 0; poll < 4; poll++) assert.equal(find(), null);
      ready = true;
      if (mounted) option.visible = true;
      else delayedSort.mutate();
      return find();
    };
    const delayedDetail = JSON.parse(await delayedSort.api.initialize('https://www.facebook.com/a/posts/1'));
    assert.equal(delayedDetail.comments.length, 2, 'an available sort option is found on the next poll');
    assert.equal(scans, mounted ? 1 : 2, 'unchanged markup is scanned once until the sort menu changes');
  }
  for (const text of ['Most relevant', 'Most relevant comments', 'Nejrelevantnější', 'Najrelevantnejšie']) assert.ok(W.commentSort.test(text), text);
  for (const text of ['All comments', 'Všechny komentáře', 'Všetky komentáre']) assert.ok(W.allComments.test(text), text);
  for (const text of ['Most relevant', 'Newest comments', 'All comments are here']) assert.ok(!W.allComments.test(text), text);
  // A load-more button that loads nothing must be reported, never a silently
  // shortened comment list, and must not make the post unreadable.
  const stuck = fixture('stuck');
  stuck.article('1');
  const stuckDetail = JSON.parse(await stuck.api.initialize('https://www.facebook.com/a/posts/1'));
  assert.equal(stuckDetail.comments_incomplete, true);
  assert.equal(stuckDetail.comments.length, 1, 'what did load is still shown');
  assert.equal(stuckDetail.text, 'Entire post text');
  assert.ok(stuck.timeSpentWaiting <= 2_000, 'first open bounds comment waits');
  const beforeMore = stuck.timeSpentWaiting;
  await stuck.api.loadMore();
  assert.equal(stuck.timeSpentWaiting - beforeMore, 5_000, 'explicit load retains its full wait');
  assert.equal(sortedDetail.comments_incomplete, undefined, 'a complete thread carries no flag');
  console.log('French Facebook fixtures passed: reel and video comments, reactions, counts, times, badges.');
  console.log('Reader safety fixtures passed: missing, stale, changed, ambiguous, no root fallback, exact-thread confirmation, reply boxes beside comments, prefilled names.');
})().catch(error => { console.error(error); process.exitCode = 1; });
