import assert from "node:assert/strict";
import test from "node:test";
import { registerHooks } from "node:module";
import { runInNewContext } from "node:vm";
import { cdpModule } from "./fakeCdp.ts";
import type { PickedNode } from "../src/zap.ts";
import { BoostStore } from "../src/store.ts";
import { emptyBoost } from "../src/boost.ts";

registerHooks({
  resolve(specifier, context, nextResolve) {
    return specifier === "ardia/cdp"
      ? { url: `data:text/javascript,${encodeURIComponent(cdpModule)}`, shortCircuit: true }
      : nextResolve(specifier, context);
  },
});

const { selectorFor, pickedPayload, startZap } = await import("../src/zap.ts");
const cdp = await import("ardia/cdp");
const drain = () => new Promise<void>((resolve) => setImmediate(resolve));
const lastSession = () => cdp.calls.findLast((call: { method: string }) => call.method === "attach").session;
const clean = () => {
  assert.equal(cdp.event.size(), 0);
  assert.equal(cdp.detached.size(), 0);
};

const node = (patch: Partial<PickedNode> = {}): PickedNode => ({ tag: "div", id: null, classes: [], nth: 3, ...patch });
const pick = (path = [node()], counts = [1]) => ({ kind: "pick", path, counts });

test("selectors prefer stable ids and ignore generated ids", () => {
  assert.equal(selectorFor([node({ id: "main", classes: ["content"] })]), "#main");
  assert.equal(selectorFor([node({ id: "ember12345", classes: ["content"] })]), "div.content");
});

test("selectors use at most two stable classes then fall back to nth-of-type", () => {
  assert.equal(selectorFor([node({ classes: ["ember12345", "promo", "wide", "third"] })]), "div.promo.wide");
  assert.equal(selectorFor([node()]), "div:nth-of-type(3)");
});

test("selectors walk from the picked node upward until unique and stop at five levels", () => {
  const path = [node({ classes: ["promo"] }), node({ tag: "main", id: "main" }), ...Array.from({ length: 4 }, () => node())];
  assert.equal(selectorFor(path, (selector) => selector.startsWith("#main >")), "#main > div.promo");
  assert.equal(selectorFor(path, () => false), "div:nth-of-type(3) > div:nth-of-type(3) > div:nth-of-type(3) > #main > div.promo");
  assert.equal(selectorFor([]), "");
});

test("picked payloads validate shape, strings, node counts and class counts without throwing", () => {
  assert.deepEqual(pickedPayload(JSON.stringify(pick())), pick());
  assert.deepEqual(pickedPayload('{"kind":"cancel"}'), { kind: "cancel" });
  const invalid = [null, [], {}, { kind: "other" }, { ...pick(), path: [] },
    pick(Array.from({ length: 6 }, () => node())), pick([null as unknown as PickedNode]),
    ...[{ tag: "" }, { tag: 3 }, { tag: "x".repeat(65) }, { id: false }, { id: "x".repeat(129) },
      { classes: "ad" }, { classes: [null] }, { classes: Array(17).fill("ad") }, { classes: ["x".repeat(129)] },
      { nth: 0 }, { nth: -1 }, { nth: 1.5 }, { nth: 1000001 }, { nth: "1);body{color:red}" }]
      .map((patch) => ({ ...pick(), path: [{ ...node(), ...patch }] })),
    { ...pick(), counts: [] }, { ...pick(), counts: [1, 1] }, { ...pick(), counts: ["1"] },
    { ...pick(), counts: [-1] }, { ...pick(), counts: [1.5] }, { ...pick(), counts: [1000001] }];
  for (const value of invalid) assert.equal(pickedPayload(JSON.stringify(value)), null);
  for (const text of ["not json", "[", "x".repeat(16385)]) assert.equal(pickedPayload(text), null);
});

test("startZap isolates the binding, ignores untrusted events, delivers a pick and releases its session", async () => {
  const picks: string[] = [];
  await startZap(7, (selector) => picks.push(selector));
  const session = lastSession();
  const calls = cdp.calls.filter((call: { session: number }) => call.session === session);
  assert.equal(calls[0].tabId, "7");
  const world = calls.find((call: { method: string }) => call.method === "Page.createIsolatedWorld");
  assert.equal(world.params.frameId, `frame-${session}`);
  const binding = calls.find((call: { method: string }) => call.method === "Runtime.addBinding");
  assert.deepEqual(binding.params, { name: "ardiaBoostZap", executionContextName: world.params.worldName });
  assert.equal(calls.find((call: { method: string }) => call.method === "Runtime.evaluate").params.contextId, session + 1000);
  for (const patch of [{ session: session + 1 }, { sessionId: "child" }, { cut: true },
    { params: { name: "other", executionContextId: session + 1000, payload: JSON.stringify(pick()) } },
    { params: { name: "ardiaBoostZap", executionContextId: session + 1001, payload: JSON.stringify(pick()) } }]) {
    cdp.event.emit({ session, method: "Runtime.bindingCalled", params: { name: "ardiaBoostZap", executionContextId: session + 1000, payload: JSON.stringify(pick()) }, ...patch });
  }
  cdp.binding(session, "not json");
  cdp.binding(session, { ...pick(), path: Array(6).fill(node()) });
  assert.deepEqual(picks, []);
  cdp.binding(session, pick([node({ classes: ["ad"] }), node({ id: "main" })], [2, 1]));
  await drain();
  assert.deepEqual(picks, ["#main > div.ad"]);
  assert.ok(cdp.calls.some((call: { session: number; method: string }) => call.session === session && call.method === "Runtime.removeBinding"));
  assert.equal(cdp.sessions.has(session), false);
  clean();
});

