(async () => {
  // A reel or video page's cover frame: the poster of the video filling the most
  // of the screen. Reel pages also hold the next reels' videos, partly or not shown.
  const F = window.__fb;
  const shown = video => {
    const r = video.getBoundingClientRect();
    return Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0))
      * Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0));
  };
  const video = await F.waitFor(() => [...document.querySelectorAll('video')]
    .filter(video => video.poster && shown(video) > 0)
    .sort((a, b) => shown(b) - shown(a))[0] || null, 10000);
  return JSON.stringify(video ? video.poster : null);
})()
