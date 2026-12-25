(function (want) {
  "use strict";
  const MOST_BUTTONS = 200;
  const MOST_LABEL = 80;
  const all = (selector, root = document) => Array.from(root.querySelectorAll(selector)).slice(0, MOST_BUTTONS);
  const shown = (el) => el.getClientRects().length > 0;
  const first = (...selectors) => {
    let hidden = null;
    for (const selector of selectors)
      for (const el of all(selector)) {
        if (shown(el)) return el;
        hidden ??= el;
      }
    return hidden;
  };
  const flag = (el, name) => ({ true: true, false: false })[el.getAttribute(name)] ?? null;
  const pressed = (el) => flag(el, "aria-pressed") ?? flag(el, "aria-checked");
  const toggle = (el) => el && { el, liked: pressed(el) };
  const classed = (el, name) => el && { el, liked: el.classList.contains(name) };
  const iconOf = (el) => {
    const use = el.querySelector("svg use");
    return (use && (use.getAttribute("href") || use.getAttribute("xlink:href"))) || "";
  };
  const labelOf = (el) => {
    const text = el.getAttribute("aria-label") || el.getAttribute("title") || el.textContent || "";
    return text.length > MOST_LABEL ? "" : text.trim();
  };

  const LIKED_ICON = /(^|[#_-])liked([_-]|$)/i;
  const LIKE_ICON = /(^|[#_-])liked?([_-]|$)/i;
  const YANDEX_LABEL = /^(нравится|like)$/i;
  const REMOVE_LABEL =
    /^(unlike|undo like|liked|remove (like|from (my |your )?(music|library|likes|favou?rites))|(удалить|убрать) (из (моей музыки|моих аудиозаписей|избранного|библиотеки)|лайк|аудиозапись)|добавлено( в мою музыку)?)$/i;
  const ADD_LABEL =
    /^(like|favou?rite|add to (my |your )?(music|library|likes|favou?rites)|нравится|(добавить )?(в|к) (мою музыку|мои аудиозаписи|моим аудиозаписям|избранное|библиотеку)|добавить( аудиозапись)?)$/i;

  const labelled = (root) => {
    if (!root) return null;
    for (const el of all("button, [role='button'], music-button", root)) {
      const label = labelOf(el);
      if (REMOVE_LABEL.test(label)) return { el, liked: true };
      if (ADD_LABEL.test(label)) return { el, liked: pressed(el) ?? false };
    }
    return null;
  };

  const youtube = () =>
    toggle(
      location.pathname.startsWith("/shorts/")
        ? first("ytd-reel-video-renderer[is-active] like-button-view-model button", "ytd-shorts like-button-view-model button", "ytd-reel-video-renderer[is-active] #like-button button")
        : first("ytd-watch-metadata like-button-view-model button"),
    );

  const youtubeMusic = () =>
    toggle(first("ytmusic-player-bar like-button-view-model button", "ytmusic-player-bar ytmusic-like-button-renderer #button-shape-like button"));

  const yandex = () => {
    const buttons = all("section[class*='PlayerBar_root'] button, [class*='PlayerBarDesktop'] button, [class*='PlayerBarMobile'] button, [class*='FullscreenPlayer'] button");
    const el = buttons.find((b) => LIKE_ICON.test(iconOf(b))) || buttons.find((b) => YANDEX_LABEL.test(labelOf(b)));
    return el ? { el, liked: pressed(el) ?? LIKED_ICON.test(iconOf(el)) } : null;
  };

  const deezer = () => {
    for (const icon of all(".track-actions svg[data-testid^='Heart']")) {
      const el = icon.closest("button");
      if (el) return { el, liked: icon.getAttribute("data-testid") === "HeartIcon" };
    }
    return null;
  };

  const HEART_FILLED = "M12 21.35l";
  const HEART_OUTLINE = "M16.5 3c";
  const navidrome = () => {
    for (const el of all(".react-jinke-music-player-main .player-content button")) {
      const shape = el.querySelector("path")?.getAttribute("d") || "";
      if (shape.startsWith(HEART_FILLED)) return { el, liked: true };
      if (shape.startsWith(HEART_OUTLINE)) return { el, liked: false };
    }
    return null;
  };

  const jellyfin = () => {
    const el = first(".nowPlayingBarUserDataButtons > button[data-isfavorite]");
    return el && { el, liked: flag(el, "data-isfavorite") };
  };

  const bandcamp = () => {
    const item = document.querySelector("#collect-item");
    if (!item || item.classList.contains("purchased")) return null;
    const liked = item.classList.contains("wishlisted");
    const el = item.querySelector(liked ? "#wishlisted-msg .action a" : "#wishlist-msg a");
    return el && { el, liked };
  };

  const FAVOURITE = "button[data-testid='favorite-button']";
  const apple = () => classed(first(`.favorite-badge ${FAVOURITE}`, `[slot='lcd'] ${FAVOURITE}`, `[data-testid='now-playing-item'] ${FAVOURITE}`), "is-favorited");

  const on = (pattern) => pattern.test(location.hostname);
  const has = (selector) => !!document.querySelector(selector);
  const sites = [
    [() => on(/^music\.youtube\.com$/), youtubeMusic],
    [() => on(/(^|\.)youtube\.com$/), youtube],
    [() => on(/^music\.yandex\.[a-z.]{2,6}$/), yandex],
    [() => on(/^open\.spotify\.com$/), () => toggle(first("[data-testid='now-playing-bar'] button[data-testid='add-button']"))],
    [() => on(/(^|\.)soundcloud\.com$/), () => classed(first(".playbackSoundBadge__like", ".playControls .sc-button-like"), "sc-button-selected")],
    [() => on(/(^|\.)deezer\.com$/), deezer],
    [() => on(/(^|\.)tidal\.com$/), () => toggle(first("#footerPlayer button[data-test='footer-favorite-button']", "#footerPlayer .favorite-button"))],
    [() => on(/(^|\.)pandora\.com$/), () => toggle(first(".ThumbsUpButton"))],
    [() => on(/(^|\.)music\.apple\.com$/), apple],
    [() => on(/(^|\.)vk\.(com|ru)$/), () => labelled(first(".audio_page_player", ".top_audio_player", "[class*='AudioPlayer']"))],
    [() => on(/^music\.amazon\.[a-z.]{2,6}$/), () => labelled(first("#transport"))],
    [() => has("#collect-item") || has("#collect-item-placeholder"), bandcamp],
    [() => has(".nowPlayingBarUserDataButtons"), jellyfin],
    [() => has(".react-jinke-music-player-main"), navidrome],
  ];

  const site = sites.find(([matches]) => matches());
  if (!site) return null;
  const found = site[1]();
  if (!found || found.liked === null || found.el.disabled) return { liked: null };
  if (typeof want === "boolean" && want !== found.liked) found.el.click();
  return { liked: found.liked };
})