test("cancel and Esc remove the picker, binding, subscriptions and CDP session exactly once", async () => {
  for (const escape of [false, true]) {
    const picks: string[] = [];
    const cancel = await startZap("tab-cancel", (selector) => picks.push(selector));
    const session = lastSession();
    if (escape) cdp.binding(session, { kind: "cancel" });
    else cancel();
    cancel();
    await drain();
    cdp.binding(session, pick());
    assert.deepEqual(picks, []);
    const calls = cdp.calls.filter((call: { session: number }) => call.session === session);
    assert.equal(calls.filter((call: { method: string }) => call.method === "Runtime.removeBinding").length, 1);
    assert.equal(calls.filter((call: { method: string }) => call.method === "detach").length, 1);
    assert.match(calls.filter((call: { method: string }) => call.method === "Runtime.evaluate").at(-1).params.expression, /Cleanup/);
    clean();
  }
});

test("detached events stop everything without any further calls into the dead session", async () => {
  const cancel = await startZap(8, () => assert.fail("detached picker delivered a pick"));
  const session = lastSession();
  cdp.detached.emit({ session: session + 1 });
  assert.equal(cdp.event.size(), 1);
  cdp.detached.emit({ session });
  const before = cdp.calls.length;
  cancel();
  cdp.binding(session, pick());
  await drain();
  assert.equal(cdp.calls.length, before);
  clean();
});

test("detach during asynchronous cleanup prevents all subsequent protocol calls", async () => {
  const cancel = await startZap(18, () => {});
  const session = lastSession();
  const release = cdp.hold("Runtime.evaluate");
  cancel();
  await drain();
  cdp.detached.emit({ session });
  const before = cdp.calls.length;
  release();
  await drain();
  assert.equal(cdp.calls.length, before);
  clean();
});

test("main-frame navigation cancels but child-frame navigation does not", async () => {
  for (const method of ["Page.frameNavigated", "Page.navigatedWithinDocument"]) {
    await startZap(9, () => assert.fail("navigated picker delivered a pick"));
    const session = lastSession();
    cdp.event.emit({ session, method, params: { frame: { id: "child", parentId: `frame-${session}` }, frameId: "child" } });
    assert.equal(cdp.event.size(), 1);
    cdp.event.emit({ session, method, params: { frame: { id: `frame-${session}` }, frameId: `frame-${session}` } });
    await drain();
    assert.equal(cdp.sessions.has(session), false);
    clean();
  }
});

test("starting another zap for a tab cancels its predecessor, including during setup", async () => {
  const cancel = await startZap(10, () => assert.fail("replaced picker delivered a pick"));
  const first = lastSession();
  const nextCancel = await startZap(10, () => {});
  assert.equal(cdp.sessions.has(first), false);
  cancel();
  nextCancel();
  await drain();
  const release = cdp.hold("Page.createIsolatedWorld");
  const firstStart = startZap(10, () => assert.fail("replaced pending picker delivered a pick"));
  await drain();
  const pending = lastSession();
  const secondStart = startZap(10, () => {});
  release();
  (await firstStart)();
  const finalCancel = await secondStart;
  assert.equal(cdp.sessions.has(pending), false);
  finalCancel();
  await drain();
  clean();
});

test("isolation refusals fall back only to the main frame context and report compatibility mode", async () => {
  for (const method of ["Page.createIsolatedWorld", "Runtime.addBinding", "Runtime.evaluate"]) {
    cdp.fail(method);
    let warnings = 0;
    const picks: string[] = [];
    const cancel = await startZap(12, (selector) => picks.push(selector), { onFallback: () => { warnings++; } });
    const session = lastSession();
    assert.equal(warnings, 1);
    const calls = cdp.calls.filter((call: { session: number }) => call.session === session);
    assert.deepEqual(calls.filter((call: { method: string }) => call.method === "Runtime.addBinding").at(-1).params,
      { name: "ardiaBoostZap", executionContextId: session + 2000 });
    assert.equal(calls.filter((call: { method: string }) => call.method === "Runtime.evaluate").at(-1).params.contextId, session + 2000);
    cdp.event.emit({ session, method: "Runtime.bindingCalled", params: { name: "ardiaBoostZap", executionContextId: session + 2000, payload: JSON.stringify(pick()) } });
    await drain();
    assert.deepEqual(picks, ["div:nth-of-type(3)"]);
    cancel();
    await drain();
    clean();
  }
});

