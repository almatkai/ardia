import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const source = readFileSync(process.env.SPECTRUM_TAP_PATH || new URL("../src/media/spectrum_tap.js", import.meta.url), "utf8");

function page({ denied = false, contextMissing = false, captureMissing = false, emptyStream = false, protectedMedia = false, playing = true, frameMedia = false, detached = false } = {}) {
  const state = { level: 160, contexts: [], captures: [], connections: [], disconnected: 0, stopped: 0, closed: 0, resumed: 0, forbidden: 0, bins: null };
  const intervals = new Map();
  class EventTarget {
    constructor() { this.listeners = new Map(); }
    addEventListener(type, fn, capture) {
      assert.equal(capture, true);
      const entries = this.listeners.get(type) || [];
      entries.push(fn);
      this.listeners.set(type, entries);
    }
    removeEventListener(type, fn, capture) {
      assert.equal(capture, true);
      this.listeners.set(type, (this.listeners.get(type) || []).filter((entry) => entry !== fn));
    }
    dispatch(type, trusted = true) {
      for (const fn of this.listeners.get(type) || []) fn({ isTrusted: trusted });
    }
  }
  class Element extends EventTarget {
    getBoundingClientRect() { return this.rect; }
  }
  class HTMLMediaElement extends Element {
    constructor(area = 100) {
      super();
      this._paused = !playing;
      this._muted = false;
      this._volume = 1;
      this._keys = protectedMedia ? {} : null;
      this.rect = { width: area, height: 1 };
    }
    get paused() { return this._paused; }
    get ended() { return false; }
    get muted() { return this._muted; }
    get volume() { return this._volume; }
    get mediaKeys() { return this._keys; }
    captureStream() {
      state.captures.push(this);
      if (denied) throw new DOMException("tainted", "SecurityError");
      return new MediaStream();
    }
  }
  class Document extends EventTarget {
    querySelectorAll(selector) { return selector === "video,audio" ? this.media : selector === "iframe,frame" ? this.frames || [] : []; }
  }
  class HTMLIFrameElement extends Element {
    constructor(doc) { super(); this.doc = doc; }
    get contentDocument() { return this.doc; }
  }
  class AudioNode {
    connect(target) {
      state.connections.push(target);
      assert.notEqual(target, state.destination, "must never connect to the destination");
    }
    disconnect() { state.disconnected++; }
  }
  class AnalyserNode extends AudioNode {
    getByteFrequencyData(bytes) { if (state.bins) bytes.set(state.bins); else bytes.fill(state.level); }
  }
  class MediaStreamTrack {
    stop() { if (!this.ended) { this.ended = true; state.stopped++; } }
  }
  class MediaStream {
    getAudioTracks() { return emptyStream ? [] : [this.audio]; }
    getTracks() { return [this.audio, this.video]; }
    constructor() { this.audio = new MediaStreamTrack(); this.video = new MediaStreamTrack(); }
  }
  class AudioContext {
    constructor() { this._state = "suspended"; this.destination = state.destination = {}; state.contexts.push(this); }
    get state() { return this._state; }
    get sampleRate() { return 48000; }
    createMediaStreamSource() { return new AudioNode(); }
    createAnalyser() { const analyser = new AnalyserNode(); state.analyser = analyser; return analyser; }
    createMediaElementSource() { state.forbidden++; throw new Error("must never reroute media"); }
    close() { state.closed++; return Promise.resolve(); }
    resume() { state.resumed++; this._state = "running"; return Promise.resolve(); }
  }
  if (captureMissing) delete HTMLMediaElement.prototype.captureStream;
  const document = new Document();
  const small = new HTMLMediaElement(10), large = new HTMLMediaElement(500), muted = new HTMLMediaElement(1000);
  muted._muted = true;
  document.media = [small, muted, large];
  const child = new Document();
  child.media = [large];
  if (frameMedia) {
    document.media = [small, muted];
    document.frames = [new HTMLIFrameElement(child), new HTMLIFrameElement(null)];
  }
  if (detached) document.media = [muted];
  const listeners = document.listeners;
  if (detached) muted._paused = true;
  const sandbox = {
    WeakRef,
    document, Document, EventTarget, Element, HTMLMediaElement, HTMLIFrameElement,
    AudioContext: contextMissing ? undefined : AudioContext, AudioNode, AnalyserNode, MediaStream, MediaStreamTrack,
    setInterval(fn, ms) { assert.ok(ms >= 30 && ms <= 35); const id = intervals.size + 1; intervals.set(id, fn); return id; },
    clearInterval(id) { intervals.delete(id); },
  };
  const context = vm.createContext(sandbox);
  const install = () => vm.runInContext(source, context);
  assert.equal(install(), true);
  const read = () => JSON.parse(JSON.stringify(sandbox.__ardiaSpectrumRead()));
  const tick = () => { for (const fn of intervals.values()) fn(); };
  return { sandbox, context, state, document, child, large, intervals, listeners, install, read, tick };
}

