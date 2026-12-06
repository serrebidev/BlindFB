(async () => {
  const F = window.__fb;
  if (/^\/(reel|watch)(\/|$)|\/videos\//.test(location.pathname)) return JSON.stringify([]);
  const root = await F.waitFor(() => {
    const post = F.postRoot();
    return post && F.visible(post) && !post.closest('[aria-hidden=true],[inert]') ? post : null;
  }, 10000);
  if (!root) throw Error('The post could not be read.');
  const photos = new Map();
  for (const link of root.querySelectorAll('a[href]')) {
    if (link.closest('[role=article][aria-label],[aria-hidden=true],[inert]') || !F.visible(link)) continue;
    let url;
    try { url = new URL(link.href, location.href); } catch { continue; }
    const id = url.searchParams.get('fbid');
    if (url.protocol !== 'https:' || !/(^|\.)facebook\.com$/.test(url.hostname)
        || !/^\/photo(\.php)?\/?$/.test(url.pathname) || !id) continue;
    for (const key of [...url.searchParams.keys()]) if (/^(__cft__|__tn__|fbclid)/.test(key)) url.searchParams.delete(key);
    if (!photos.has(id)) photos.set(id, url.href);
  }
  return JSON.stringify([...photos.values()]);
})()