test("setup failures release the session and never leak subscriptions", async () => {
  cdp.fail("Page.enable");
  await assert.rejects(startZap(11, () => {}), /host refused/);
  assert.equal(cdp.sessions.has(lastSession()), false);
  clean();
});

test("page-side exceptions inside the CDP result envelope fail cleanly rather than falling back", async () => {
  cdp.throwInPage();
  await assert.rejects(startZap(19, () => {}, { onFallback: () => assert.fail("unexpected fallback") }), /could not start/);
  assert.equal(cdp.sessions.has(lastSession()), false);
  clean();
});

test("the injected picker blocks page clicks, shows the selector and removes all overlays and listeners on pick or Escape", async () => {
  const cancel = await startZap(15, () => {});
  const session = lastSession();
  const expression = cdp.calls.findLast((call: { method: string; session: number }) => call.method === "Runtime.evaluate" && call.session === session).params.expression;
  cancel();
  await drain();
  for (const escape of [false, true]) {
    const roots: any[] = [];
    const listeners = new Map<string, (event: any) => void>();
    const payloads: string[] = [];
    const element = () => ({
      style: {} as Record<string, string>, children: [] as any[], shadow: null as any,
      append(...children: any[]) { this.children.push(...children); },
      attachShadow() { this.shadow = element(); return this.shadow; },
      remove() { const at = roots.indexOf(this); if (at >= 0) roots.splice(at, 1); },
    });
    const target = {
      localName: "aside", classList: [], previousElementSibling: null, parentElement: null,
      getAttribute: () => "banner", getBoundingClientRect: () => ({ left: 10, top: 50, width: 100, height: 80 }),
    };
    const context = {
      document: {
        createElement: element, documentElement: { append: (root: any) => roots.push(root) },
        elementFromPoint: () => target,
        querySelectorAll: (selector: string) => { assert.equal(selector, "#banner"); return [target]; },
      },
      window: {
        addEventListener(name: string, handler: (event: any) => void, capture: boolean) { assert.equal(capture, true); listeners.set(name, handler); },
        removeEventListener(name: string, handler: (event: any) => void, capture: boolean) { assert.equal(capture, true); assert.equal(listeners.get(name), handler); listeners.delete(name); },
      },
      innerWidth: 800, ardiaBoostZap: (payload: string) => payloads.push(payload),
    };
    runInNewContext(expression, context);
    listeners.get("pointermove")!({ clientX: 20, clientY: 60 });
    const [outline, label] = roots[0].shadow.children;
    assert.match(outline.style.cssText, /border:2px solid/);
    assert.equal(outline.style.display, "block");
    assert.equal(label.textContent, "#banner");
    for (const name of ["pointerdown", "mousedown", "mouseup", escape ? "keydown" : "click"]) {
      let prevented = false;
      let stopped = false;
      listeners.get(name)!({ key: "Escape", clientX: 20, clientY: 60,
        preventDefault: () => { prevented = true; }, stopImmediatePropagation: () => { stopped = true; } });
      assert.equal(prevented && stopped, true);
    }
    assert.equal(roots.length, 0);
    assert.equal(listeners.size, 0);
    assert.equal(payloads.length, 1);
    assert.equal(pickedPayload(payloads[0])?.kind, escape ? "cancel" : "pick");
    assert.equal(Object.hasOwn(context, "__ardiaBoostZapCleanup"), false);
  }
});

test("page identifiers cannot escape a hide rule, including hostile classes and tags", () => {
  const hostile = "x};body{color:red;}/*\n";
  const selector = selectorFor([node({ tag: "1a;{}", id: hostile, classes: [hostile, "md:flex"] })]);
  assert.equal(selector, "\\31 a\\3b \\7b \\7d .x\\7d \\3b body\\7b color\\3a red\\3b \\7d \\2f \\2a \\a .md\\3a flex");
  assert.doesNotMatch(selector, /[{};\r\n]|\/\*/);
  const entries = new Map<string, unknown>();
  const store = new BoostStore({
    get: (key) => entries.get(key), set: (key, value) => { entries.set(key, value); },
    remove: (key) => { entries.delete(key); }, keys: () => [...entries.keys()],
  }, () => 1);
  store.put({ ...emptyBoost("example.com", 1), zaps: [selector] });
  assert.deepEqual(store.get("example.com")?.zaps, [selector]);
  assert.deepEqual(store.importJson(store.exportJson()), { added: 0, replaced: 1, skipped: 0 });
  assert.deepEqual(store.get("example.com")?.zaps, [selector]);
  assert.equal(selectorFor([node({ id: "safe_id-1" })]), "#safe_id-1");
  for (const id of ["bad\\", "a\u0000b", "a\r\nb", "--", "123", "a".repeat(42)]) {
    assert.equal(selectorFor([node({ id })]), "div:nth-of-type(3)");
  }
});
