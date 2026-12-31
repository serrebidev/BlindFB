(() => {
  const F = window.__fb;
  const ARTICLE = '[role=article][aria-label]';
  const EDITOR = '[role=textbox][contenteditable=true],textarea';
  const own = (element, article) => element.closest(ARTICLE) === article;
  const label = element => F.clean(element.getAttribute('aria-label') || element.getAttribute('placeholder') || '');
  const rawContents = element => element.value === undefined ? element.innerText || '' : element.value;
  const contents = element => F.clean(rawContents(element));
  // Facebook can scramble a post's timestamp into one-letter spans: the shown letters sit in
  // flow (position: relative), the decoys are absolutely placed. Read the shown ones left to right.
  const scrambled = element => {
    const chars = [];
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    for (let node; (node = walker.nextNode());) {
      if (getComputedStyle(node.parentElement).position !== 'relative') continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const box = range.getBoundingClientRect();
      if (box.width > 0) chars.push({text: node.data, left: box.left});
    }
    return F.clean(chars.sort((a, b) => a.left - b.left).map(char => char.text).join(''));
  };
  // Facebook's words per language: labels.js, injected before this script.
  const W = window.__blindfbLabels;
  const action = W.commentAction;
  // The backend's times, plus the languages only labels.js knows (Russian "8 ч.").
  const pageLanguage = document.documentElement?.lang || '';
  const time = {test: text => (/^tr(?:[-_]|$)/i.test(pageLanguage) && /^\d+\s*(?:sn|dk|sa|g|hf|ay|yıl)$/u.test(text)) || !!(F.TIME && F.TIME.test(text)) || W.time.test(text)};
  let commentLimit = Infinity;
  let root, address, target, serial = 0, records = new Map(), pending;
  // A reel has no post dialog: its card holds the caption and actions, a side panel the comments.
  // Opening its comments hides the card's author and caption, so they are read before that.
  let card = null, reel = null, story = false;
  const identities = new WeakMap();
  const commentIdentities = window.__blindfbIdentities.create({current, editorFor, target: () => target, read});

  function ownReaction(scope, isReel = false) {
    const buttons = isReel
      ? [...scope.querySelectorAll('[role=button][aria-label]')].filter(b => F.visible(b) && !b.closest(ARTICLE) && W.reelReaction(label(b), b.getAttribute('aria-pressed')) !== null)
      : [...scope.querySelectorAll('[data-ad-rendering-role=like_button]')].filter(b => F.visible(b) && !b.closest(ARTICLE)).map(b => b.closest('[role=button]') || b);
    const button = buttons.length === 1 ? buttons[0] : null;
    const pressed = button?.getAttribute('aria-pressed');
    return {reaction_label: button ? label(button) : '', reaction_pressed: pressed === 'true' ? true : pressed === 'false' ? false : null};
  }

  function current() {
    if (!root || !root.isConnected || location.href !== address || (card && !card.isConnected)) throw Error('Post changed or reader expired. Refresh or reopen the post.');
    return root;
  }

  // Facebook's "See more", by its words or, in other languages, by the "…" it follows.
  const seeMore = element => { const text = F.clean(element.innerText || '') || label(element); return W.seeMore.test(text) || W.cutShort(element, text); };
  const buttonLabeled = (scope, pattern) => [...scope.querySelectorAll('[role=button][aria-label]')].filter(element => F.visible(element) && pattern.test(label(element)));

  // A reel's Comment button by its words or, in languages labels.js does not know, by what it
  // does: the one action that expands a panel in place (More options expands a popup menu).
  const reelComment = scope => {
    const named = buttonLabeled(scope, W.comment);
    return named.length ? named : [...scope.querySelectorAll('[role=button][aria-label]')].filter(element => F.visible(element) && element.getAttribute('aria-expanded') !== null && element.getAttribute('aria-haspopup') === null);
  };

  // The reel playing at the top of the viewer, as the card that owns its Comment button.
  function reelCard() {
    const video = [...document.querySelectorAll('video')].find(element => {
      const rect = element.getBoundingClientRect();
      return rect.height > 0 && rect.top >= -10 && rect.top < innerHeight / 2;
    });
    let element = video;
    while (element && !reelComment(element).length) element = element.parentElement;
    // Until it shows its author the card is still loading, or is the next reel's.
    return element && [...element.querySelectorAll('a[href]')].some(a => F.clean(a.innerText || '')) ? element : null;
  }

  // A video page on another site (a YouTube clip shared into a post, say) has no Facebook
  // video behind it; the player fetches the page itself. Same sites the player accepts.
  const EXTERNAL_HOSTS = ['youtube.com', 'youtu.be', 'vimeo.com', 'dailymotion.com', 'twitch.tv', 'tiktok.com', 'streamable.com', 'rumble.com'];
  const externalVideo = url => {
    if (url.protocol !== 'https:' || url.username || url.password) return false;
    const host = url.hostname.toLowerCase().replace(/\.$/, '');
    return EXTERNAL_HOSTS.some(domain => host === domain || host.endsWith('.' + domain));
  };
  // Where the post's media lives: a video link inside it, else the post itself when it plays one.
  function videoTarget(scope) {
    if (card) return target;
    const link = [...scope.querySelectorAll('a[href]')].filter(a => !a.closest(ARTICLE)).map(a => a.href).find(href => /facebook\.com\/(?:[^/?#]+\/videos\/|videos\/|reel\/|watch\/?\?v=)/.test(href));
    if (link) return F.canon(link) ? 'https://www.facebook.com' + F.canon(link) : link;
    const video = [...scope.querySelectorAll('video')].find(element => !element.closest(ARTICLE) && F.visible(element));
    if (video) {
      // A group permalink can resolve to a different clip. Use the ID of the rendered player.
      let id;
      window.__blindfbIdentities.eachFiber(fiber => {
        if (fiber.stateNode !== video) return;
        for (let parent = fiber.return; parent; parent = parent.return) {
          const candidate = parent.memoizedProps?.coreVideoPlayerMetaData?.videoFBID;
          if (typeof candidate === 'string' && /^\d+$/.test(candidate)) {
            id = candidate;
            break;
          }
        }
      });
      return id ? 'https://www.facebook.com/watch/?v=' + id : target;
    }
    // A link-preview card or an embedded player, unwrapped like any other link.
    for (const a of scope.querySelectorAll('a[href]')) {
      if (a.closest(ARTICLE)) continue;
      let url;
      try { url = new URL(a.href, location.href); } catch { continue; }
      if (/^l\.facebook\.com$/.test(url.hostname) && url.searchParams.get('u')) {
        try { url = new URL(url.searchParams.get('u')); } catch { continue; }
      }
      if (externalVideo(url)) return url.href;
    }
    for (const frame of scope.querySelectorAll('iframe[src]')) {
      let url;
      try { url = new URL(frame.src || frame.getAttribute('src'), location.href); } catch { continue; }
      if (externalVideo(url)) return url.href;
    }
    return null;
  }

  // Facebook leaves some links as a bare "?__cft__…" until they are focused: a link-preview
  // card then points at its site (https://13x.audio/…), not at the post itself.
  async function reveal(scope) {
    for (const a of scope.querySelectorAll('a[href]')) {
      if (a.closest(ARTICLE) || !F.visible(a) || !/^\?/.test(a.getAttribute('href') || '')) continue;
      a.focus({preventScroll: true});
      await F.waitFor(() => !/^\?/.test(a.getAttribute('href') || ''), 400, 30);
      a.blur();
    }
  }

  // Links a reader would follow: anything in the message, and pages outside Facebook.
  function links(scope, message) {
    const found = new Map();
    for (const a of scope.querySelectorAll('a[href]')) {
      if (a.closest(ARTICLE)) continue;
      let url;
      try { url = new URL(a.href, location.href); } catch { continue; }
      if (/^l\.facebook\.com$/.test(url.hostname) && url.searchParams.get('u')) {
        try { url = new URL(url.searchParams.get('u')); } catch { continue; }
      }
      if (!/^https?:$/.test(url.protocol)) continue;
      const external = !/(^|\.)facebook\.com$/.test(url.hostname);
      // Facebook's hashtag pages are UI; another site's /hashtag/ page is a real link.
      if (!external && /\/hashtag\//.test(url.pathname)) continue;
      const inMessage = (Array.isArray(message) ? message : [message]).some(element => element && element.contains(a));
      for (const key of [...url.searchParams.keys()]) if (/^(__cft__|__tn__|fbclid)/.test(key)) url.searchParams.delete(key);
      const image = F.visible(a) && !external && /^\/photo(\.php)?\/?$/.test(url.pathname) && url.searchParams.get('fbid');
      const nativeVideo = F.visible(a) && !external && (/^\/(?:reel|(?:[^/]+\/)?videos)\/\d+\/?$/.test(url.pathname)
        || (/^\/watch\/?$/.test(url.pathname) && /^\d+$/.test(url.searchParams.get('v') || '')));
      if (!external && !inMessage && !image && !nativeVideo) continue;
      const text = F.clean(a.innerText || '') || label(a) || (image ? a.querySelector('img')?.alt || 'Photo' : url.hostname);
      if (!found.has(url.href)) found.set(url.href, {label: text, url: url.href});
    }
    return [...found.values()];
  }

  // The browsable links inside one comment: the post-wide links() skips
  // article internals, so comments collect their own — real targets behind
  // the redirect wrapper, minus the author link, comment permalinks,
  // hashtags and anchors whose target is not revealed yet.
  function commentLinks(article) {
    const found = new Map();
    for (const a of article.querySelectorAll('a[href]')) {
      if (!own(a, article)) continue;
      const raw = (typeof a.getAttribute === 'function' ? a.getAttribute('href') : a.href) || '';
      if (!raw || raw.startsWith('?') || raw.startsWith('#')) continue;
      let url;
      try { url = new URL(a.href, location.href); } catch { continue; }
      if (url.hostname === 'l.facebook.com' && url.searchParams.get('u')) {
        try { url = new URL(url.searchParams.get('u')); } catch { continue; }
      }
      if (!/^https?:$/.test(url.protocol)) continue;
      // Facebook's own UI links only: an external page may use the same words.
      const facebook = /(^|\.)facebook\.com$/.test(url.hostname);
      if (facebook && (/\/hashtag\//.test(url.pathname) || url.searchParams.has('comment_id') || url.searchParams.has('reply_comment_id'))) continue;
      if (/(^|\.)facebook\.com$/.test(url.hostname) && F.profilePath && F.profilePath(url.href)) continue;
      for (const key of [...url.searchParams.keys()]) if (/^(__cft__|__tn__|fbclid)/.test(key)) url.searchParams.delete(key);
      const text = F.clean(a.innerText || '') || url.hostname;
      if (!found.has(url.href)) found.set(url.href, {label: text, url: url.href});
      if (found.size >= 10) break;
    }
    return [...found.values()];
  }

  // A shared post's original author heads an unmarked linked heading between the sharer and the reactions.
  function sharedAuthors(scope) {
    const profile = scope.querySelector('[data-ad-rendering-role=profile_name]');
    const like = scope.querySelector('[data-ad-rendering-role=like_button]');
    return profile ? [...scope.querySelectorAll('h2,h3,h4,h5,h6')].filter(h => h.querySelector('a[href]') && F.visible(h) && !h.closest(ARTICLE + ',[data-ad-rendering-role=profile_name],[data-ad-rendering-role=story_message],[data-ad-rendering-role=title],[data-ad-rendering-role=description]') && !h.querySelector('[data-ad-rendering-role=profile_name]') && profile.compareDocumentPosition(h) & Node.DOCUMENT_POSITION_FOLLOWING && (!like || h.compareDocumentPosition(like) & Node.DOCUMENT_POSITION_FOLLOWING)) : [];
  }

  async function sharedLinks(scope, share) {
    const found = new Map(), headers = [];
    const currentPath = F.canon(target);
    // Its header, like the sharer's, holds the original's profile and post links.
    for (const profile of [...scope.querySelectorAll('[data-ad-rendering-role=profile_name]'), ...sharedAuthors(scope)]) {
      if (!F.visible(profile) || profile.closest(ARTICLE)) continue;
      const name = F.clean((F.profileName && F.profileName(profile)) || profile.innerText || '').replace(/\s+/g, ' ');
      const header = profile.parentElement?.parentElement?.parentElement;
      if (!name || !header) continue;
      const info = {name, element: profile, people: new Set(), posts: new Set()};
      headers.push(info);
      for (const a of header.querySelectorAll('a[href]')) {
        if (!F.visible(a) || a.closest(ARTICLE)) continue;
        // Facebook reveals the original post's timestamp URL only after focus.
        if (/^\?/.test(a.getAttribute('href') || '')) {
          a.focus({preventScroll: true});
          await F.waitFor(() => !/^\?/.test(a.getAttribute('href') || ''), 400, 30);
          a.blur();
        }
        let url;
        try { url = new URL(a.href, location.href); } catch { continue; }
        if (!/^https?:$/.test(url.protocol) || !/^(www\.|m\.|web\.)?facebook\.com$/.test(url.hostname) || url.searchParams.has('comment_id') || url.searchParams.has('reply_comment_id')) continue;
        // The name links to its profile (a group's link is no profile); the app opens it itself.
        const profile = F.profilePath && F.profilePath(url.href);
        if (profile) {
          info.people.add(profile);
          const address = 'https://www.facebook.com' + profile;
          if (!found.has(address)) found.set(address, {label: F.clean(a.innerText || '').replace(/\s+/g, ' ') || name, url: address, profile});
          continue;
        }
        const path = F.canon(url.href);
        const photo = /^\/photo(?:\.php)?\/?\?/.test(path) && /[?&]fbid=/.test(path);
        if (photo && a.querySelector?.('img')) continue; // avatar
        if (!photo && !/(?:\/posts\/|\/permalink\/|^\/(?:permalink|story)\.php\?|\/reel\/|\/videos\/|^\/watch\/?\?v=)/.test(path)) continue;
        info.posts.add(path);
        if (path === currentPath) continue;
        const address = 'https://www.facebook.com' + path;
        if (!found.has(address)) found.set(address, {label: name, url: address});
      }
    }
    // A second name alone may be a group, a tag or a coauthor. Require
    // two independent headers, each with its own post permalink.
    if (headers.length === 2) {
      const [outer, source] = headers;
      const [path] = source.posts;
      const [owner] = source.people;
      const [poster] = outer.people;
      const ownerPath = path?.match(/^\/([^/]+)\/(?:posts|videos)\//)?.[1];
      const sameId = (p, q) => p.match(/\/posts\/([^/?]+)/)?.[1] &&
        p.match(/\/posts\/([^/?]+)/)[1] === q.match(/\/posts\/([^/?]+)/)?.[1];
      if (outer.posts.size === 1 && outer.posts.has(currentPath) && source.posts.size === 1 &&
          path !== currentPath && !sameId(path, currentPath) && !/^\/groups\//.test(path) &&
          outer.people.size === 1 && source.people.size === 1 &&
          (!ownerPath || '/' + ownerPath === owner) &&
          !outer.element.contains?.(source.element) && !source.element.contains?.(outer.element)) {
        const kind = /^\/reel\//.test(path) ? 'reel' : /^\/photo/.test(path) ? 'photo' :
          /\/videos\/|^\/watch/.test(path) ? 'video' : 'post';
        Object.assign(share, {sharer: outer.name, source: source.name, same: poster === owner, kind});
        found.get('https://www.facebook.com' + path).originalAuthor = source.name;
        return {links: [...found.values()], source: source.element};
      }
    }
    return {links: [...found.values()]};
  }

  // The card under a post's photos: a sale's price, place and title, or a shared link's
  // site, title and summary. Facebook can mark only a hidden copy of the card (a sale's);
  // the shown copy, unmarked, is its sibling: the card is the title's nearest ancestor
  // with text on screen.
  function attachments(scope, messages) {
    const shown = element => !element.closest('script,style,button,[role=button],[aria-hidden=true]') && F.visible(element);
    // "+3" counts the photos not shown.
    const lines = card => W.textLines(card, shown).map(F.clean).filter(text => text && !/^\+\d+$/.test(text));
    const found = [];
    for (const title of scope.querySelectorAll('[data-ad-rendering-role=title]')) {
      if (title.closest(ARTICLE) || messages.some(message => message.contains(title))) continue;
      let card = title;
      while (card && card !== scope && !lines(card).length) card = card.parentElement;
      // A hidden title beside a shared photo can lead up into the post's header.
      if (!card || card === scope || messages.some(message => card.contains(message)) || card.querySelector('[data-ad-rendering-role=profile_name],[data-ad-rendering-role=like_button]') || found.some(other => other.contains(card))) continue;
      found.push(card);
    }
    return found.map(card => {
      const text = lines(card);
      // "€300", "· Tallinn": a line that starts with the separator continues the one before.
      const joined = [];
      for (const line of text) {
        if (/^·/.test(line) && joined.length) joined[joined.length - 1] += ' ' + line;
        else if (!/^·?$/.test(line) && !joined.includes(line)) joined.push(line);
      }
      return joined.join('\n');
    });
  }

  // Profile links carry base64 "comment:<post>_<id>"; reduce it to the numeric comment id.
  function plain(value) {
    if (/^\d+$/.test(value)) return value;
    try { return /^comment:\d+_(\d+)$/.exec(atob(value))?.[1] || value; } catch { return value; }
  }

  function identity(article) {
    const links = [...article.querySelectorAll('a[href]')].filter(e => own(e, article));
    const all = links.map(a => {
      try {
        const u = new URL(a.href, location.href);
        if (!/^(www\.|m\.)?facebook\.com$/.test(u.hostname)) return null;
        const raw = u.searchParams.get('comment_id');
        const parent = raw && plain(raw);
        const reply = u.searchParams.get('reply_comment_id');
        // Numeric ids come from the timestamp permalink, which also names the parent of a reply.
        return parent ? {id: reply || parent, parent: reply ? parent : null, url: u.href, exact: /^\d+$/.test(raw), stamp: time.test(F.clean(a.innerText || ''))} : null;
      } catch { return null; }
    }).filter(Boolean);
    // The text can link to another comment; the timestamp always links to this one.
    const found = all.some(value => value.stamp) ? all.filter(value => value.stamp) : all;
    const unique = [...new Set(found.map(value => value.id))];
    if (unique.length > 1) throw Error('Ambiguous comment permalink; refresh the post.');
    if (found.length) {
      const {id, parent, url} = found.find(value => value.exact) || found[0];
      return {id, parent, url};
    }
    if (!identities.has(article)) identities.set(article, 'dom-' + (++serial));
    return {id: identities.get(article), parent: null, url: null};
  }

  function comment(article) {
    const id = identity(article);
    // Read only this article's text, excluding nested replies and editable drafts.
    // aria-hidden skips Facebook's 1x1 screen-reader tooltip with the full date
    // ("Thursday, November 12, 2026 at 3:48 PM"), which led every comment's text.
    const lines = W.textLines(article, element => own(element, article) &&
      !/^(?:Yanıtla|Beğen|Çeviriyi gör|Orijinalini gör)$/u.test(element.closest('[role=button],button')?.innerText?.trim()) &&
      !element.closest(EDITOR + ',script,style,[aria-hidden=true]') && F.visible(element)).map(F.clean).filter(Boolean);
    const author = lines[0] || article.getAttribute('aria-label') || '';
    // Identity comes from the author header only: a profile link counts when
    // its text is the author's name. A mention in the body names someone else
    // and must never stand in for the author (issue #84).
    const authorRef = F.profilePath ? [...article.querySelectorAll('a[href]')].filter(a => a.closest(ARTICLE) === article)
      .map(a => ({ref: F.profilePath(a.href !== undefined ? a.href : a.getAttribute('href')), name: F.clean(a.innerText || '')}))
      .find(candidate => candidate.ref && candidate.name && candidate.name === author)?.ref || null : null;
    const ti = lines.findIndex((text, index) => index < 7 && time.test(text));
    // A link preview repeats its title (once as text, once as the heading of its link).
    const body = lines.slice(1).filter((text, index) => index + 1 !== ti && !action.test(text) && !W.commentBadge.test(text)).filter((text, index, all) => text !== all[index - 1]);
    // A bare number after the text is the reaction count.
    if (body.length > 1 && /^\d+$/.test(body[body.length - 1])) body.pop();
    const ancestor = article.parentElement.closest(ARTICLE);
    const parent = ancestor && root.contains(ancestor) ? identity(ancestor).id : id.parent;
    // Facebook starts a reply with a link to the person it answers, who need not be the
    // author of the thread's first comment: a reply to a reply joins the same thread.
    const replyTo = parent ? [...article.querySelectorAll('a[href]')].filter(a => own(a, article) && (!F.profilePath || F.profilePath(a.href))).map(a => F.clean(a.innerText || '')).find(name => name && name !== author && body[0] && body[0].startsWith(name) && /^(?:\s|$)/.test(body[0].slice(name.length))) || null : null;
    const likes = likeButtons(article);
    return {id: id.id, author, author_ref: authorRef, time: ti >= 0 ? lines[ti] : '', text: body.join('\n'), parent_id: parent, reply_to: replyTo, url: id.url, links: commentLinks(article), reaction_label: likes.length === 1 ? label(likes[0]) || F.clean(likes[0].innerText || '') : ''};
  }

  // A comment's own Like button: "Like" until you react, then "Remove <your reaction>".
  const likeButtons = article => [...article.querySelectorAll('[role=button],button')].filter(element => own(element, article) && F.visible(element) && W.commentLike.test(label(element) || F.clean(element.innerText || '')));

  const fingerprint = value => JSON.stringify([value.id, value.author, value.author_ref, value.text, value.parent_id, value.url]);
  function collect() {
    current();
    const result = [...root.querySelectorAll(ARTICLE)].filter(F.visible).map(element => ({element, value: comment(element)}));
    const ids = new Set();
    for (const {value} of result) {
      if (ids.has(value.id)) throw Error('Duplicate comment identity; refresh the post.');
      ids.add(value.id);
    }
    return result;
  }

  // Facebook hides replies behind "View replies" buttons and later top-level
  // comments behind "View more comments"; neither is in the page until pressed.
  // Press both in bounded rounds (loaded comments can hide replies of their own,
  // and a reply can hide further replies) until the requested batch is ready.
  // Facebook opens comments under "Most relevant", which hides comments it
  // ranks low: the post's count includes them, the list does not, and no
  // load-more button remains (a post counting 18 comments listed only 12).
  // Switch the sort to "All comments" first when the control is there and
  // unambiguous; any doubt leaves the sort exactly as Facebook left it.
  // False when the menu did not open, or the switch emptied the list and it did not come back.
  async function showAllComments(wait) {
    // Each sort menu item is its name over a description line ("All comments\nShow all
    // comments, including potential spam."): match the name line only.
    const text = element => F.clean((element.innerText || '').split('\n')[0]) || label(element);
    const controls = () => [...root.querySelectorAll('[role=button],button')].filter(element => F.visible(element));
    if (controls().some(element => W.allComments.test(text(element)))) return true;
    const triggers = controls().filter(element => W.commentSort.test(text(element)));
    if (triggers.length !== 1) return true;
    const had = commentShown();
    triggers[0].click();
    // The menu can be mounted in a portal. Refresh candidate names when the
    // page changes, and check candidate visibility at the normal poll rate.
    let candidates = [];
    let nextScan = 0;
    const menu = new MutationObserver(() => { nextScan = 0; });
    menu.observe(document.body, {subtree: true, childList: true, characterData: true, attributes: true});
    let option;
    try {
      option = await wait(() => {
        const now = Date.now();
        if (now >= nextScan) {
          nextScan = now + 250;
          candidates = [...document.querySelectorAll('[role=menuitem],[role=option],[role=button],button')]
            .filter(element => W.allComments.test(text(element)));
        }
        const found = candidates.filter(element => element.isConnected && F.visible(element));
        return found.length === 1 ? found[0] : null;
      }, 5000);
    } finally {
      menu.disconnect();
    }
    if (!option) {
      // Close the menu again so it does not stay over the comments; a click Facebook
      // ignored opened none, and another would open it.
      if (triggers[0].isConnected && triggers[0].getAttribute('aria-expanded') !== 'false') triggers[0].click();
      return false;
    }
    option.click();
    // The list reloads under the new sort; wait until the menu is gone.
    await wait(() => !option.isConnected || !F.visible(option), 5000);
    // Facebook empties it first and refills it seconds later (5 s live, 2026-12-30).
    return !had || !!await F.waitFor(commentShown, 10000);
  }

  // A post dialog's comment pane loads the next batch on scroll, with no
  // load-more button at all: the first batch (11 of 94 comments, issue #39)
  // looked complete to a button-only loader. Scroll every scrollable
  // ancestor of the last comment (and the root) to the bottom; true when
  // anything actually scrolled.
  function scrollComments() {
    let scrolled = false;
    const dive = element => {
      if (element && element.scrollHeight > element.clientHeight) {
        element.scrollTop = element.scrollHeight;
        scrolled = true;
      }
    };
    const all = [...root.querySelectorAll(ARTICLE)];
    let element = all.length ? all[all.length - 1] : null;
    while (element) {
      dive(element);
      element = element.parentElement;
    }
    dive(root);
    return scrolled;
  }

  async function expandReplies(wait) {
    const loadsMore = element => {
      const text = F.clean(element.innerText || '') || label(element);
      return W.viewReplies.test(text) || W.viewMoreComments.test(text);
    };
    const remaining = () => [...root.querySelectorAll('[role=button],button')].filter(element => F.visible(element) && loadsMore(element));
    for (let round = 0; round < 25; round++) {
      if (root.querySelectorAll(ARTICLE).length >= commentLimit) return false;
      const buttons = remaining();
      if (!buttons.length) {
        // No button: the pane may still load on scroll. Scroll, and only
        // call the thread complete when scrolling loads nothing either.
        const before = root.querySelectorAll(ARTICLE).length;
        if (scrollComments()
          && await wait(() => root.querySelectorAll(ARTICLE).length > before || remaining().length ? true : null, 5000)) continue;
        // A load replaces its button with a spinner before the next batch's
        // button appears: one short re-check, so a batch still in flight is
        // not mistaken for the end of the thread.
        if (!await wait(() => remaining().length ? true : null, 1500)) return true;
        continue;
      }
      const before = root.querySelectorAll(ARTICLE).length;
      for (const button of buttons.slice(0, commentLimit - before)) {
        if (button.isConnected) button.click();
      }
      const grew = await wait(() => root.querySelectorAll(ARTICLE).length > before || buttons.every(button => !button.isConnected || !F.visible(button) || !loadsMore(button)), 5000);
      // Never hand back a partial thread as if it were complete: a button
      // that is still there and still loads nothing means Facebook did not
      // finish loading, which is how a counted 18 comments became a listed 12.
      // The caller marks the result incomplete: failing outright would leave a
      // busy post (more batches than the round cap) unreadable.
      if (!grew) return !remaining().length;
    }
    return !remaining().length;
  }

  // A story (issue #89) has no post dialog or comments: the viewer shows the
  // author, a time, the photo or video, and any text over it. Read those, and
  // let the app offer a photo story's picture in the photo viewer (no video)
  // or play a video story through the normal player (video = the story).
  function storyDetail() {
    const authorLink = [...root.querySelectorAll('a[href]')].find(a => {
      if (!F.visible(a) || a.closest(ARTICLE)) return false;
      const text = F.clean(a.innerText || '');
      if (!text) return false;
      let url;
      try { url = new URL(a.href, location.href); } catch { return false; }
      return /(^|\.)facebook\.com$/.test(url.hostname)
        && !/^\/(stories|photo|reel|videos|watch|hashtag)\b/.test(url.pathname);
    });
    const author = authorLink ? F.clean(authorLink.innerText || '') : '';
    const lines = [...root.querySelectorAll('[dir=auto]')]
      .filter(element => F.visible(element) && !element.closest(ARTICLE + ',' + EDITOR + ',a,[role=button],button'))
      .map(element => F.clean(element.innerText || ''))
      .filter(Boolean);
    const when = lines.find(line => time.test(line)) || '';
    const image = [...root.querySelectorAll('img')].find(element => F.visible(element) && (element.alt || element.naturalWidth >= 200));
    const video = [...root.querySelectorAll('video')].find(element => F.visible(element));
    const text = [...new Set(lines.filter(line => line !== author && line !== when))].join('\n')
      || (image && !video ? F.clean(image.alt || '') : '');
    return JSON.stringify({
      url: target, pageLanguage, author, time: when, text, comments: [],
      links: links(root, []), video: video ? target : null,
      comment_identity: null, reaction_label: '', reaction_pressed: null
    });
  }

  const commentShown = () => [...root.querySelectorAll(ARTICLE)].some(F.visible);
  const postButton = name => [...root.querySelectorAll('[data-ad-rendering-role=' + name + ']')].find(element => F.visible(element) && !element.closest(ARTICLE));
  // Facebook's count of comments and replies, a bare number on the post's comment button (nothing
  // when there are none); null when it is shortened ("1.2K") or there is no such button.
  function counted() {
    const button = postButton('comment_button');
    // The number is on the button around the marked label, not in it.
    const text = button ? F.clean((button.closest('[role=button]') || button).innerText || '') : null;
    return text === '' ? 0 : /^\d+$/.test(text) ? Number(text) : null;
  }
  // Comments but no count: Facebook has not drawn the count yet.
  const allShown = () => {
    const count = counted(), shown = [...root.querySelectorAll(ARTICLE)].filter(F.visible).length;
    return count === 0 ? !shown : count !== null && shown >= count;
  };

  async function read(firstOpen = false) {
    current();
    if (story) return storyDetail();
    // Facebook draws the comments seconds after the post, then the comment box. While the count
    // or the copy of the post behind its dialog has comments and the pane none, they are coming.
    const ready = () => commentShown() || (!counted() && !document.querySelectorAll(ARTICLE).length
      && ([...root.querySelectorAll(EDITOR)].some(F.visible) || (postButton('like_button') && !postButton('comment_button'))));
    const drawn = firstOpen ? await F.waitFor(ready, 10000) : ready();
    current();
    // Let the post become readable while Facebook still has comments to fetch.
    let deadline = firstOpen ? Date.now() + 2000 : Infinity;
    let deferred = !drawn;
    const waitForComments = async (predicate, timeout) => {
      const remaining = Math.min(timeout, deadline - Date.now());
      const result = remaining > 0 ? await F.waitFor(predicate, remaining) : predicate();
      if (!result && remaining < timeout) deferred = true;
      return result;
    };
    const watch = /\/videos\/|^\/watch\/?/.test(new URL(target).pathname);
    // A photo page's side panel holds only this photo's caption and comments.
    const photo = root.getAttribute('role') === 'complementary';
    // Comments and replies loaded by expandReplies() arrive collapsed too: expand again after it.
    const expandText = async () => {
      const expand = [...root.querySelectorAll('[role=button],button')].filter(element => F.visible(element) && seeMore(element) && (watch || photo || element.closest(ARTICLE + ',[data-ad-rendering-role=story_message]')));
      // Facebook ignores clicks until the page has woken up: click again what is still cut.
      const cut = () => expand.filter(button => button.isConnected && F.visible(button) && seeMore(button));
      for (let tries = 0; cut().length; tries++) {
        if (tries === 8) throw Error('Facebook has not expanded all text. Refresh the reader to retry.');
        for (const button of cut()) button.click();
        await F.waitFor(() => !cut().length, 1000);
      }
    };
    const whole = drawn && allShown();
    if (!whole && !await showAllComments(waitForComments)) deferred = true;
    // The replies get their own time, however long the sort took.
    if (firstOpen) deadline = Date.now() + 2000;
    await expandText();
    const complete = whole || Date.now() < deadline && await expandReplies(waitForComments);
    await expandText();
    const incomplete = complete && !deferred || drawn && allShown() ? {} : {comments_incomplete: true};
    const rows = collect().slice(0, commentLimit);
    records = new Map(rows.map(row => [row.value.id, {...row, key: fingerprint(row.value)}]));
    if (card) {
      return JSON.stringify({url: target, pageLanguage, ...reel, ...ownReaction(card, true), time: '', comments: rows.map(row => row.value), ...incomplete, video: target});
    }
    await reveal(root);
    const profile = root.querySelector('[data-ad-rendering-role=profile_name]');
    const headRoot = profile?.parentElement.parentElement.parentElement;
    const head = headRoot ? F.vtext(headRoot) : [];
    const messages = [...root.querySelectorAll('[data-ad-rendering-role=story_message]')].filter(element => F.visible(element) && !element.closest(ARTICLE));
    // Photo captions carry no story_message marker: the longest plain text block before the reactions.
    if (photo && !messages.length) {
      const like = root.querySelector('[data-ad-rendering-role=like_button]');
      const caption = [...root.querySelectorAll('[dir=auto]')].filter(element => F.visible(element) && !element.closest('a,h2,h3,' + ARTICLE + ',' + EDITOR) && (!like || element.compareDocumentPosition(like) & Node.DOCUMENT_POSITION_FOLLOWING)).sort((a, b) => (b.innerText || '').length - (a.innerText || '').length)[0];
      if (caption) messages.push(caption);
    }
    const watchCaption = !messages.length && watch;
    // Watch captions lack the story_message marker used by ordinary posts.
    if (watchCaption) messages.push(...[...root.querySelectorAll('[dir=auto][style*="text-align"]')].filter(element => F.visible(element) && !element.closest(ARTICLE + ',' + EDITOR)));
    // A shared post can have both the poster's message and the original item's message.
    // A main page must still identify one card; an individual post dialog already scopes it.
    if (messages.length > 1 && !watchCaption && root.getAttribute('role') !== 'dialog') {
      const cards = F.postCards().filter(element => root.contains(element));
      const owners = cards.filter(element => !cards.some(other => other !== element && other.contains(element)));
      if (owners.length !== 1) throw Error('More than one post is visible. Open the individual post permalink.');
    }
    const outerMessages = messages.filter(element => !messages.some(other => other !== element && other.contains(element)));
    const blocks = new Map(outerMessages.map(element => [element, F.postText(element)]));
    const firstMessage = outerMessages.find(element => blocks.get(element));
    const like = root.querySelector('[data-ad-rendering-role=like_button]');
    // Group names and coauthors stay in the header. A source after the
    // sharer's message belongs in the body, in Facebook's document order.
    // profileName drops the name's own buttons: a group you are not in says "· Join".
    const names = [];
    const addName = (element, name) => {
      name = F.clean(name).replace(/\s+/g, ' ');
      if (!name) return;
      if ((firstMessage?.compareDocumentPosition?.(element) & Node.DOCUMENT_POSITION_FOLLOWING)
          && (!like || element.compareDocumentPosition(like) & Node.DOCUMENT_POSITION_FOLLOWING)) blocks.set(element, name);
      else names.push(name);
    };
    for (const element of root.querySelectorAll('[data-ad-rendering-role=profile_name]')) {
      if (F.visible(element) && !element.closest(ARTICLE + ',[data-ad-rendering-role=story_message]')) {
        addName(element, F.profileName ? F.profileName(element) : element.innerText || '');
      }
    }
    for (const h of sharedAuthors(root)) addName(h, h.querySelector('a[href]').innerText || '');
    // A photo page names its poster in the panel's first linked heading.
    const photoAuthor = photo && !profile ? F.clean([...root.querySelectorAll('h2 a[href],h3 a[href]')].find(a => F.visible(a) && !a.closest(ARTICLE))?.innerText || '').replace(/\s+/g, ' ') : '';
    const author = names.length ? [...new Set(names)].join(' / ') : profile ? F.clean(profile.innerText || '').replace(/\s+/g, ' ') : photoAuthor;
    const ordered = [...blocks].sort(([a], [b]) => {
      const position = a.compareDocumentPosition?.(b);
      return position & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : position & Node.DOCUMENT_POSITION_PRECEDING ? 1 : 0;
    });
    const share = {};
    const verified = await sharedLinks(root, share);
    const mediaText = attachments(root, messages);
    const boundary = ordered.findIndex(([element]) => element === verified.source);
    if (boundary > 0 && boundary + 1 < ordered.length) {
      share.caption = ordered.slice(0, boundary).map(([, body]) => body).filter(Boolean).join('\n');
      share.original = [...new Set([...ordered.slice(boundary + 1).map(([, body]) => body), ...mediaText].filter(Boolean))].join('\n');
    }
    const text = [...new Set([...ordered.map(([, text]) => text), ...mediaText].filter(Boolean))].join('\n');
    return JSON.stringify({url: target, pageLanguage, author, ...ownReaction(root), comment_identity: commentIdentities.state(), time: head.find(text => time.test(text)) || (headRoot ? [...headRoot.querySelectorAll('a[href]')].map(scrambled).find(text => time.test(text)) : '') || '', text, comments: rows.map(row => row.value), ...incomplete, share, links: [...verified.links, ...links(root, messages)], video: videoTarget(root)});
  }

  function selected(id) {
    current();
    const row = records.get(id);
    if (!row || !row.element.isConnected || !root.contains(row.element) || fingerprint(comment(row.element)) !== row.key) throw Error('Selected comment changed or disappeared. Refresh and select it again.');
    const matches = collect().filter(other => other.value.id === id);
    if (matches.length !== 1 || matches[0].element !== row.element) throw Error('Selected comment is ambiguous or stale.');
    return row.element;
  }

  // Facebook draws reply boxes beside the comments, one per open thread, outside every article.
  // The top-level box sits outside the comment list, so it alone encloses every other box.
  // A reply box is never the top-level composer, so it leaves the contest first; a reply box
  // winning the enclosure test used to reject a page whose real composer was right there.
  function composer() {
    const boxes = [...root.querySelectorAll(EDITOR)].filter(element => F.visible(element) && F.enabled(element) && !element.closest(ARTICLE) && !W.replyStart.test(label(element)));
    if (boxes.length !== 1) {
      if (!boxes.length) return null;
      const first = root.querySelectorAll(ARTICLE)[0];
      if (first) {
        const scope = box => { let element = first; while (!element.contains(box)) element = element.parentElement; return element; };
        const found = boxes.filter(box => boxes.every(other => other === box || (scope(box) !== scope(other) && scope(box).contains(scope(other)))));
        if (found.length === 1) return found[0];
      }
      // Facebook can render the one composer twice in a post view (in-flow and a sticky
      // bar): same name, neither enclosing the other, so the enclosure test finds nothing.
      // They mirror a single composer, and prepare() verifies by focus before typing.
      if (boxes.every(box => label(box) === label(boxes[0]))) return boxes[0];
      return null;
    }
    return boxes[0];
  }

  // The box Facebook focused for this comment's Reply: it follows the comment, with only the
  // same thread between them. Replies are not nested in the comment they answer.
  function threadBox(article) {
    const box = document.activeElement;
    const allowed = [...root.querySelectorAll(EDITOR)].filter(element => F.visible(element) && F.enabled(element) && [null, article].includes(element.closest(ARTICLE)));
    const follows = (a, b) => a.compareDocumentPosition(b) & 4;
    if (!allowed.includes(box) || box === composer() || !follows(article, box)) return null;
    const threadOf = value => value.parent_id || value.id;
    const thread = threadOf(comment(article));
    return collect().every(({element, value}) => !follows(article, element) || !follows(element, box) || threadOf(value) === thread) ? box : null;
  }

  function editorFor(parent) {
    current();
    return parent === null ? composer() : threadBox(selected(parent));
  }

  const flat = text => F.clean(text).replace(/\s+/g, ' ');
  // The words of a comment. Facebook can turn :) into an emoji, trim a link's address and
  // cut long text behind See more, so confirmation compares words and only their start.
  const words = text => F.clean(text).replace(/https?:\/\/(www\.)?/g, '').replace(/[^\p{L}\p{N}]/gu, '').toLowerCase();

  // Returns the exact text to type at the caret, which is left after any prefilled name.
  async function prepare(parent, text, expectedIdentity = null) {
    current();
    pending = null;
    let thread = null, replyTo = '';
    if (parent !== null) {
      const article = selected(parent);
      const replies = [...article.querySelectorAll('[role=button],button,a')].filter(element => own(element, article) && F.visible(element) && W.reply.test(label(element) || F.clean(element.innerText || '')));
      if (replies.length !== 1) throw Error('The selected comment has no unique Reply action. Nothing was sent.');
      const value = comment(article);
      thread = value.parent_id || value.id;
      replyTo = flat(value.author || '');
      // Blurred first, so the focus afterwards can only come from this Reply.
      document.activeElement?.blur?.();
      replies[0].click();
    }
    const editor = await F.waitFor(() => editorFor(parent), 5000);
    if (!editor) {
      if (parent !== null) throw Error('No unique editor inside the selected comment thread. Nothing was sent.');
      // The first line is the translated message; the inventory rides along for debug reports.
      const seen = [...root.querySelectorAll(EDITOR)].map(element => `${label(element) || '(no name)'} [${F.visible(element) ? 'visible' : 'hidden'}${element.closest(ARTICLE) ? ', in a comment' : ''}]`);
      throw Error(`No unique comment box on this post. Nothing was sent.\nEditors on the page: ${seen.join(' | ') || 'none'}`);
    }
    const identity = commentIdentities.capture(editor, expectedIdentity);
    // Replying prefills the person's name. Older boxes were named "Reply to <name>"; since
    // 2026-11 they say "Reply as <you>", so the name is matched against the comment's author.
    const draft = contents(editor);
    const prefilled = draft && parent !== null && (flat(draft) === replyTo || label(editor).includes(draft));
    if (draft && !prefilled) throw Error('The Facebook editor already contains a draft. Nothing was overwritten.');
    editor.scrollIntoView({block: 'center'});
    const name = label(editor);
    if (!name || name.length > 160) throw Error('The comment editor has no reliable accessible name. Nothing was sent.');
    const refs = F.pageSnapshot(name).split('\n').map(line => line.split('\t')).filter(row => row[1] === 'textbox');
    // Two open boxes can share a name, so the one that takes focus is the one to fill.
    const found = refs.some(row => { try { F.pageTarget(row[0], 'fill', false); } catch { return false; } return document.activeElement === editor; });
    if (!found) throw Error('The comment editor is ambiguous. Nothing was sent.');
    if (draft) { const selection = getSelection(); selection.selectAllChildren(editor); selection.collapseToEnd(); }
    const typed = draft && !/[  ]$/.test(rawContents(editor)) ? ' ' + text : text;
    pending = {parent, thread, start: words(text).slice(0, 40), text: flat(rawContents(editor) + typed), editor, identity, before: new Set(collect().map(row => row.value.id))};
    return JSON.stringify(typed);
  }

  function check() {
    current();
    if (!pending || !pending.editor.isConnected || document.activeElement !== pending.editor || flat(contents(pending.editor)) !== pending.text || editorFor(pending.parent) !== pending.editor) throw Error('The selected comment editor changed. Nothing was sent.');
    commentIdentities.check(pending.editor, pending.identity);
    return true;
  }

  async function confirm() {
    const sent = pending;
    pending = null;
    if (!sent) throw Error('There is no pending submission.');
    const confirmed = await F.waitFor(() => {
      // A group that reviews newcomers ("Participation review") opens its questions instead of
      // posting: a shown dialog outside the post, with answer controls and no comment editor.
      const questions = window.__blindfbQuestions.dialog(root);
      if (questions) return {questions};
      current();
      // A reply's own box can vanish once sent; one that stays must have been emptied.
      if (sent.editor.isConnected && contents(sent.editor)) return false;
      // While posting, a comment's permalink holds a temporary client id, so it is not accepted yet.
      // A reply to a reply joins the thread's top comment, with the name at the start of its text.
      return collect().some(({value}) => value.url && !/^client:/.test(value.id) && !sent.before.has(value.id) && (value.parent_id === sent.parent || value.parent_id === sent.thread) && words(value.text).includes(sent.start));
    }, 12000);
    if (!confirmed) throw Error('Submission was not confirmed in the selected thread. Refresh before trying again; do not resend automatically.');
    if (confirmed.questions) return window.__blindfbQuestions.read(confirmed.questions);
    return read();
  }

  // Like ('like') or remove your reaction ('none') on one exact comment; confirmed by its
  // Like button changing state. Already in that state: nothing is pressed, so a retry after
  // a lost page cannot undo the first press.
  async function like(id, want) {
    const article = selected(id);
    const buttons = likeButtons(article);
    if (buttons.length !== 1) throw Error('The selected comment has no unique Like button. Nothing was changed.');
    const button = buttons[0];
    const reacted = () => !W.commentUnliked.test(label(button) || F.clean(button.innerText || '')) || button.getAttribute('aria-pressed') === 'true';
    if (want !== undefined && reacted() === (want !== 'none')) return read();
    const state = () => [label(button), button.getAttribute('aria-pressed'), F.clean(button.innerText || ''), button.className].join('|');
    const before = state();
    button.click();
    if (!await F.waitFor(() => !button.isConnected || state() !== before, 8000)) throw Error('Facebook did not confirm the Like. Refresh to check.');
    return read();
  }

  let sharing = null;
  let openingShare = null;
  // Facebook answers some buttons (Share) only to a full pointer sequence, not a bare click().
  const activate = element => (F.press ? F.press(element) : element.click());
  const SHARE_LAYER = '[role=dialog],[role=menu]';
  const SHARE_ACTION = '[role=button],button,[role=menuitem]';
  const shareVisible = element => F.visible(element) && !element.closest('[aria-hidden=true],[inert]');
  const shareLayers = () => [...document.querySelectorAll(SHARE_LAYER)].filter(shareVisible);
  const shareControls = (layer, selector) => [...layer.querySelectorAll(selector)]
    .filter(element => shareVisible(element) && element.closest(SHARE_LAYER) === layer);
  const shareName = element => label(element) || F.clean(element.innerText || '');
  const shareNowButton = dialog => shareControls(dialog, '[role=button],button')
    .filter(element => W.shareNow.test(shareName(element)));

  const shareButtons = () => [...(card || root).querySelectorAll('[role=button],button')].filter(element => !element.closest(ARTICLE) && shareVisible(element) && W.share.test(label(element)));

  function shareButton() {
    current();
    const buttons = shareButtons();
    if (buttons.length !== 1) throw Error('This post has no unique Share button. Nothing was shared.');
    return buttons[0];
  }

  // Facebook ignores script clicks on Share inside a post dialog, so the backend clicks it for
  // real (`page click`). This is the post's Share button as a page-snapshot reference, or null.
  // Buttons with the same name (the same post behind the dialog) are told apart by their order,
  // which is the snapshot's order.
  async function shareTarget() {
    current();
    // Facebook draws a post's action buttons 3 to 7 seconds after the post itself (live 2026-12-30).
    await F.waitFor(() => shareButtons().length === 1, 15000);
    const button = shareButton();
    const layers = shareLayers();
    openingShare = { button, before: new Set([button, ...layers, ...layers.flatMap(layer => shareControls(layer, SHARE_ACTION))]) };
    const name = label(button);
    if (!F.pageSnapshot || !name) return JSON.stringify(null);
    const same = [...document.querySelectorAll('[role=button],button')].filter(element => F.visible(element) && label(element) === name);
    const rows = F.pageSnapshot(name).split('\n').map(line => line.split('\t')).filter(row => row[1] === 'button' && row[2] === name);
    const index = same.indexOf(button);
    return JSON.stringify(index >= 0 && rows.length === same.length ? rows[index][0] : null);
  }

  // Open Facebook's own share dialog for this post and report its audience; nothing is shared yet.
  // `clicked`: the backend already clicked Share (see shareTarget); otherwise press it here.
  async function shareOpen(clicked = false) {
    if (!openingShare && !clicked) await shareTarget();
    const opening = openingShare;
    openingShare = null;
    sharing = null;
    if (!opening || location.href !== address) throw Error('Facebook did not open its share dialog. Nothing was shared.');
    // A browser click can replace the original post dialog and its Share button.
    if (!clicked) {
      const button = shareButton();
      if (button !== opening.button) throw Error('This post has no unique Share button. Nothing was shared.');
      activate(button);
    }
    const fresh = element => !opening.before.has(element) && F.enabled(element);
    let wentToFeed = false;
    const found = await F.waitFor(() => {
      if (location.href !== address) throw Error('Facebook did not open its share dialog. Nothing was shared.');
      const layers = shareLayers();
      const dialogs = layers.filter(layer => layer.getAttribute('role') === 'dialog');
      const editors = dialogs.flatMap(dialog => {
        const buttons = shareNowButton(dialog).filter(element => !opening.before.has(element));
        if (buttons.length !== 1 || !F.enabled(buttons[0])) return [];
        const submit = buttons[0];
        // An ordinary Share button can re-render inside the old post dialog.
        if (opening.before.has(dialog) && !W.shareNowExplicit.test(shareName(submit))
          && !shareControls(dialog, '[role=button],button').some(element => W.editPrivacy.test(shareName(element)))) return [];
        return [{dialog, submit}];
      });
      if (editors.length === 1) return editors[0];
      if (editors.length || wentToFeed) return null;
      const feed = layers.flatMap(layer => shareControls(layer, SHARE_ACTION))
        .filter(element => fresh(element) && W.shareToFeed.test(shareName(element)));
      if (feed.length === 1) {
        wentToFeed = true;
        activate(feed[0]);
        return null;
      }
      // The choice window's words are only taught in English and French. In any
      // other language (Estonian "Jaga uudisvoos", Russian, …) no row matches, so
      // recognise the window by its shape instead: a fresh layer of three or
      // more fresh targets with no text box and no Share now button of its own.
      // The feed target is first in every language recorded (English, French),
      // so press the first row — the editor it opens is verified as usual.
      const sheets = layers.map(layer => ({layer, rows: shareControls(layer, SHARE_ACTION).filter(fresh)}))
        .filter(({layer, rows}) => rows.length >= 3 && shareNowButton(layer).length === 0
          && shareControls(layer, EDITOR).length === 0);
      if (sheets.length === 1) {
        wentToFeed = true;
        activate(sheets[0].rows[0]);
      }
      return null;
    }, 10000);
    if (!found) throw Error('Facebook did not open its share dialog. Nothing was shared.');
    const privacy = shareControls(found.dialog, '[role=button],button').map(shareName).find(text => W.editPrivacy.test(text)) || '';
    sharing = {...found, before: opening.before, text: ''};
    return JSON.stringify({audience: (privacy.match(W.sharingWith) || [])[1] || 'Facebook default'});
  }

  function shareDialog() {
    if (location.href !== address || !sharing || !sharing.dialog.isConnected || !shareVisible(sharing.dialog)) throw Error('The share dialog closed. Nothing was shared.');
    return sharing.dialog;
  }

  // Focus the share dialog's text box and return its backend reference for `page fill`.
  function shareFill(text) {
    const dialog = shareDialog();
    const boxes = shareControls(dialog, EDITOR).filter(F.enabled);
    if (boxes.length !== 1) throw Error('The share dialog has no unique text box. Nothing was shared.');
    const editor = boxes[0];
    if (contents(editor)) throw Error('The share text box already contains text. Nothing was shared.');
    const name = label(editor) || F.clean(editor.getAttribute('aria-placeholder') || '');
    const refs = F.pageSnapshot(name).split('\n').map(line => line.split('\t')).filter(row => row[1] === 'textbox');
    if (!name || refs.length !== 1) throw Error('The share text box is ambiguous. Nothing was shared.');
    F.pageTarget(refs[0][0], 'fill', false);
    sharing.editor = editor;
    sharing.text = F.clean(text);
    return JSON.stringify(refs[0][0]);
  }

  // Press Share now once and wait for Facebook to close its dialog; never retried.
  async function shareNow() {
    const dialog = shareDialog();
    if (sharing.editor && contents(sharing.editor) !== sharing.text) throw Error('The share text did not match. Nothing was shared.');
    const buttons = shareNowButton(dialog).filter(element => !sharing.before.has(element));
    if (buttons.length !== 1 || buttons[0] !== sharing.submit || !F.enabled(buttons[0])) throw Error('The Share now button is missing. Nothing was shared.');
    sharing = null;
    buttons[0].click();
    if (!await F.waitFor(() => !dialog.isConnected || !F.visible(dialog), 15000)) throw Error('Facebook did not confirm the share. Check your profile before trying again; do not share again automatically.');
    return 'shared';
  }

  // Close the unsent share; when Facebook asks about the draft, drop it (nothing was shared).
  async function shareClose() {
    const dialog = sharing && sharing.dialog;
    sharing = null;
    const close = dialog?.isConnected && shareVisible(dialog)
      ? shareControls(dialog, '[role=button],button').filter(element => W.close.test(shareName(element))) : [];
    if (close.length !== 1) return 'closed';
    close[0].click();
    const discard = await F.waitFor(() => [...document.querySelectorAll('[role=button],button')].find(element => F.visible(element) && W.discardDraft.test(F.clean(element.innerText || '') || label(element))), 2000);
    if (discard) discard.click();
    return 'closed';
  }

  // React to a reel from its card (the backend's react command only knows post layouts).
  // The Like button reads "Like" with no reaction, "Remove <reaction>" otherwise; in French
  // "J’aime, 28 réactions". W.reelReaction reads either into 'none' or a reaction keyword.
  async function reelReact(kind) {
    current();
    if (!['like', 'love', 'care', 'haha', 'wow', 'sad', 'angry', 'none'].includes(kind)) throw Error('Unknown reaction. Nothing was changed.');
    const scope = card || root;
    const reaction = element => W.reelReaction(label(element), element.getAttribute('aria-pressed'));
    const like = () => {
      const found = [...scope.querySelectorAll('[role=button][aria-label]')].filter(element => F.visible(element) && !element.closest(ARTICLE) && reaction(element) !== null);
      return found.length === 1 ? found[0] : null;
    };
    const button = like();
    if (!button) throw Error('This reel has no Like button. Nothing was changed.');
    if (reaction(button) === kind) return read();
    if (kind === 'none' || kind === 'like' && reaction(button) === 'none') button.click();
    else {
      // Facebook mounts its reaction menu trigger only while Like has keyboard focus.
      button.focus({preventScroll: true});
      const open = await F.waitFor(() => {
        const found = buttonLabeled(scope, W.react).filter(element => !element.closest(ARTICLE));
        return found.length === 1 ? found[0] : null;
      }, 3000);
      if (!open) throw Error('This reel has no unique React button. Nothing was changed.');
      open.click();
      const choice = await F.waitFor(() => {
        const dialog = [...document.querySelectorAll('[role=dialog]')].find(element => F.visible(element) && W.reactionsDialog.test(label(element)));
        const found = dialog && buttonLabeled(dialog, W.reactionName(kind));
        return found && found.length === 1 ? found[0] : null;
      }, 5000);
      if (!choice) throw Error('Facebook did not show its reactions. Nothing was changed.');
      choice.click();
    }
    if (!await F.waitFor(() => { const now = like(); return now && reaction(now) === kind; }, 8000)) throw Error('Facebook did not confirm the reaction. Refresh to check.');
    return read();
  }

  // Facebook's own translation: press See translation on the post and every comment that
  // offers it, or, when none does, See original on what is translated; then read again.
  // A reel's caption was read before its comments opened, so only its comments change.
  async function translate() {
    current();
    const pressable = pattern => [...root.querySelectorAll('[role=button],button')].filter(element => F.visible(element) && pattern.test(F.clean(element.innerText || '') || label(element)));
    // Never the panel's "Translate all comments": pressed again once done, it hangs the page.
    let buttons = pressable(W.seeTranslation);
    if (!buttons.length) buttons = pressable(W.hideTranslation);
    if (!buttons.length) throw Error('Facebook offers no translation for this post or its comments.');
    const text = () => root.innerText || '';
    const before = text();
    for (const button of buttons) if (button.isConnected) button.click();
    // The buttons change first and the texts follow one by one: wait until the text holds still.
    await F.waitFor(() => text() !== before, 8000);
    for (let last = '', still = 0, start = Date.now(); still < 3 && Date.now() - start < 6000;) {
      await F.sleep(300);
      const now = text();
      still = now === last ? still + 1 : 0;
      last = now;
    }
    return read();
  }

  window.__blindfbPost = {
    async readLinks(withPreview = false) {
      const scope = await F.waitFor(() => F.postRoot?.()
        || (/^\/photo(\.php)?\/?$/.test(location.pathname) && [...document.querySelectorAll('[role=complementary]')].find(element => F.visible(element)))
        || (/^\/reel\//.test(location.pathname) && window.__fbFeed?.reelRoot()), 5000);
      if (!scope) throw Error('The post links could not be read.');
      await reveal(scope);
      const messages = [...scope.querySelectorAll('[data-ad-rendering-role=story_message]')].filter(F.visible);
      target = location.href;
      const share = {};
      const verified = await sharedLinks(scope, share);
      // Reuse the visible post only. Never expand comments or click See more here.
      let preview;
      if (withPreview) {
        const bodies = messages.filter(e => !e.closest(ARTICLE));
        if (bodies.length === 1) {
          const text = F.postText(bodies[0]).replace(/\s+/g, ' ').trim();
          // One extra character tells the caller whether to keep the Enter hint.
          preview = Array.from(text.slice(0, 502)).slice(0, 251).join('');
        }
      }
      return JSON.stringify({share, preview, links: [...links(scope, messages), ...verified.links]});
    },
    setTitle(title) { current(); if (card && !reel.text) reel.text = title; return read(); },
    translate,
    like, shareTarget, shareOpen, shareFill, shareNow, shareClose, reelReact,
    loadMore() { commentLimit += 30; return read(); },
    async initialize(url, limit = Infinity) {
      commentLimit = limit;
      target = url;
      const path = new URL(url).pathname, isVideo = /\/videos\/|^\/watch\/?/.test(path);
      const inReelViewer = () => /^\/reel\//.test(new URL(location.href).pathname);
      const leaveComment = () => {
        const found = buttonLabeled(document, W.leaveComment);
        return found.length === 1 ? found[0] : null;
      };
      // Facebook can send a /videos/ link on to the reel viewer once the page has loaded.
      if (isVideo) await F.waitFor(() => inReelViewer() || leaveComment(), 15000);
      if (/^\/stories\/\d+/.test(path)) {
        story = true;
        root = await F.waitFor(() => F.postRoot?.()
          || [...document.querySelectorAll('[role=main],[role=dialog]')].find(element => F.visible(element) && element.querySelector('img,video,a[href]')), 15000);
        if (!root) throw Error('The story could not be read.');
        // A playing story moves on to the next one; hold this one still.
        for (const video of document.querySelectorAll('video')) { video.muted = true; video.pause(); }
        address = location.href;
        return read(true);
      }
      if (/^\/reel\//.test(path) || inReelViewer()) {
        card = await F.waitFor(reelCard, 15000);
        if (!card) throw Error('The reel could not be read.');
        // BlindFB plays the reel itself; a playing page would move on to the next reel.
        for (const video of document.querySelectorAll('video')) { video.muted = true; video.pause(); }
        const expandable = () => [...card.querySelectorAll('[role=button],button')].filter(element => F.visible(element) && seeMore(element));
        // A caption cut with "…" can get its See more a moment after the card shows.
        if (!expandable().length && /…/.test(card.innerText || '')) await F.waitFor(() => expandable().length, 3000);
        const expand = expandable();
        for (const button of expand) if (button.isConnected) button.click();
        if (expand.length && !await F.waitFor(() => expand.every(button => !button.isConnected || !F.visible(button) || !seeMore(button)), 5000)) throw Error('Facebook has not expanded the reel caption. Refresh the reader to retry.');
        const author = [...card.querySelectorAll('a[href]')].map(a => F.clean(a.innerText || '')).find(Boolean) || '';
        // Caption lines, without the author, badges, Follow and the reaction, comment and share counts.
        const lines = W.textLines(card, element => !element.closest('script,style,button,[role=button],[aria-hidden=true]') && F.visible(element)).map(text => F.clean(text).replace(/^[\s·]+|[\s·]+$/g, ''));
        const caption = lines.filter(text => text && text !== author && !W.captionNoise.test(text));
        await reveal(card);
        reel = {author, text: caption.join('\n'), links: links(card, card)};
        const comment = reelComment(card);
        if (comment.length !== 1) throw Error('This reel has no unique Comment button.');
        // "Commenter, 2 commentaires": the button says whether there are comments to wait for.
        const counted = /,\s*(?!0\b)\d/.test(label(comment[0]));
        comment[0].click();
        root = await F.waitFor(() => [...document.querySelectorAll('[role=complementary]')].find(element => F.visible(element) && element.querySelector(EDITOR + ',' + ARTICLE)), 10000);
        if (!root) throw Error("The reel's comments could not be opened.");
        // The panel shows its comment box before its comments.
        if (counted) await F.waitFor(() => root.querySelector(ARTICLE), 5000);
        address = location.href;
        return read(true);
      }
      // Watch only exposes the full post after opening its comments dialog.
      if (isVideo) {
        const button = leaveComment();
        if (!button) throw Error('The video comments could not be opened.');
        button.click();
      }
      root = await F.waitFor(() => {
        const visible = [...document.querySelectorAll('[role=dialog]')].filter(element => F.visible(element) && element.querySelector('[data-ad-rendering-role=profile_name]'));
        // Facebook nests one post dialog inside another wrapper dialog; keep the innermost.
        const candidates = visible.filter(element => !visible.some(other => other !== element && element.contains(other)));
        if (candidates.length > 1) throw Error('More than one post dialog is open.');
        // A photo page (/photo/?fbid=) shows the caption and comments in a side panel, unmarked.
        const photo = /^\/photo(\.php)?\/?$/.test(new URL(url).pathname) ? [...document.querySelectorAll('[role=complementary]')].find(element => F.visible(element) && element.querySelector('[data-ad-rendering-role=like_button]')) : null;
        return candidates[0] || document.querySelector('[role=main] [data-ad-rendering-role=profile_name]')?.closest('[role=main]') || photo;
      }, 15000);
      address = location.href;
      if (!root) throw Error('The post could not be read.');
      for (const video of document.querySelectorAll('video')) { video.muted = true; video.pause(); }
      return read(true);
    }, read, prepare, check, confirm,
    identityOpen: parent => commentIdentities.open(parent),
    identityAct: (token, choice, answers) => commentIdentities.act(token, choice, answers),
    identityCancel: token => commentIdentities.cancel(token)
  };
})();