test("isolated spectrum captures only the largest audible element without changing page audio", () => {
  const { state, large, read, tick, sandbox, intervals } = page();
  assert.equal(state.captures[0], large);
  assert.equal(state.analyser.fftSize, 2048);
  assert.equal(state.analyser.smoothingTimeConstant, 0);
  assert.equal(state.connections.length, 1);
  assert.equal(state.connections[0], state.analyser);
  assert.equal(state.forbidden, 0);
  assert.equal(large.paused, false);
  assert.equal(large.volume, 1);
  assert.equal(state.stopped, 1, "the picture is never captured, only the sound");
  assert.deepEqual(read(), { seq: 1, state: "ok", b: Array(32).fill(160), lost: false });
  tick();
  assert.equal(read().seq, 2);
  state.level = 0;
  tick();
  assert.deepEqual(read(), { seq: 3, state: "silent", b: Array(32).fill(0), lost: false });
  tick(); tick();
  assert.equal(read().seq, 3, "one final silent frame, not repeated zeros");
  sandbox.__ardiaSpectrumStop();
  assert.equal(intervals.size, 0);
  assert.equal(state.closed, 1);
  assert.equal(state.stopped, 2, "both captured audio and video tracks are released");
  assert.equal(state.disconnected, 2);
  assert.equal(sandbox.__ardiaSpectrumRead, undefined);
  assert.equal(sandbox.__ardiaSpectrumStop, undefined);
});

test("isolated spectrum uses 32 logarithmic bands covering 40 Hz to 16 kHz", () => {
  const { state, tick, read, sandbox } = page();
  state.bins = Uint8Array.from({ length: 1024 }, (_, i) => Math.min(255, Math.floor(i / 4)));
  tick();
  const bands = read().b;
  assert.equal(bands.length, 32);
  for (let i = 0; i < 32; i++) {
    const low = Math.min(1024, Math.max(1, Math.round(40 * 400 ** (i / 32) * 2048 / 48000)));
    const high = Math.min(1024, Math.max(low + 1, Math.round(40 * 400 ** ((i + 1) / 32) * 2048 / 48000)));
    assert.equal(bands[i], Math.max(...state.bins.slice(low, high)));
  }
  sandbox.__ardiaSpectrumStop();
});

test("isolated spectrum retaps and resumes only on trusted media and input events", () => {
  const { document, state, sandbox, tick } = page();
  document.dispatch("pointerdown", false);
  assert.equal(state.resumed, 0);
  document.dispatch("keydown");
  assert.equal(state.resumed, 1);
  sandbox.HTMLMediaElement.prototype.captureStream = () => assert.fail("must use captured native");
  sandbox.Document.prototype.querySelectorAll = () => assert.fail("must use captured native");
  sandbox.AudioNode.prototype.connect = () => assert.fail("must use captured native");
  sandbox.AnalyserNode.prototype.getByteFrequencyData = () => assert.fail("must use captured native");
  Object.defineProperty(sandbox.HTMLMediaElement.prototype, "paused", { get() { assert.fail("must use captured getter"); } });
  document.dispatch("play", false);
  assert.equal(state.captures.length, 1);
  for (const type of ["play", "emptied", "loadedmetadata"]) document.dispatch(type);
  assert.equal(state.captures.length, 4);
  assert.equal(state.closed, 3);
  for (const type of ["pause", "ended", "volumechange"]) document.dispatch(type);
  assert.equal(state.captures.length, 7, "pausing, ending or muting picks the element again at once");
  tick();
  assert.equal(state.forbidden, 0);
  sandbox.__ardiaSpectrumStop();
});

