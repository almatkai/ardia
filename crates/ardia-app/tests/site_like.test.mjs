import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const source = readFileSync(process.env.SITE_LIKE_PATH || new URL("../src/media/site_like.js", import.meta.url), "utf8");

class Node {
  constructor(attributes = {}, { classes = [], text = "", hidden = false, disabled = false, inside = {}, closest = null, onClick } = {}) {
    this.attributes = attributes;
    this.classes = classes;
    this.textContent = text;
    this.hidden = hidden;
    this.disabled = disabled;
    this.inside = inside;
    this.holder = closest;
    this.onClick = onClick;
    this.clicks = 0;
    this.classList = { contains: (name) => this.classes.includes(name) };
  }
  getAttribute(name) { return this.attributes[name] ?? null; }
  getClientRects() { return this.hidden ? [] : [{}]; }
  querySelectorAll(selector) { return this.inside[selector] ?? []; }
  querySelector(selector) { return this.querySelectorAll(selector)[0] ?? null; }
  closest() { return this.holder; }
  click() { this.clicks++; this.onClick?.(this); }
}

function page(url, elements = {}) {
  const document = new Node({}, { inside: elements });
  const { hostname, pathname } = new URL(url);
  const context = vm.createContext({ document, location: { hostname, pathname } });
  return (want = null) => {
    const answer = vm.runInContext(`(${source})(${JSON.stringify(want)})`, context);
    return answer && { ...answer };
  };
}

const flips = (name) => (el) => { el.attributes[name] = el.attributes[name] === "true" ? "false" : "true"; };
const flipsClass = (name) => (el) => { el.classes = el.classes.includes(name) ? [] : [name]; };
const pressable = (name = "aria-pressed") => new Node({ [name]: "false" }, { onClick: flips(name) });
const LABELLED = "button, [role='button'], music-button";
const FAVOURITE = "button[data-testid='favorite-button']";

const toggles = [
  ["YouTube", "https://www.youtube.com/watch?v=a", "ytd-watch-metadata like-button-view-model button", pressable()],
  ["YouTube Shorts", "https://www.youtube.com/shorts/a", "ytd-reel-video-renderer[is-active] like-button-view-model button", pressable()],
  ["YouTube Music", "https://music.youtube.com/watch?v=a", "ytmusic-player-bar like-button-view-model button", pressable()],
  ["YouTube Music, older bar", "https://music.youtube.com/", "ytmusic-player-bar ytmusic-like-button-renderer #button-shape-like button", pressable()],
  ["Spotify", "https://open.spotify.com/", "[data-testid='now-playing-bar'] button[data-testid='add-button']", pressable("aria-checked")],
  ["SoundCloud", "https://soundcloud.com/discover", ".playbackSoundBadge__like", new Node({}, { onClick: flipsClass("sc-button-selected") })],
  ["Tidal", "https://tidal.com/album/1", "#footerPlayer button[data-test='footer-favorite-button']", pressable("aria-checked")],
  ["Tidal, older player", "https://listen.tidal.com/", "#footerPlayer .favorite-button", pressable("aria-checked")],
  ["Pandora", "https://www.pandora.com/", ".ThumbsUpButton", pressable("aria-checked")],
  ["Apple Music", "https://music.apple.com/us/home", `.favorite-badge ${FAVOURITE}`, new Node({}, { onClick: flipsClass("is-favorited") })],
];

for (const [name, url, selector, el] of toggles)
  test(`${name} reads, likes once and takes the like back`, () => {
    const run = page(url, { [selector]: [el] });
    assert.deepEqual(run(), { liked: false });
    assert.equal(el.clicks, 0, "looking never presses anything");
    assert.deepEqual(run(true), { liked: false });
    assert.deepEqual(run(true), { liked: true });
    assert.equal(el.clicks, 1, "asking for the state it already has presses nothing");
    run(false);
    assert.equal(el.clicks, 2);
    assert.deepEqual(run(), { liked: false });
  });

const YANDEX = "section[class*='PlayerBar_root'] button, [class*='PlayerBarDesktop'] button, [class*='PlayerBarMobile'] button, [class*='FullscreenPlayer'] button";
const yandexButton = (icon, attributes = {}) => new Node(attributes, { inside: { "svg use": [new Node({ "xlink:href": `/icons/sprite.svg#${icon}` })] } });

test("Yandex Music finds the like by its icon in any language and never the dislike", () => {
  const dislike = yandexButton("dislike_xs", { "aria-label": "Не нравится", "aria-pressed": "true" });
  const like = yandexButton("like_xs", { "aria-label": "Ұнайды", "aria-pressed": "false" });
  const run = page("https://music.yandex.kz/", { [YANDEX]: [dislike, like] });
  assert.deepEqual(run(true), { liked: false });
  assert.equal(like.clicks, 1);
  assert.equal(dislike.clicks, 0);
});

test("Yandex Music reads the liked icon without aria-pressed and falls back to the label", () => {
  assert.deepEqual(page("https://music.yandex.ru/", { [YANDEX]: [yandexButton("liked_xs")] })(), { liked: true });
  const named = new Node({ "aria-label": "Нравится", "aria-pressed": "true" });
  assert.deepEqual(page("https://music.yandex.ru/", { [YANDEX]: [named] })(), { liked: true });
  const onlyDislike = new Node({ "aria-label": "Не нравится", "aria-pressed": "true" });
  assert.deepEqual(page("https://music.yandex.ru/", { [YANDEX]: [onlyDislike] })(), { liked: null });
});

