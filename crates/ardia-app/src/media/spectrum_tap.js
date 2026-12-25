(() => {
  "use strict";
  globalThis.__ardiaSpectrumStop?.();
  const apply = Reflect.apply;
  const Context = globalThis.AudioContext || globalThis.webkitAudioContext;
  const mediaProto = globalThis.HTMLMediaElement?.prototype;
  const contextProto = Context?.prototype;
  const nodeProto = globalThis.AudioNode?.prototype;
  const analyserProto = globalThis.AnalyserNode?.prototype;
  const streamProto = globalThis.MediaStream?.prototype;
  const trackProto = globalThis.MediaStreamTrack?.prototype;
  const capture = mediaProto?.captureStream || mediaProto?.mozCaptureStream;
  const sourceFrom = contextProto?.createMediaStreamSource;
  const analyserFrom = contextProto?.createAnalyser;
  const close = contextProto?.close;
  const resume = contextProto?.resume;
  const connect = nodeProto?.connect;
  const disconnect = nodeProto?.disconnect;
  const frequencies = analyserProto?.getByteFrequencyData;
  const audioTracks = streamProto?.getAudioTracks;
  const allTracks = streamProto?.getTracks;
  const stopTrack = trackProto?.stop;
  const query = Document.prototype.querySelectorAll;
  const rectOf = Element.prototype.getBoundingClientRect;
  const add = EventTarget.prototype.addEventListener;
  const remove = EventTarget.prototype.removeEventListener;
  const interval = globalThis.setInterval;
  const clear = globalThis.clearInterval;
  const NativeBytes = Uint8Array;
  const MediaElement = globalThis.HTMLMediaElement;
  const Weak = globalThis.WeakRef;
  const getter = (proto, key) => {
    for (let p = proto; p; p = Object.getPrototypeOf(p)) {
      const descriptor = Object.getOwnPropertyDescriptor(p, key);
      if (descriptor?.get) return descriptor.get;
    }
    return null;
  };
  const reads = Object.create(null);
  for (const key of ["paused", "ended", "muted", "volume", "mediaKeys"]) reads[key] = getter(mediaProto, key);
  const read = (element, key) => reads[key] ? apply(reads[key], element, []) : element[key];
  const iframeDocument = getter(globalThis.HTMLIFrameElement?.prototype, "contentDocument");
  const frameDocument = getter(globalThis.HTMLFrameElement?.prototype, "contentDocument");
  const contextState = getter(contextProto, "state");
  const sampleRate = getter(contextProto, "sampleRate");
  let timer = null, media = null, stream = null, context = null, source = null, analyser = null;
  let bytes = null, edges = null, stopped = false, unavailable = false;
  const latest = { seq: 0, state: "silent", b: new Array(32).fill(0), lost: false };
  let documents = [document], discovered = [];
  const mediaEvents = ["play", "pause", "ended", "volumechange", "emptied", "loadedmetadata"];
  const repickTicks = 30;
  let sincePick = 0;
  const inputEvents = ["pointerdown", "keydown"];
  const listen = (doc, on) => {
    for (const type of mediaEvents) apply(on ? add : remove, doc, [type, retap, true]);
    for (const type of inputEvents) apply(on ? add : remove, doc, [type, activate, true]);
  };
  const mostKept = 32;
  let kept = globalThis.__ardiaSpectrumKept || [];
  const watch = (element, on) => {
    for (const type of mediaEvents) apply(on ? add : remove, element, [type, retap, true]);
  };
  const keptElements = () => {
    kept = kept.filter((ref) => ref.deref());
    return kept.map((ref) => ref.deref()).filter(Boolean);
  };
  const adopt = (element) => {
    if (stopped || !Weak || !MediaElement || !(element instanceof MediaElement)) return false;
    const known = keptElements();
    if (known.includes(element) || known.length >= mostKept) return false;
    kept.push(new Weak(element));
    globalThis.__ardiaSpectrumKept = kept;
    watch(element, true);
    sincePick = 0;
    tap();
    return true;
  };
  const discover = (doc, depth) => {
    if (depth > 4 || discovered.length >= 32 || discovered.includes(doc)) return;
    discovered.push(doc);
    for (const frame of apply(query, doc, ["iframe,frame"])) {
      let child = null;
      if (iframeDocument) try { child = apply(iframeDocument, frame, []); } catch {}
      if (!child && frameDocument) try { child = apply(frameDocument, frame, []); } catch {}
      if (child) discover(child, depth + 1);
    }
  };
  const unavailableOnce = (reason) => {
    if (unavailable) return;
    unavailable = true;
    latest.seq++;
    latest.state = `unavailable:${reason}`;
    latest.b.fill(0);
  };
  const release = () => {
    if (source && disconnect) try { apply(disconnect, source, []); } catch {}
    if (analyser && disconnect) try { apply(disconnect, analyser, []); } catch {}
    if (stream && allTracks && stopTrack) {
      for (const track of apply(allTracks, stream, [])) try { apply(stopTrack, track, []); } catch {}
    }
    if (context && close) try { apply(close, context, []).catch(() => {}); } catch {}
    media = stream = context = source = analyser = bytes = edges = null;
  };
  const pick = () => {
    discovered.length = 0;
    discover(document, 0);
    for (const doc of documents) if (!discovered.includes(doc)) listen(doc, false);
    for (const doc of discovered) if (!documents.includes(doc)) listen(doc, true);
    const previous = documents;
    documents = discovered;
    discovered = previous;
    let best = null, area = -1, playing = false;
    const candidates = keptElements();
    for (const doc of documents) candidates.push(...apply(query, doc, ["video,audio"]));
    for (const candidate of candidates) {
      if (read(candidate, "paused") || read(candidate, "ended")) continue;
      playing = true;
      if (read(candidate, "muted") || !(read(candidate, "volume") > 0)) continue;
      const rect = apply(rectOf, candidate, []);
      const next = rect.width * rect.height;
      if (next > area) { best = candidate; area = next; }
    }
    latest.lost = !playing;
    return best;
  };
  const tap = (force = false) => {
    const next = pick();
    if (next === media && !force) return;
    release();
    if (!next) return;
    media = next;
    unavailable = false;
    if (read(next, "mediaKeys")) return unavailableOnce("protected-media");
    if (!Context || !sourceFrom || !analyserFrom || !connect || !frequencies || !interval) return unavailableOnce("no-audio-context");
    if (!capture || !audioTracks) return unavailableOnce("capture-unsupported");
    try {
      stream = apply(capture, next, []);
      const heard = apply(audioTracks, stream, []);
      if (allTracks && stopTrack) {
        for (const track of apply(allTracks, stream, [])) if (!heard.includes(track)) apply(stopTrack, track, []);
      }
      if (!heard.length) { release(); media = next; return unavailableOnce("no-audio-track"); }
      context = new Context();
      source = apply(sourceFrom, context, [stream]);
      analyser = apply(analyserFrom, context, []);
      analyser.fftSize = 2048;
      analyser.smoothingTimeConstant = 0;
      apply(connect, source, [analyser]);
      bytes = new NativeBytes(1024);
      edges = new Array(33);
      const rate = sampleRate ? apply(sampleRate, context, []) : context.sampleRate;
      for (let i = 0; i <= 32; i++) edges[i] = Math.min(1024, Math.max(1, Math.round(40 * (400 ** (i / 32)) * 2048 / rate)));
    } catch {
      release();
      media = next;
      unavailableOnce("capture-denied");
    }
  };
  const tick = () => {
    if (stopped) return;
    try {
      if (++sincePick >= repickTicks) {
        sincePick = 0;
        tap();
      }
      if (unavailable) return;
      let any = false;
      if (analyser && bytes) apply(frequencies, analyser, [bytes]);
      for (let i = 0; i < 32; i++) {
        let value = 0;
        if (bytes) {
          const end = Math.min(1024, Math.max(edges[i] + 1, edges[i + 1]));
          for (let bin = edges[i]; bin < end; bin++) value = Math.max(value, bytes[bin]);
        }
        latest.b[i] = value;
        any ||= value > 0;
      }
      if (any || latest.state !== "silent") latest.seq++;
      latest.state = any ? "ok" : "silent";
    } catch {
      unavailableOnce("analysis-denied");
      release();
    }
  };
  const retap = (event) => {
    if (stopped || !event.isTrusted) return;
    sincePick = 0;
    try { tap(true); } catch { unavailableOnce("capture-denied"); }
  };
  const activate = (event) => {
    if (stopped || !event.isTrusted || !context || !resume) return;
    const state = contextState ? apply(contextState, context, []) : context.state;
    if (state === "suspended") try { apply(resume, context, []).catch(() => {}); } catch {}
  };
  listen(document, true);
  for (const element of keptElements()) watch(element, true);
  globalThis.__ardiaSpectrumAdopt = adopt;
  globalThis.__ardiaSpectrumRead = () => latest;
  globalThis.__ardiaSpectrumStop = () => {
    stopped = true;
    if (timer !== null && clear) apply(clear, globalThis, [timer]);
    timer = null;
    for (const doc of documents) listen(doc, false);
    for (const element of keptElements()) watch(element, false);
    globalThis.__ardiaSpectrumKept = kept;
    documents.length = discovered.length = 0;
    release();
    delete globalThis.__ardiaSpectrumAdopt;
    delete globalThis.__ardiaSpectrumRead;
    delete globalThis.__ardiaSpectrumStop;
  };
  tap();
  tick();
  if (interval) timer = apply(interval, globalThis, [tick, 1000 / 30]);
  return true;
})()
