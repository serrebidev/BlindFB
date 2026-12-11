// Manage a group, Page or admin screen in its own backend tab: list what the
// page offers (its buttons, switches, text fields and the section links of its
// own navigation), then apply the steps the user picks, one call at a time on
// the same live page. Labels are Facebook's own text, so any language works.
// Steps: ["press", label] | ["find", text] (the first control whose label
// holds text, scrolling the list until it shows) | ["type", text, field] |
// ["scroll"].
(async (steps) => {
  const { visible, press, sleep, clean, waitFor } = window.__fb;
  const LAYER = '[role=menu],[role=dialog],[role=listbox]';
  const CLICK = '[role=menuitem],[role=menuitemradio],[role=menuitemcheckbox],[role=button],[role=radio],[role=checkbox],[role=option],[role=switch],[role=combobox],[role=link],a[href],button,input[type=radio],input[type=checkbox]';
  // On the page itself a link only leaves it: sections come back as links instead.
  const MAINCLICK = '[role=button],[role=radio],[role=checkbox],[role=switch],[role=combobox],button,input[type=radio],input[type=checkbox]';
  const FIELD = 'input[type=text],input[type=search],input:not([type]),textarea,[contenteditable=true],[role=textbox]';
  const lines = (e) => (e.innerText || '').split('\n').map(clean).filter(Boolean);
  // Business Suite menu items have no box of their own (display: contents); their children do.
  const shown = (e) => (visible(e) || [...e.children].some(visible)) && !e.closest('[aria-hidden=true],[inert]');
  const landmark = () => document.querySelector('[role=main],main');
  // Business Suite has no main landmark: its whole page is the page.
  const main = () => landmark() || document.body;
  // A control's row: the nearest ancestor with text besides the control's own.
  const context = (e, label, root) => {
    for (let a = e.parentElement, i = 0; a && a !== root && i < 8; a = a.parentElement, i++) {
      const t = lines(a).filter((l) => l !== label);
      if (t.length) return (a.innerText || '').length < 400 ? t.slice(0, 3).join(', ') : '';
    }
    return '';
  };
  const optionsOf = (l, isMain) => {
    const out = [];
    for (const e of l.querySelectorAll(isMain ? MAINCLICK : CLICK)) {
      if (!shown(e) || out.some((o) => o.e.contains(e)) || e.matches(FIELD) || e.getAttribute('aria-disabled') === 'true') continue;
      const text = lines(e);
      const label = clean(e.getAttribute('aria-label') || '') || text[0] || '';
      if (!label) continue;
      out.push({
        e, label, text,
        detail: text.filter((t) => t !== label).join(' '),
        ctx: isMain ? context(e, label, l) : '',
        on: e.getAttribute('aria-checked') === 'true' || e.getAttribute('aria-pressed') === 'true' || e.checked === true,
      });
    }
    // The same label on several rows ("More", "Approve"): name the row, so a
    // press never lands on another row once the list moves.
    const count = {};
    for (const o of out) count[o.label] = (count[o.label] || 0) + 1;
    const seen = {};
    for (const o of out) {
      if (count[o.label] > 1 && (o.detail || o.ctx)) o.label += ' — ' + (o.detail || o.ctx);
      seen[o.label] = (seen[o.label] || 0) + 1;
      if (seen[o.label] > 1) o.label += ' (' + seen[o.label] + ')';
    }
    return out;
  };
  // Menus and dialogs already up when the page was first read (chat heads,
  // banners) are part of the page; only ones opened since count as layers.
  const state = window.__blindfbManage || (window.__blindfbManage = {
    base: new Set([...document.querySelectorAll(LAYER)].filter(shown)),
  });
  const top = () => [...document.querySelectorAll(LAYER)].filter((l) => shown(l) && !state.base.has(l)).pop();
  const root = () => top() || main();
  const sig = () => {
    const l = root();
    return [l, l ? optionsOf(l, l === main()).map((o) => o.label + (o.on ? '*' : '')).join('|') : ''];
  };
  // Wait for a press to show something, then for it to hold still.
  const settle = async ([l0, s0]) => {
    const t0 = Date.now();
    let [l, s] = sig();
    while (Date.now() - t0 < 5000 && l === l0 && s === s0) { await sleep(150); [l, s] = sig(); }
    for (let still = 0; still < 4 && Date.now() - t0 < 9000;) {
      await sleep(200);
      const [l2, s2] = sig();
      if (l2 === l && s2 === s) still++; else { still = 0; l = l2; s = s2; }
    }
  };
  // An empty queue ("No posts to review") has text but no buttons: still a screen.
  if (!await waitFor(() => (landmark() || document.readyState === 'complete') && lines(main()).length, 15000, 200)) {
    return JSON.stringify({ err: 'This page shows nothing to manage. You may not be an admin here, or Facebook did not load it.' });
  }
  if (!steps.length) await waitFor(() => optionsOf(main(), true).length, 3000, 200);
  // The last press was made in a menu or dialog; none left open means it finished.
  let inLayer = false;
  let last = '';
  for (const [kind, want, field] of steps) {
    const l = root();
    const isMain = l === main();
    if (kind === 'scroll') {
      const before = sig();
      scrollBy(0, innerHeight * 0.9);
      await settle(before);
      continue;
    }
    if (kind === 'type') {
      const fields = [...l.querySelectorAll(FIELD)].filter(shown);
      // A named field that is gone is never swapped for another: that text could land in the wrong setting.
      const box = field
        ? fields.find((f) => fieldLabel(f) === field) || (fields.length === 1 ? fields[0] : null)
        : fields.find((f) => f === document.activeElement) || fields[0];
      if (!box) return JSON.stringify({ err: 'There is no text field here to type into.' });
      box.focus();
      if (box.isContentEditable) document.execCommand('selectAll'); else box.select();
      document.execCommand('insertText', false, want);
      await sleep(500);
      continue;
    }
    // "find" names a person: "Ann" must never match "Anna Smith"'s controls.
    const word = new RegExp('(^|[^\\p{L}\\p{N}])' + want.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '($|[^\\p{L}\\p{N}])', 'u');
    const match = (o) => (kind === 'find' ? word.test(o.label) : o.label === want);
    let o = optionsOf(l, isMain).find(match);
    // A long list (members, requests) renders more rows as it scrolls.
    for (let i = 0; !o && isMain && i < 30; i++) {
      scrollBy(0, innerHeight * 0.8);
      await sleep(700);
      o = optionsOf(main(), true).find(match);
    }
    if (!o) return JSON.stringify({ err: 'Facebook no longer shows "' + want + '" here. Open it again.' });
    inLayer = !isMain;
    last = o.label;
    const before = sig();
    press(o.e);
    await settle(before);
  }
  const notes = [...document.querySelectorAll('[role=alert],[role=status]')].filter(shown).map((e) => clean(e.innerText)).filter(Boolean);
  const l = top();
  const r = l || main();
  const isMain = !l;
  const options = optionsOf(r, isMain);
  const used = new Set(options.flatMap((o) => o.text));
  // The page's own sections: links in the same group or settings area.
  const scope = location.pathname.split('/').slice(0, 3).join('/') + '/';
  const links = [];
  if (isMain) {
    const have = new Set([location.pathname, location.pathname + location.search]);
    for (const a of document.querySelectorAll('a[href]')) {
      if (!shown(a) || landmark() && landmark().contains(a) && !a.closest('[role=navigation],[role=tablist]')) continue;
      let u;
      try { u = new URL(a.href); } catch (e) { continue; }
      if (!/(^|\.)facebook\.com$/.test(u.hostname) || !u.pathname.startsWith(scope)) continue;
      if (/\/(user|posts|permalink|photos?|videos?|reel)\//.test(u.pathname)) continue;
      const label = lines(a)[0] || clean(a.getAttribute('aria-label') || a.title || '') || context(a, '', document.body).split(', ')[0];
      for (const k of ['__tn__', 'source', 'referrer', 'ref', 'nav_ref']) u.searchParams.delete(k);
      const key = u.pathname + u.search;
      if (!label || have.has(key)) continue;
      have.add(key);
      links.push([label, u.href]);
    }
  }
  return JSON.stringify({
    done: !l && inLayer,
    last,
    kind: isMain ? 'main' : r.getAttribute('role'),
    title: isMain ? clean(document.title).replace(/^\(\d+\)\s*/, '') : clean(r.getAttribute('aria-label') || ''),
    text: lines(r).filter((t) => !used.has(t)).slice(0, isMain ? 25 : 60),
    options: options.map((o) => [o.label, o.detail, o.on]),
    fields: [...r.querySelectorAll(FIELD)].filter(shown).map(fieldLabel),
    links,
    notes,
  });
  function fieldLabel(f) {
    return clean(f.getAttribute('aria-label') || f.getAttribute('placeholder') || (f.labels && f.labels[0] && f.labels[0].innerText) || '');
  }
})