test("Deezer tells a filled heart from an outlined one", () => {
  const icons = ".track-actions svg[data-testid^='Heart']";
  const button = new Node();
  const at = (icon) => page("https://www.deezer.com/en/", { [icons]: [new Node({ "data-testid": icon }, { closest: button })] });
  assert.deepEqual(at("HeartIcon")(), { liked: true });
  assert.deepEqual(at("HeartOutlinedIcon")(true), { liked: false });
  assert.equal(button.clicks, 1);
});

test("Bandcamp uses the wishlist and leaves a bought album alone", () => {
  const add = new Node();
  const remove = new Node();
  const item = (state) => new Node({}, { classes: [state], inside: { "#wishlist-msg a": [add], "#wishlisted-msg .action a": [remove] } });
  const at = (state) => page("https://artist.example.com/album/a", { "#collect-item": [item(state)] });
  assert.deepEqual(at("wishlist")(true), { liked: false });
  assert.equal(add.clicks, 1);
  assert.deepEqual(at("wishlisted")(false), { liked: true });
  assert.equal(remove.clicks, 1);
  assert.deepEqual(at("purchased")(false), { liked: null });
  assert.deepEqual(page("https://a.bandcamp.com/album/a", { "#collect-item-placeholder": [new Node()] })(), { liked: null });
});

test("Jellyfin and Navidrome are found by their player on any address", () => {
  const favourite = new Node({ "data-isfavorite": "false" }, { onClick: flips("data-isfavorite") });
  const jellyfin = page("https://media.home.example/web/", { ".nowPlayingBarUserDataButtons": [new Node()], ".nowPlayingBarUserDataButtons > button[data-isfavorite]": [favourite] });
  jellyfin(true);
  assert.deepEqual(jellyfin(), { liked: true });

  const navidrome = (d) => {
    const [save, el] = ["M7 19V13H17V19H19V7.8284", d].map((shape) => new Node({}, { inside: { path: [new Node({ d: shape })] } }));
    return page("http://192.168.1.4:4533/app/", { ".react-jinke-music-player-main": [new Node()], ".react-jinke-music-player-main .player-content button": [save, el] });
  };
  assert.deepEqual(navidrome("M12 21.35l-1.45-1.32C5.4 15.36")(), { liked: true });
  assert.deepEqual(navidrome("M16.5 3c-1.74 0-3.41.81-4.5 2.09")(), { liked: false });
  assert.deepEqual(navidrome("M3 3h2v2")(), { liked: null }, "another button is never taken for the heart");
});

for (const [name, url, player] of [
  ["VK", "https://vk.com/audio", ".audio_page_player"],
  ["VK on its .ru address", "https://vk.ru/audio", ".top_audio_player"],
  ["Amazon Music", "https://music.amazon.co.uk/", "#transport"],
])
  test(`${name} finds the like by its label inside the player only`, () => {
    const at = (...labels) => {
      const buttons = labels.map((label) => new Node({ "aria-label": label }));
      return [page(url, { [player]: [new Node({}, { inside: { [LABELLED]: buttons } })] }), buttons];
    };
    const [adds, [next, add]] = at("Next", "Add to My Music");
    assert.deepEqual(adds(true), { liked: false });
    assert.equal(add.clicks, 1);
    assert.equal(next.clicks, 0);
    assert.deepEqual(at("Добавить в мою музыку")[0](), { liked: false });
    assert.deepEqual(at("Удалить из моей музыки")[0](), { liked: true });
    assert.deepEqual(at("Remove from library")[0](), { liked: true });
    assert.deepEqual(at("Dislike", "Не нравится", "Add to playlist")[0](), { liked: null });
    assert.deepEqual(page(url)(), { liked: null });
  });

test("a hidden leftover button loses to the one on screen", () => {
  const stale = new Node({ "aria-pressed": "true" }, { hidden: true });
  const live = pressable();
  const run = page("https://www.youtube.com/watch?v=a", { "ytd-watch-metadata like-button-view-model button": [stale, live] });
  assert.deepEqual(run(true), { liked: false });
  assert.equal(stale.clicks, 0);
  assert.equal(live.clicks, 1);
});

test("a missing, unreadable or disabled button shows no heart and is never pressed", () => {
  const selector = "[data-testid='now-playing-bar'] button[data-testid='add-button']";
  const unreadable = new Node();
  const disabled = new Node({ "aria-checked": "false" }, { disabled: true });
  assert.deepEqual(page("https://open.spotify.com/")(true), { liked: null });
  for (const el of [unreadable, disabled]) {
    assert.deepEqual(page("https://open.spotify.com/", { [selector]: [el] })(true), { liked: null });
    assert.equal(el.clicks, 0);
  }
});

test("other sites and look-alike addresses are not supported", () => {
  for (const url of ["https://www.twitch.tv/a", "https://www.netflix.com/watch/1", "https://notyoutube.com/watch", "https://open.spotify.com.evil.example/", "https://music.yandex.evil.example/"])
    assert.equal(page(url)(true), null, url);
});