test("isolated spectrum reports protected, tainted, unsupported and missing audio once", () => {
  for (const options of [{ denied: true }, { contextMissing: true }, { captureMissing: true }, { emptyStream: true }, { protectedMedia: true }]) {
    const { read, tick, state, sandbox, large } = page(options);
    const first = read();
    assert.match(first.state, /^unavailable:/);
    assert.equal(first.seq, 1);
    tick(); tick();
    assert.deepEqual(read(), first);
    assert.equal(state.connections.length, 0);
    assert.equal(state.forbidden, 0);
    assert.equal(large.paused, false);
    assert.equal(large.volume, 1);
    sandbox.__ardiaSpectrumStop();
  }
});

test("isolated spectrum reaches same-origin child media and releases detached frame listeners", () => {
  const { document, child, large, state, tick, sandbox } = page({ frameMedia: true });
  assert.equal(state.captures[0], large);
  child.dispatch("pointerdown");
  assert.equal(state.resumed, 1);
  assert.equal(child.listeners.get("play").length, 1);
  document.frames = [];
  tick();
  assert.equal(child.listeners.get("play").length, 1, "the page is not searched on every frame");
  for (let i = 0; i < 30; i++) tick();
  assert.equal(child.listeners.get("play").length, 0);
  assert.equal(state.closed, 1);
  sandbox.__ardiaSpectrumStop();
});

test("isolated spectrum starts silent and reinstallation replaces and releases the old tap", () => {
  const silent = page({ playing: false });
  assert.equal(silent.read().seq, 0);
  silent.tick(); silent.tick();
  assert.equal(silent.read().seq, 0);
  silent.sandbox.__ardiaSpectrumStop();
  const { state, install, sandbox, intervals, listeners } = page();
  const before = Object.keys(sandbox).filter((key) => key.startsWith("__ardia"));
  assert.deepEqual(before.sort(), ["__ardiaSpectrumAdopt", "__ardiaSpectrumRead", "__ardiaSpectrumStop"]);
  assert.equal(install(), true);
  assert.equal(state.closed, 1);
  assert.equal(state.stopped, 3, "the old tap is released and the new one drops its picture");
  assert.equal(intervals.size, 1);
  assert.equal(listeners.get("play").length, 1);
  sandbox.__ardiaSpectrumStop();
  assert.equal(listeners.get("play").length, 0);
});

test("isolated spectrum asks for a player the page keeps out of the document and follows it once adopted", () => {
  const { sandbox, state, large, read, tick, install } = page({ detached: true });
  assert.equal(read().lost, true);
  assert.equal(state.captures.length, 0);
  assert.equal(sandbox.__ardiaSpectrumAdopt({}), false);
  assert.equal(sandbox.__ardiaSpectrumAdopt(large), true);
  assert.equal(sandbox.__ardiaSpectrumAdopt(large), false, "adopted once");
  assert.equal(state.captures[0], large);
  tick();
  assert.equal(read().state, "ok");
  assert.equal(read().lost, false);
  large._paused = true;
  large.dispatch("pause");
  assert.equal(read().lost, true);
  large._paused = false;
  large.dispatch("play");
  assert.equal(read().lost, false);
  sandbox.__ardiaSpectrumStop();
  assert.equal(large.listeners.get("play").length, 0);
  assert.equal(sandbox.__ardiaSpectrumAdopt, undefined);
  const captures = state.captures.length;
  assert.equal(install(), true);
  assert.equal(state.captures.length, captures + 1, "a restart keeps the player without another search");
  assert.equal(read().lost, false);
  sandbox.__ardiaSpectrumStop();
});

test("a muted player is not reported as lost", () => {
  const { sandbox, read, large } = page({ detached: true });
  large._muted = true;
  sandbox.__ardiaSpectrumAdopt(large);
  assert.equal(read().lost, false);
  sandbox.__ardiaSpectrumStop();
});
