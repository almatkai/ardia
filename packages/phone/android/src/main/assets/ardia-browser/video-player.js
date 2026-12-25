(() => {
  const marker = Symbol.for("ardia.videoPlayers");
  if (window[marker] || typeof CSSStyleSheet !== "function" || typeof WeakRef !== "function") return;
  Object.defineProperty(window, marker, { value: true, configurable: false, enumerable: false, writable: false });

  const OWNED = Symbol.for("ardia.videoOwned");
  const PLAYER = Symbol.for("ardia.videoPlayer");
  const POP_OUT = Symbol.for("ardia.videoPopOut");
  const HOST = "ardia-video-player";
  const DRESSED = "data-ardia-player";
  const FULL = "data-ardia-full";
  const SKIP = Number("__ARDIA_SKIP_SECONDS__") || 10;
  const SHOWN_MS = 3000;
  const TWICE_MS = 300;
  const BURST_MS = 700;
  const HOLD_MS = 450;
  const SETTLE_MS = 150;
  const RELOAD_MS = 1500;
  const FAST = 2;
  const NARROWEST = 150;
  const SHORTEST = 84;
  const COMPACT_WIDTH = 260;
  const MOST_RETURNS = 5;
  const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];
  const SVG = "http://www.w3.org/2000/svg";

  const ICONS = {
    play: "M8 5.1v13.8a.9.9 0 0 0 1.4.75l10.7-6.9a.9.9 0 0 0 0-1.5L9.4 4.35A.9.9 0 0 0 8 5.1z",
    pause: "M6.5 4.5h3.2c.5 0 .8.3.8.8v13.4c0 .5-.3.8-.8.8H6.5c-.5 0-.8-.3-.8-.8V5.3c0-.5.3-.8.8-.8zM14.3 4.5h3.2c.5 0 .8.3.8.8v13.4c0 .5-.3.8-.8.8h-3.2c-.5 0-.8-.3-.8-.8V5.3c0-.5.3-.8.8-.8z",
    replay: "M12 5V1.6L6.8 6.4 12 11.2V7.4a5.8 5.8 0 1 1-5.8 5.8H3.8A8.2 8.2 0 1 0 12 5z",
    back: "M12 5V1.6L6.8 6.4 12 11.2V7.4a5.8 5.8 0 1 1-5.8 5.8H3.8A8.2 8.2 0 1 0 12 5z",
    forward: "M12 5V1.6l5.2 4.8L12 11.2V7.4a5.8 5.8 0 1 0 5.8 5.8h2.4A8.2 8.2 0 1 1 12 5z",
    enter: "M4 4h6v2H6v4H4zM14 4h6v6h-2V6h-4zM4 14h2v4h4v2H4zM18 14h2v6h-6v-2h4z",
    captions: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm0 2v12h14V6zm2 4.2c0-.7.5-1.2 1.2-1.2h1.6c.7 0 1.2.5 1.2 1.2v.6H9.6v-.4H8.4v3.2h1.2v-.4H11v.6c0 .7-.5 1.2-1.2 1.2H8.2c-.7 0-1.2-.5-1.2-1.2zm6 0c0-.7.5-1.2 1.2-1.2h1.6c.7 0 1.2.5 1.2 1.2v.6h-1.4v-.4h-1.2v3.2h1.2v-.4H17v.6c0 .7-.5 1.2-1.2 1.2h-1.6c-.7 0-1.2-.5-1.2-1.2z",
    gear: "M10.3 2h3.4l.5 2.7c.6.2 1.2.6 1.7 1l2.6-.9 1.7 3-2.1 1.7a7.6 7.6 0 0 1 0 2l2.1 1.8-1.7 2.9-2.6-.9c-.5.5-1.1.8-1.7 1l-.5 2.7h-3.4l-.5-2.7c-.6-.2-1.2-.5-1.7-1l-2.6.9-1.7-2.9 2.1-1.8a7.6 7.6 0 0 1 0-2L3.8 7.8l1.7-3 2.6.9c.5-.4 1.1-.8 1.7-1zM12 7.8a2.7 2.7 0 1 0 0 5.4 2.7 2.7 0 0 0 0-5.4z",
    pip: "M4 5h16a1.5 1.5 0 0 1 1.5 1.5v11A1.5 1.5 0 0 1 20 19H4a1.5 1.5 0 0 1-1.5-1.5v-11A1.5 1.5 0 0 1 4 5zm.5 2v10h15V7zm7.5 4.5h6V16h-6z",
    speed: "M12 4a9 9 0 0 1 7.8 13.5l-1.7-1A7 7 0 1 0 5.900 16.500l-1.7 1A9 9 0 0 1 12 4zm4.600 4.600-3.100 5.600a1.700 1.700 0 1 1-2.300-2.300z",
    loop: "M7 7h10v3l4-4-4-4v3H5v6h2zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2z",
    sound: "M4 9v6h4l5 5V4L8 9zm11.500 3a4 4 0 0 0-2-3.500v7a4 4 0 0 0 2-3.500zm-2-8.200v2.100a6.300 6.300 0 0 1 0 12.200v2.100a8.300 8.300 0 0 0 0-16.400z",
    silent: "M4 9v6h4l5 5V4L8 9zm16.500.900L19.100 8.500 17 10.600l-2.100-2.100-1.400 1.400 2.100 2.100-2.100 2.100 1.400 1.400 2.100-2.100 2.100 2.100 1.400-1.400-2.100-2.100z",
    site: "M4 6h9.200a3 3 0 0 1 5.600 0H20v2h-1.200a3 3 0 0 1-5.600 0H4zm0 10h1.200a3 3 0 0 1 5.600 0H20v2h-9.200a3 3 0 0 1-5.600 0H4z",
    check: "M9.500 16.200 5.300 12l-1.400 1.400 5.600 5.600L20.500 8l-1.400-1.400z",
    left: "M15.400 7.400 14 6l-6 6 6 6 1.400-1.400L10.800 12z",
    right: "M8.600 16.600 10 18l6-6-6-6-1.400 1.400 4.600 4.600z",
    chevrons: "M4 6v12l6-6zM10 6v12l6-6zM16 6v12l6-6z",
  };

  const PLAYER_CSS = "__ARDIA_PLAYER_CSS__";
  const sites = __ARDIA_SITE_PLAYERS__;
  const PAGE_CSS = `video[${DRESSED}]::-webkit-media-controls,video[${FULL}]:fullscreen::-webkit-media-controls{display:none!important}${sites.CSS}`;

  const sheetOf = (css) => { const sheet = new CSSStyleSheet(); sheet.replaceSync(css); return sheet; };
  const playerSheet = sheetOf(PLAYER_CSS);
  const pageSheet = sheetOf(PAGE_CSS);
  const players = new Map();
  const dress = (root) => { if (root.adoptedStyleSheets && !root.adoptedStyleSheets.includes(pageSheet)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, pageSheet]; };
  let scanTimer = 0;

  const isVideo = (node) => node instanceof HTMLVideoElement;
  const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
  const lengthOf = (video) => (Number.isFinite(video.duration) && video.duration > 0 ? video.duration : 0);
  const timeText = (seconds) => {
    const whole = Math.max(0, Math.floor(seconds || 0));
    const hours = Math.floor(whole / 3600);
    const minutes = Math.floor((whole % 3600) / 60);
    const rest = String(whole % 60).padStart(2, "0");
    return hours ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}` : `${minutes}:${rest}`;
  };
  const speedText = (rate) => (rate === 1 ? "Normal" : `${rate}x`);

  const icon = (name) => {
    const svg = document.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    for (const part of name === "chevrons" ? ICONS.chevrons.split(/(?<=z)/) : [ICONS[name]]) {
      const path = document.createElementNS(SVG, "path");
      path.setAttribute("d", part);
      svg.appendChild(path);
    }
    return svg;
  };
  const box = (name, ...children) => {
    const node = document.createElement("div");
    node.className = name;
    node.append(...children);
    return node;
  };
  const button = (name, label, glyph, action) => {
    const node = document.createElement("button");
    node.type = "button";
    node.className = name;
    node.setAttribute("aria-label", label);
    if (glyph) node.appendChild(icon(glyph));
    node.addEventListener("click", (event) => { event.preventDefault(); event.stopPropagation(); action(event); });
    return node;
  };
  const relabel = (node, label, glyph) => {
    if (node.getAttribute("aria-label") === label) return;
    node.setAttribute("aria-label", label);
    node.querySelector("svg").replaceWith(icon(glyph));
  };
  const quietly = (run) => { try { const result = run(); if (result && typeof result.catch === "function") result.catch(() => {}); } catch (_) {} };

  const enterFull = (video, poppingOut) => {
    if (video.paused) quietly(() => video.play());
    try { video[PLAYER] = !poppingOut; video[POP_OUT] = poppingOut; } catch (_) {}
    if (!poppingOut) video.setAttribute(FULL, "");
    quietly(() => video.requestFullscreen());
  };

  class Player {
    constructor(video) {
      this.video = video;
      this.returns = 0;
      this.shownAt = 0;
      this.tapAt = 0;
      this.tapSide = 0;
      this.burst = 0;
      this.burstUntil = 0;
      this.scrubbing = null;
      this.emptiedAt = -Infinity;
      this.build();
      this.listen();
      video[OWNED] = true;
    }

    build() {
      this.host = document.createElement(HOST);
      const root = this.host.attachShadow({ mode: "closed" });
      root.adoptedStyleSheets = [playerSheet];
      this.captions = button("captions", "Captions", "captions", () => this.toggleCaptions());
      this.pip = button("pip", "Picture in Picture", "pip", () => { this.hide(); enterFull(this.video, true); });
      this.gear = button("gear", "Settings", "gear", () => this.openMenu());
      this.toggle = button("toggle", "Play", "play", () => this.playOrPause());
      const step = (label, glyph, direction) => {
        const node = button("step", label, glyph, () => { this.skip(direction * SKIP); this.show(); });
        const count = document.createElement("small");
        count.textContent = String(SKIP);
        node.appendChild(count);
        return node;
      };
      this.time = box("time");
      this.full = button("full", "Full screen", "enter", () => { this.hide(); enterFull(this.video, false); });
      this.held = box("held");
      this.done = box("done");
      this.thumb = box("thumb");
      this.tip = box("tip");
      this.bar = box("bar", box("rail"), this.held, this.done, this.thumb, this.tip);
      this.bar.tabIndex = 0;
      this.bar.setAttribute("role", "slider");
      this.bar.setAttribute("aria-label", "Video position");
      this.line = box("line");
      this.left = box("burst left", icon("chevrons"), document.createElement("span"));
      this.right = box("burst right", icon("chevrons"), document.createElement("span"));
      this.unmute = button("unmute", "Unmute", "silent", () => { this.video.muted = false; if (this.video.volume === 0) this.video.volume = 1; this.refresh(); });
      const unmuteText = document.createElement("span");
      unmuteText.textContent = "Tap to unmute";
      this.unmute.appendChild(unmuteText);
      const named = (node, text) => { const span = document.createElement("span"); span.textContent = text; node.appendChild(span); return node; };
      this.site = box("start", named(button("site-menu", "Site controls", "site", () => this.openSite()), "Site controls"));
      const back = named(button("back", "Back to player", "left", () => this.closeSite()), "Back to player");
      const pill = box("pill", `${FAST}x`, icon("chevrons"));
      pill.setAttribute("aria-hidden", "true");
      this.menu = document.createElement("dialog");
      this.menu.setAttribute("aria-label", "Video settings");
      const chrome = box("chrome",
        this.site,
        box("top", this.captions, this.pip, this.gear),
        box("middle", step(`Back ${SKIP} seconds`, "back", -1), this.toggle, step(`Forward ${SKIP} seconds`, "forward", 1)),
        box("bottom", this.time, box("gap"), this.full),
        this.bar);
      this.player = box("player", box("shade"), this.left, this.right, box("lane"), this.line, box("spin"), chrome, this.unmute, pill, back);
      root.append(this.player, this.menu);
    }

    listen() {
      const { video, player, bar, menu } = this;
      this.stop = new AbortController();
      const signal = this.stop.signal;
      const on = (target, names, handler, options = {}) => names.split(" ").forEach((name) => target.addEventListener(name, handler, { signal, ...options }));
      on(video, "play playing pause ended seeking seeked waiting canplay loadedmetadata durationchange volumechange ratechange emptied error progress resize", () => this.refresh());
      on(video, "timeupdate", () => { this.place(); this.refresh(); });
      on(video, "play", () => this.show());
      on(video, "loadstart emptied", () => { this.begun = false; this.emptiedAt = performance.now(); setTimeout(scanSoon, RELOAD_MS); });
      on(video, "playing", () => { if (this.inSite && performance.now() - this.emptiedAt < RELOAD_MS * 10) this.closeSite(); });
      on(player, "pointerdown pointerup pointermove touchstart touchmove touchend mousedown mouseup", (event) => { if (this.taken) event.stopPropagation(); }, { passive: true });
      on(player, "click", (event) => { event.preventDefault(); event.stopPropagation(); if (this.heldFast) { this.heldFast = false; return; } this.tapped(event.clientX, event.timeStamp); });
      on(player, "dblclick contextmenu", (event) => { event.preventDefault(); event.stopPropagation(); });
      on(player, "pointerdown", (event) => this.pressed(event));
      on(player, "pointerup pointercancel pointerleave", () => this.released());
      on(bar, "click", (event) => { event.preventDefault(); event.stopPropagation(); });
      on(bar, "touchstart touchmove", (event) => event.stopPropagation(), { passive: true });
      on(bar, "pointerdown", (event) => { event.stopPropagation(); if (!lengthOf(video)) return; quietly(() => bar.setPointerCapture(event.pointerId)); this.scrubTo(event.clientX); });
      on(bar, "pointermove", (event) => { if (this.scrubbing !== null) this.scrubTo(event.clientX); });
      on(bar, "pointerup pointercancel", (event) => { event.stopPropagation(); this.scrubDone(event.type === "pointerup"); });
      on(bar, "keydown", (event) => {
        const direction = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
        if (!direction) return;
        event.preventDefault();
        event.stopPropagation();
        this.skip(direction * 5);
        this.show();
      });
      on(menu, "click", (event) => { event.stopPropagation(); if (event.target === menu) this.closeMenu(); });
      on(menu, "close", () => this.show());
      this.sizes = new ResizeObserver(() => this.place());
      this.sizes.observe(video);
      if (video.textTracks) on(video.textTracks, "addtrack removetrack change", () => this.refresh());
    }

    get cover() { return !this.begun && this.video.paused && this.video.currentTime === 0 && !this.video.autoplay; }

    get taken() { return !this.video.hasAttribute("controls"); }

    get stays() { return !this.taken || this.inSite || performance.now() - this.emptiedAt < RELOAD_MS || sites.canTake(this.video); }

    openSite() {
      this.inSite = true;
      this.resumes = !this.video.paused;
      this.video.pause();
      sites.uncover(this.video);
      this.video[OWNED] = false;
      this.player.classList.add("site");
    }

    closeSite() {
      this.inSite = false;
      this.video[OWNED] = true;
      this.player.classList.remove("site");
      if (this.resumes) quietly(() => this.video.play());
      scan();
      this.show();
    }

    attach() {
      const { video, host } = this;
      dress(video.getRootNode());
      if (host.parentNode !== video.parentNode) {
        if (this.returns > MOST_RETURNS) return false;
        this.returns += 1;
        video.after(host);
      }
      this.site.style.display = this.taken ? "" : "none";
      if (!this.taken) sites.uncover(video);
      else if (!this.inSite) sites.cover(video, host, dress);
      return this.place();
    }

    place() {
      const { video, host } = this;
      if (!host.isConnected || !video.isConnected || document.fullscreenElement === video) return true;
      const width = video.offsetWidth;
      const height = video.offsetHeight;
      const fits = width >= NARROWEST && height >= SHORTEST;
      const look = getComputedStyle(video);
      const visible = fits && look.visibility !== "hidden" && look.display !== "none";
      if (visible !== video.hasAttribute(DRESSED)) video.toggleAttribute(DRESSED, visible);
      const key = `${visible} ${width} ${height} ${look.zIndex} ${look.borderRadius} ${look.opacity}`;
      if (key !== this.placedKey) {
        this.placedKey = key;
        this.left0 = this.left0 || 0;
        this.top0 = this.top0 || 0;
        const style = { all: "initial", display: visible ? "block" : "none", position: "absolute", width: `${width}px`, height: `${height}px`, margin: "0", "z-index": look.zIndex === "auto" ? "0" : look.zIndex, "border-radius": look.borderRadius, opacity: look.opacity, left: `${this.left0}px`, top: `${this.top0}px`, right: "auto", bottom: "auto", "background-image": "none" };
        for (const [name, value] of Object.entries(style)) host.style.setProperty(name, value);
        this.player.classList.toggle("small", width < COMPACT_WIDTH);
      }
      if (!visible) return true;
      const wanted = video.getBoundingClientRect();
      const now = host.getBoundingClientRect();
      const scale = now.width > 0 && width > 0 ? now.width / width : 1;
      const right = (wanted.left - now.left) / scale;
      const down = (wanted.top - now.top) / scale;
      if (Math.abs(right) < 0.5 && Math.abs(down) < 0.5) return true;
      this.left0 += right;
      this.top0 += down;
      host.style.setProperty("left", `${this.left0}px`);
      host.style.setProperty("top", `${this.top0}px`);
      return true;
    }

    refresh() {
      const { video, player } = this;
      if (!video.paused || video.currentTime > 0) this.begun = true;
      const cover = this.cover;
      const length = lengthOf(video);
      const live = video.readyState > 0 && !length;
      const waiting = !video.paused && !video.ended && (video.seeking || video.readyState < 3);
      clearTimeout(this.waitTimer);
      if (waiting) this.waitTimer = setTimeout(() => player.classList.add("wait"), SETTLE_MS * 2);
      else player.classList.remove("wait");
      player.classList.toggle("cover", cover);
      player.classList.toggle("live", live);
      player.classList.toggle("hush", video.muted && !video.paused && !cover);
      if (cover || video.ended) player.classList.add("on");
      if (video.ended) relabel(this.toggle, "Replay", "replay");
      else if (video.paused) relabel(this.toggle, "Play", "play");
      else relabel(this.toggle, "Pause", "pause");
      const tracks = this.tracks();
      this.captions.style.display = tracks.length ? "" : "none";
      this.captions.style.opacity = tracks.some((track) => track.mode === "showing") ? "1" : ".6";
      this.full.style.display = document.fullscreenEnabled && !video.controlsList.contains("nofullscreen") ? "" : "none";
      this.pip.style.display = document.fullscreenEnabled && !video.disablePictureInPicture ? "" : "none";
      this.drawTime();
    }

    drawTime() {
      const { video } = this;
      const length = lengthOf(video);
      const at = this.scrubbing === null ? video.currentTime : this.scrubbing;
      const share = length ? clamp(at / length, 0, 1) * 100 : 0;
      this.line.style.width = this.done.style.width = `${share}%`;
      this.thumb.style.left = this.tip.style.left = `${share}%`;
      let loaded = 0;
      for (let index = 0; index < video.buffered.length; index += 1) if (video.buffered.start(index) <= at + 1) loaded = Math.max(loaded, video.buffered.end(index));
      this.held.style.width = `${length ? clamp(loaded / length, 0, 1) * 100 : 0}%`;
      const text = this.cover ? (length ? timeText(length) : "") : length ? `${timeText(at)} / ${timeText(length)}` : "LIVE";
      if (this.timeShown !== text) {
        this.timeShown = text;
        this.time.style.display = text ? "" : "none";
        const [now, all] = text.split(" / ");
        this.time.textContent = now;
        if (all) { const rest = document.createElement("i"); rest.textContent = ` / ${all}`; this.time.appendChild(rest); }
        this.tip.textContent = timeText(at);
        this.bar.setAttribute("aria-valuemin", "0");
        this.bar.setAttribute("aria-valuemax", String(Math.round(length)));
        this.bar.setAttribute("aria-valuenow", String(Math.round(at)));
        this.bar.setAttribute("aria-valuetext", `${timeText(at)} of ${timeText(length)}`);
      }
    }

    show() {
      this.place();
      this.refresh();
      this.player.classList.add("on");
      clearTimeout(this.hideTimer);
      this.hideTimer = setTimeout(() => { if (!this.video.paused && this.scrubbing === null && !this.menu.open) this.hide(); }, SHOWN_MS);
    }

    hide() {
      clearTimeout(this.hideTimer);
      if (!this.cover && !this.video.ended) this.player.classList.remove("on");
    }

    playOrPause() {
      const { video } = this;
      if (video.paused || video.ended) quietly(() => video.play());
      else video.pause();
      this.show();
    }

    skip(seconds) {
      const length = lengthOf(this.video);
      const target = Math.max(0, this.video.currentTime + seconds);
      this.video.currentTime = length ? Math.min(length, target) : target;
      this.refresh();
    }

    sideOf(x) {
      const rect = this.player.getBoundingClientRect();
      const share = (x - rect.left) / (rect.width || 1);
      return share < 0.36 ? -1 : share > 0.64 ? 1 : 0;
    }

    tapped(x, now) {
      if (this.cover) { this.playOrPause(); return; }
      const side = lengthOf(this.video) ? this.sideOf(x) : 0;
      if (side && now < this.burstUntil && side === this.tapSide) { this.leap(side); return; }
      if (side && side === this.tapSide && now - this.tapAt < TWICE_MS) {
        clearTimeout(this.tapTimer);
        this.burst = 0;
        this.leap(side);
        return;
      }
      this.tapAt = now;
      this.tapSide = side;
      this.burstUntil = 0;
      clearTimeout(this.tapTimer);
      const act = () => (this.player.classList.contains("on") ? this.hide() : this.show());
      if (side) this.tapTimer = setTimeout(act, TWICE_MS);
      else act();
    }

    leap(side) {
      this.burst += SKIP;
      this.burstUntil = performance.now() + BURST_MS;
      this.hide();
      this.skip(side * SKIP);
      const shown = side < 0 ? this.left : this.right;
      (side < 0 ? this.right : this.left).classList.remove("go");
      shown.lastChild.textContent = `${this.burst} seconds`;
      shown.classList.add("go");
      clearTimeout(this.burstTimer);
      this.burstTimer = setTimeout(() => { shown.classList.remove("go"); this.burst = 0; }, BURST_MS);
    }

    pressed(event) {
      this.heldFast = false;
      clearTimeout(this.holdTimer);
      if (!event.isPrimary || event.button > 0 || this.video.paused || event.composedPath().some((node) => node instanceof HTMLButtonElement)) return;
      this.holdTimer = setTimeout(() => {
        this.heldFast = true;
        this.rateBefore = this.video.playbackRate;
        this.video.playbackRate = FAST;
        this.hide();
        this.player.classList.add("fast");
      }, HOLD_MS);
    }

    released() {
      clearTimeout(this.holdTimer);
      if (this.rateBefore === undefined) return;
      this.video.playbackRate = this.rateBefore;
      this.rateBefore = undefined;
      this.player.classList.remove("fast");
      setTimeout(() => { this.heldFast = false; }, SETTLE_MS * 2);
    }

    scrubTo(x) {
      const rect = this.bar.getBoundingClientRect();
      this.scrubbing = clamp((x - rect.left) / (rect.width || 1), 0, 1) * lengthOf(this.video);
      this.player.classList.add("on", "scrub");
      this.drawTime();
      const now = performance.now();
      const { buffered } = this.video;
      let ready = false;
      for (let index = 0; index < buffered.length; index += 1) if (buffered.start(index) <= this.scrubbing && buffered.end(index) >= this.scrubbing) ready = true;
      if (!ready || now - (this.previewAt || 0) < SETTLE_MS || this.video.seeking) return;
      this.previewAt = now;
      this.video.currentTime = this.scrubbing;
    }

    scrubDone(committed) {
      if (this.scrubbing === null) return;
      if (committed) this.video.currentTime = this.scrubbing;
      this.scrubbing = null;
      this.player.classList.remove("scrub");
      this.show();
    }

    tracks() {
      return [...(this.video.textTracks || [])].filter((track) => track.kind === "subtitles" || track.kind === "captions");
    }

    pickTrack(chosen) {
      for (const track of this.tracks()) track.mode = track === chosen ? "showing" : "disabled";
      if (chosen) this.lastTrack = chosen;
      this.refresh();
    }

    toggleCaptions() {
      const tracks = this.tracks();
      const showing = tracks.find((track) => track.mode === "showing");
      const language = (navigator.language || "").slice(0, 2);
      this.pickTrack(showing ? null : tracks.includes(this.lastTrack) ? this.lastTrack : tracks.find((track) => track.language.startsWith(language)) || tracks[0]);
      this.show();
    }

    row(label, glyph, value, action, extra = "") {
      const node = button(`row ${extra}`, value ? `${label}, ${value}` : label, glyph, action);
      if (!glyph) node.appendChild(box("blank"));
      const text = document.createElement("span");
      text.textContent = label;
      node.appendChild(text);
      if (value) { const now = document.createElement("em"); now.textContent = value; node.appendChild(now); }
      return node;
    }

    openMenu() {
      const { video } = this;
      const tracks = this.tracks();
      const showing = tracks.find((track) => track.mode === "showing");
      const done = (change) => () => { change(); this.closeMenu(); this.refresh(); };
      const rows = [this.row("Playback speed", "speed", speedText(video.playbackRate), () => this.openChoices("Playback speed", SPEEDS.map((rate) => [speedText(rate), video.playbackRate === rate, () => { video.playbackRate = rate; }])))];
      if (tracks.length) rows.push(this.row("Captions", "captions", showing ? showing.label || showing.language || "On" : "Off", () => this.openChoices("Captions", [["Off", !showing, () => this.pickTrack(null)], ...tracks.map((track, index) => [track.label || track.language || `Track ${index + 1}`, track === showing, () => this.pickTrack(track)])])));
      if (lengthOf(video)) rows.push(this.row("Loop video", "loop", video.loop ? "On" : "Off", done(() => { video.loop = !video.loop; })));
      rows.push(this.row(video.muted ? "Unmute" : "Mute", video.muted ? "silent" : "sound", "", done(() => { video.muted = !video.muted; })));
      this.menu.replaceChildren(...rows);
      if (!this.menu.open) quietly(() => this.menu.showModal());
    }

    openChoices(title, choices) {
      const back = this.row(title, "left", "", () => this.openMenu(), "title");
      this.menu.replaceChildren(back, ...choices.map(([label, chosen, pick]) => {
        const node = this.row(label, chosen ? "check" : null, "", () => { pick(); this.closeMenu(); this.refresh(); });
        node.setAttribute("aria-pressed", String(chosen));
        return node;
      }));
    }

    closeMenu() { if (this.menu.open) this.menu.close(); }

    remove() {
      this.stop.abort();
      this.sizes.disconnect();
      [this.hideTimer, this.tapTimer, this.holdTimer, this.burstTimer, this.waitTimer].forEach(clearTimeout);
      this.released();
      this.closeMenu();
      sites.uncover(this.video);
      this.host.remove();
      this.video.removeAttribute(DRESSED);
      this.video[OWNED] = false;
    }
  }

  const adopt = (video) => {
    if (!isVideo(video) || !video.isConnected || !video.parentNode) return;
    let player = players.get(video);
    if (!player && !video.hasAttribute("controls") && !sites.canTake(video)) return;
    if (!player) {
      player = new Player(video);
      players.set(video, player);
    }
    if (player.attach()) player.refresh();
    else drop(video, player);
  };
  const drop = (video, player) => {
    player.remove();
    players.delete(video);
  };
  const scan = () => {
    scanTimer = 0;
    for (const [video, player] of players) if (!video.isConnected || !player.stays) drop(video, player);
    if (document.readyState !== "complete") return;
    for (const video of new Set([...document.getElementsByTagName("video"), ...players.keys()])) adopt(video);
  };
  const scanSoon = () => { if (!scanTimer) scanTimer = setTimeout(scan, SETTLE_MS * 2); };
  const videoIn = (event) => (isVideo(event.target) ? event.target : (event.composedPath ? event.composedPath() : []).find(isVideo));
  const placeAll = () => { for (const player of players.values()) player.place(); };

  new MutationObserver(() => { if (players.size || document.getElementsByTagName("video").length) scanSoon(); })
    .observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["controls"] });
  window.addEventListener("load", scanSoon);
  window.addEventListener("pageshow", scanSoon);
  window.addEventListener("resize", placeAll, { passive: true });
  window.addEventListener("play", (event) => adopt(event.target), true);
  window.addEventListener("playing", scanSoon, true);
  const watched = new WeakSet();
  const watch = (root) => {
    if (watched.has(root)) return;
    watched.add(root);
    for (const name of ["play", "playing"]) root.addEventListener(name, (event) => adopt(event.target), true);
    for (const video of root.querySelectorAll("video")) adopt(video);
  };
  window.addEventListener("pointerdown", (event) => {
    const video = videoIn(event);
    if (video) adopt(video);
    for (const node of event.composedPath()) if (node instanceof ShadowRoot) watch(node);
  }, { capture: true, passive: true });
  window.addEventListener("scroll", (event) => { if (event.target !== document) placeAll(); }, { capture: true, passive: true });

  const claimFull = () => {
    const video = document.fullscreenElement;
    if (isVideo(video) && !video[PLAYER] && !video[POP_OUT] && !video.paused) {
      try { video[PLAYER] = true; } catch (_) {}
      video.setAttribute(FULL, "");
    }
  };
  document.addEventListener("fullscreenchange", () => {
    claimFull();
    if (document.fullscreenElement) return;
    for (const video of document.querySelectorAll(`video[${FULL}]`)) {
      video.removeAttribute(FULL);
      try { video[PLAYER] = false; } catch (_) {}
    }
    for (const player of players.values()) { player.video[POP_OUT] = false; player.place(); player.show(); }
  }, true);
  window.addEventListener("playing", claimFull, true);
})();
