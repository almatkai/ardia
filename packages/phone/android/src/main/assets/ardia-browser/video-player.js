(() => {
  const marker = Symbol.for("ardia.videoPlayers");
  if (window[marker] || typeof CSSStyleSheet !== "function") return;
  Object.defineProperty(window, marker, { value: true, configurable: false, enumerable: false, writable: false });

  const PLAYER = Symbol.for("ardia.videoPlayer");
  const POP_OUT = Symbol.for("ardia.videoPopOut");
  const CHANGED = "ardiaplayerchange";
  const FULL = "data-ardia-full";
  const COVERED = "data-ardia-covered";
  const KEPT = "data-ardia-kept";
  const CHECK_MS = 250;
  const SETTLE_MS = 800;
  const NARROWEST = 200;
  const FILLS = 0.9;
  const OVERLAP = 4;
  const MOST_TEXTS = 300;
  const LEFT_ALONE = /(^|\.)netflix\.com$/;
  const NEVER = /^(SCRIPT|STYLE|LINK|META|TEMPLATE|SOURCE|TRACK|HEAD)$/;
  const PRESSED = 'button,input,select,a[href],li,[role="button"],[role^="menu"],[role="slider"],[role="dialog"]';
  const named = (names) => names.flatMap((name) => [`[class*="${name}" i]`, `[id*="${name}" i]`]).join(",");
  const CAPTIONS = named(["caption", "subtitle", "texttrack", "text-track", "cue"]);
  const AD_PARTS = named(["skip", "ad-", "-ad", "ads", "ad_", "_ad", "vast", "ima"]);
  const AD_STATE = ".ad-showing,.ad-interrupting";
  const AD_TEXT = /skip ad|skip in \d|\badvertisement\b|\bad \d+ of \d+|^ad\b.{0,12}\d|пропустить(?!\s+(заставк|титр|интро|сери))|реклама/i;
  const CSS = `video[${FULL}]::-webkit-media-controls{display:none!important}[${COVERED}],[${COVERED}] *{visibility:hidden!important;pointer-events:none!important}[${COVERED}][${KEPT}],[${COVERED}] [${KEPT}],[${COVERED}] [${KEPT}] *{visibility:visible!important}`;

  const sheet = new CSSStyleSheet();
  sheet.replaceSync(CSS);
  const marked = new Set();
  let owned = null;
  let timer = 0;
  let place = null;
  let backUntil = 0;

  const dress = (root) => { if (root.adoptedStyleSheets && !root.adoptedStyleSheets.includes(sheet)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet]; };
  const upFrom = (node) => node.assignedSlot || node.parentElement || (node.getRootNode() instanceof ShadowRoot ? node.getRootNode().host : null);
  const isInside = (node, shown) => {
    for (let at = node; at; at = upFrom(at)) if (at === shown) return true;
    return false;
  };
  const videosIn = (root) => {
    const found = [...root.querySelectorAll("video")];
    for (const node of [root, ...root.querySelectorAll("*")]) if (node.shadowRoot) found.push(...videosIn(node.shadowRoot));
    return found;
  };
  const seen = (node) => {
    if (!node.getClientRects().length) return false;
    const byUs = node.closest(`[${COVERED}]`);
    return typeof node.checkVisibility !== "function" || node.checkVisibility({ checkOpacity: true, checkVisibilityCSS: !byUs });
  };

  const adShowing = (shown) => {
    if (shown.closest(AD_STATE) || shown.querySelector(AD_STATE)) return true;
    for (const node of shown.querySelectorAll(AD_PARTS)) {
      const text = node.textContent;
      if (text.length < 80 && AD_TEXT.test(text.trim()) && seen(node)) return true;
    }
    return false;
  };
  const inUse = (video) => !video.ended && (!video.paused || video.currentTime > 0) && video.offsetWidth >= NARROWEST && seen(video);
  const fills = (video) => {
    const box = video.getBoundingClientRect();
    return box.width >= innerWidth * FILLS || box.height >= innerHeight * FILLS;
  };
  const canTake = (video, shown, all) => {
    if (LEFT_ALONE.test(location.hostname) || video.srcObject || video.error) return false;
    if (video !== owned && (!video.readyState || !fills(video))) return false;
    return !all.some((other) => other !== video && inUse(other)) && !adShowing(shown);
  };
  const choose = (shown) => {
    if (shown instanceof HTMLVideoElement) return shown[POP_OUT] ? null : shown;
    const all = videosIn(shown);
    const order = [owned, ...all.filter((video) => !video.paused), ...all];
    return order.find((video) => video && all.includes(video) && canTake(video, shown, all)) || null;
  };

  const wordsOver = (node, box) => {
    if (node.children.length > 3 || !node.textContent.trim() || /^[-\d\s:./%x]+$/.test(node.textContent)) return false;
    const rect = node.getBoundingClientRect();
    if (!rect.width || rect.top < box.top + box.height * 0.55 || rect.bottom > box.bottom + OVERLAP) return false;
    const center = Math.abs((rect.left + rect.right) / 2 - (box.left + box.right) / 2);
    return center < box.width * 0.06 && getComputedStyle(node).cursor !== "pointer";
  };
  const keepCaptions = (cover, box) => {
    const keep = (node) => { if (!node.hasAttribute(KEPT)) { node.setAttribute(KEPT, ""); marked.add(node); } };
    const pressed = (node) => { const near = node.closest(PRESSED); return (near && cover.contains(near)) || node.querySelector(PRESSED); };
    if (cover.matches(CAPTIONS) && !pressed(cover)) { keep(cover); return; }
    for (const node of cover.querySelectorAll(CAPTIONS)) if (!pressed(node)) keep(node);
    const all = cover.getElementsByTagName("*");
    if (all.length > MOST_TEXTS) return;
    for (const node of [cover, ...all]) if (!node.hasAttribute(KEPT) && !pressed(node) && wordsOver(node, box)) keep(node);
  };
  const coverSite = (video, shown) => {
    const box = video.getBoundingClientRect();
    for (let below = video; below && below !== shown; below = upFrom(below)) {
      dress(below.getRootNode());
      for (const node of below.parentNode.children) {
        if (node === below || NEVER.test(node.tagName)) continue;
        if (!node.hasAttribute(COVERED)) { node.setAttribute(COVERED, ""); marked.add(node); }
        keepCaptions(node, box);
      }
    }
  };
  const uncoverSite = () => {
    for (const node of marked) { node.removeAttribute(COVERED); node.removeAttribute(KEPT); }
    marked.clear();
  };

  const setOwned = (video) => {
    if (owned === video) return;
    if (owned) {
      owned.removeAttribute(FULL);
      owned[PLAYER] = false;
      uncoverSite();
    }
    owned = video;
    if (owned) {
      dress(owned.getRootNode());
      owned.setAttribute(FULL, "");
      owned[PLAYER] = true;
    }
    document.dispatchEvent(new CustomEvent(CHANGED, { detail: owned }));
  };
  const check = () => {
    const shown = document.fullscreenElement;
    if (!shown) {
      clearInterval(timer);
      timer = 0;
      setOwned(null);
      return;
    }
    if (!timer) timer = setInterval(check, CHECK_MS);
    setOwned(choose(shown));
    if (owned && owned !== shown && isInside(owned, shown)) coverSite(owned, shown);
  };

  const goBack = () => { if (place && performance.now() < backUntil && Math.abs(scrollY - place.top) > 1) window.scrollTo({ ...place, behavior: "instant" }); };
  const turned = () => {
    check();
    if (document.fullscreenElement) return;
    backUntil = performance.now() + SETTLE_MS;
    goBack();
  };

  document.addEventListener("fullscreenchange", turned, true);
  document.addEventListener("scroll", () => {
    if (performance.now() < backUntil) goBack();
    else if (!document.fullscreenElement) place = { left: scrollX, top: scrollY };
  }, { capture: true, passive: true });
  window.addEventListener("resize", goBack, { passive: true });
  window.addEventListener("pointerdown", () => { backUntil = 0; }, { capture: true, passive: true });
  window.addEventListener("playing", () => { if (document.fullscreenElement) check(); }, true);
})();
