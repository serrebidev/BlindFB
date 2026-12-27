(async () => {
  const F = window.__fb;
  const viewPost = /^(View post|Voir la publication|Xem bài viết|Gönderiyi gör)$/i;
  const parent = await F.waitFor(() => {
    const found = new Set();
    for (const a of document.querySelectorAll('a[href]')) {
      if (a.closest('[role=article][aria-label],[aria-hidden=true],[inert]') || !F.visible(a)) continue;
      const text = F.clean(a.innerText || '') || F.clean(a.getAttribute('aria-label') || '');
      if (viewPost.test(text)) found.add(a.href);
    }
    return found.size === 1 ? found.values().next().value : null;
  }, 3000);
  return JSON.stringify(parent);
})()
