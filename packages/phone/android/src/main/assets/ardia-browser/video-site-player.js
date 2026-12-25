(() => {
  const COVERED = "data-ardia-covered";
  const KEPT = "data-ardia-kept";
  const LEFT_ALONE = /(^|\.)(youtube|youtube-nocookie|netflix)\.com$/;
  const NARROWEST = 200;
  const SHORTEST = 112;
  const CLIP_SECONDS = 20;
  const WIDER = 1.2;
  const TALLER = 1.4;
  const OVERLAP = 4;
  const MOST_TEXTS = 300;
  const NEVER = /^(SCRIPT|STYLE|LINK|META|TEMPLATE|SOURCE|TRACK|HEAD)$/;
  const CAPTIONS = ["caption", "subtitle", "texttrack", "text-track", "cue"].flatMap((name) => [`[class*="${name}" i]`, `[id*="${name}" i]`]).join(",");
  const PRESSED = 'button,input,select,a[href],li,[role="button"],[role^="menu"],[role="slider"],[role="dialog"]';
  const CONTROLS = '[role="slider"],input[type="range"],progress';
  const AD_PARTS = ["skip", "ad-", "-ad", "ads", "ad_", "_ad", "vast", "ima"].flatMap((name) => [`[class*="${name}" i]`, `[id*="${name}" i]`]).join(",");
  const AD_TEXT = /skip ad|skip in \d|\badvertisement\b|\bad \d+ of \d+|^ad\b.{0,12}\d|пропустить|реклама/i;
  const CSS = `[${COVERED}],[${COVERED}] *{visibility:hidden!important;pointer-events:none!important}[${COVERED}][${KEPT}],[${COVERED}] [${KEPT}],[${COVERED}] [${KEPT}] *{visibility:visible!important}`;

  const framed = window.top !== window;
  const covered = new WeakMap();

  const upFrom = (node) => (node.parentNode instanceof ShadowRoot ? node.parentNode.host : node.parentElement);
  const seen = (node) => {
    const rect = node.getBoundingClientRect();
    const look = getComputedStyle(node);
    return rect.width > 0 && rect.height > 0 && look.visibility !== "hidden" && Number(look.opacity) > 0;
  };
  const around = (video) => {
    const box = video.getBoundingClientRect();
    const wide = framed && box.height > innerHeight * 0.5 ? innerWidth : box.width;
    const tall = framed && box.height > innerHeight * 0.5 ? innerHeight : box.height;
    const fits = (rect) => rect.width <= Math.max(wide, box.width * WIDER) + OVERLAP && rect.height <= Math.max(tall, box.height * TALLER) + OVERLAP;
    return { box, fits };
  };
  const levels = (video) => {
    const { fits } = around(video);
    const found = [];
    let below = video;
    while (below.parentNode && below !== document.body && (framed || below.parentNode !== document.body)) {
      found.push(below);
      const up = upFrom(below);
      if (!up || up === document.documentElement || !fits(up.getBoundingClientRect())) break;
      below = up;
    }
    return found;
  };
  const shellOf = (video) => { const found = levels(video); return found.length ? found[found.length - 1].parentNode : video.parentNode; };

  const adShowing = (shell) => {
    for (const node of shell.querySelectorAll(AD_PARTS)) {
      if (node.textContent.length < 80 && AD_TEXT.test(node.textContent.trim()) && node.getClientRects().length) return true;
    }
    return false;
  };
  const sharesShell = (video, shell) => [...shell.querySelectorAll("video")].some((other) => other !== video && other.offsetWidth >= NARROWEST && seen(other) && (!other.paused || other.currentTime > 0));

  const canTake = (video) => {
    if (LEFT_ALONE.test(location.hostname) || video.srcObject || video.error || video.loop) return false;
    if (video.played.length === 0 && video.paused) return false;
    if (video.offsetWidth < NARROWEST || video.offsetHeight < SHORTEST || video.closest("a[href]")) return false;
    if (video.muted && video.duration < CLIP_SECONDS) return false;
    if (!framed && video.videoHeight > video.videoWidth && video.offsetHeight > innerHeight * 0.85) return false;
    const shell = shellOf(video);
    return !sharesShell(video, shell) && !adShowing(shell);
  };

  const overlays = (node, { box, fits }) => {
    if (!framed && /^(fixed|sticky)$/.test(getComputedStyle(node).position)) return false;
    const rect = node.getBoundingClientRect();
    if (!rect.width || !rect.height) return true;
    const across = Math.min(rect.right, box.right) - Math.max(rect.left, box.left);
    const down = Math.min(rect.bottom, box.bottom) - Math.max(rect.top, box.top);
    if (across > OVERLAP && down > OVERLAP) return fits(rect);
    return node.matches(CONTROLS) || !!node.querySelector(CONTROLS);
  };

  const wordsOver = (node, box) => {
    if (node.children.length > 3 || !node.textContent.trim() || /^[-\d\s:./%x]+$/.test(node.textContent)) return false;
    const rect = node.getBoundingClientRect();
    if (!rect.width || rect.top < box.top + box.height * 0.55 || rect.bottom > box.bottom + OVERLAP) return false;
    const center = Math.abs((rect.left + rect.right) / 2 - (box.left + box.right) / 2);
    return center < box.width * 0.06 && getComputedStyle(node).cursor !== "pointer";
  };
  const keepCaptions = (cover, box, marked) => {
    const keep = (node) => { if (!node.hasAttribute(KEPT)) { node.setAttribute(KEPT, ""); marked.add(node); } };
    const pressed = (node) => { const near = node.closest(PRESSED); return (near && cover.contains(near)) || node.querySelector(PRESSED); };
    if (cover.matches(CAPTIONS) && !pressed(cover)) { keep(cover); return; }
    for (const node of cover.querySelectorAll(CAPTIONS)) if (!pressed(node)) keep(node);
    const all = cover.getElementsByTagName("*");
    if (all.length > MOST_TEXTS) return;
    for (const node of [cover, ...all]) if (!node.hasAttribute(KEPT) && !pressed(node) && wordsOver(node, box)) keep(node);
  };

  const cover = (video, host, dress) => {
    let marked = covered.get(video);
    if (!marked) covered.set(video, marked = new Set());
    const area = around(video);
    for (const below of levels(video)) {
      dress(below.getRootNode());
      for (const node of below.parentNode.children) {
        if (node === below || node === host || NEVER.test(node.tagName) || node.contains(host)) continue;
        if (!node.hasAttribute(COVERED)) {
          if (!overlays(node, area)) continue;
          node.setAttribute(COVERED, "");
          marked.add(node);
        }
        keepCaptions(node, area.box, marked);
      }
    }
  };
  const uncover = (video) => {
    for (const node of covered.get(video) || []) { node.removeAttribute(COVERED); node.removeAttribute(KEPT); }
    covered.delete(video);
  };

  return { CSS, canTake, cover, uncover };
})()
