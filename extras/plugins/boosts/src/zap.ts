import * as cdp from "ardia/cdp";
import { installZapPicker } from "./zapPicker.js";

export type PickedNode = { tag: string; id: string | null; classes: string[]; nth: number };
type Pick = { kind: "pick"; path: PickedNode[]; counts: number[] } | { kind: "cancel" };

export function pickedPayload(text: unknown): Pick | null {
  if (typeof text !== "string" || text.length > 16384) return null;
  try {
    const value = JSON.parse(text);
    if (!value || typeof value !== "object" || Array.isArray(value)) return null;
    if (value.kind === "cancel") return { kind: "cancel" };
    if (value.kind !== "pick" || !Array.isArray(value.path) || value.path.length < 1 || value.path.length > 5 ||
        !Array.isArray(value.counts) || value.counts.length < 1 || value.counts.length > value.path.length) return null;
    const bounded = (n: unknown, min: number) => Number.isSafeInteger(n) && Number(n) >= min && Number(n) <= 1000000;
    const string = (s: unknown, max: number) => typeof s === "string" && s.length > 0 && s.length <= max;
    for (const node of value.path) {
      if (!node || typeof node !== "object" || Array.isArray(node) || !string(node.tag, 64) ||
          !(node.id === null || string(node.id, 128)) || !Array.isArray(node.classes) || node.classes.length > 16 ||
          !node.classes.every((name: unknown) => string(name, 128)) || !bounded(node.nth, 1)) return null;
    }
    if (!value.counts.every((count: unknown) => bounded(count, 0))) return null;
    return { kind: "pick", path: value.path, counts: value.counts };
  } catch {
    return null;
  }
}

export function selectorFor(path: PickedNode[], unique: (selector: string, depth: number) => boolean = () => true): string {
  const escape = (value: string) => Array.from(value, (char, index) => {
    const code = char.codePointAt(0)!;
    if (/[A-Za-z0-9_-]/.test(char) && !(index === 0 && /[0-9]/.test(char)) &&
        !(index === 1 && value[0] === "-" && /[0-9]/.test(char)) && !(value === "-")) return char;
    return `\\${(code === 0 ? 0xfffd : code).toString(16)} `;
  }).join("");
  let selector = "";
  for (const [depth, node] of path.slice(0, 5).entries()) {
    const stableId = node.id !== null && /^[A-Za-z][\w-]{0,40}$/.test(node.id) && !/\d{5,}/.test(node.id);
    const classes = node.classes.filter((name) => name.length > 0 && !/\d{5,}/.test(name)).slice(0, 2);
    const part = stableId ? `#${escape(node.id!)}` : classes.length
      ? `${escape(node.tag)}${classes.map((name) => `.${escape(name)}`).join("")}`
      : `${escape(node.tag)}:nth-of-type(${node.nth})`;
    selector = selector ? `${part} > ${selector}` : part;
    if (unique(selector, depth)) break;
  }
  return selector;
}

type CdpEvent = { session: number; method: string; params?: any; sessionId?: string; cut?: boolean };
type ZapOptions = { onCancelled?: () => void; onFallback?: () => void | Promise<unknown> };
const activeZaps = new Map<string, () => Promise<void>>();
let nextWorld = 0;

export async function startZap(tabId: string | number, onPicked: (selector: string) => void, options: ZapOptions = {}): Promise<() => void> {
  const key = String(tabId);
  const worldName = `ardia-boost-zap-${++nextWorld}`;
  const previous = activeZaps.get(key)?.();
  let session: number | null = null;
  let frameId: string | null = null;
  let contextId: number | undefined;
  const mainContexts = new Map<string, number>();
  let stopped = false;
  let dead = false;
  let bound = false;
  let evaluated = false;
  let picked = false;
  let offEvent = () => {};
  let offDetached = () => {};
  let setupFinished = () => {};
  const setupDone = new Promise<void>((resolve) => { setupFinished = resolve; });
  let cleanup: Promise<void> | null = null;
  const finish = (): Promise<void> => {
    stopped = true;
    offEvent();
    cleanup ??= setupDone.then(async () => {
      try {
        if (session === null) return;
        const send = async (method: string, params: Record<string, unknown>) => {
          if (dead) return;
          try {
            await cdp.send(session!, method, params);
          } catch {}
        };
        if (evaluated) await send("Runtime.evaluate", {
          expression: "globalThis.__ardiaBoostZapCleanup?.(); delete globalThis.ardiaBoostZap;",
          contextId,
        });
        if (bound) await send("Runtime.removeBinding", { name: "ardiaBoostZap" });
        if (!dead) {
          dead = true;
          try {
            await cdp.detach(session);
          } catch {}
        }
      } finally {
        offDetached();
        if (activeZaps.get(key) === finish) activeZaps.delete(key);
        if (!picked) {
          try {
            options.onCancelled?.();
          } catch {}
        }
      }
    });
    return cleanup;
  };
  const cancel = () => { void finish(); };
  activeZaps.set(key, finish);
  const setup = async () => {
    await previous;
    if (stopped) return;
    const opened = await cdp.attach(key) as { session: number };
    session = opened.session;
    if (stopped) return;
    offDetached = cdp.detached.on((event: { session: number }) => {
      if (event.session !== session) return;
      dead = true;
      offDetached();
      cancel();
    });
    offEvent = cdp.event.on((event: CdpEvent) => {
      if (stopped || event.session !== session || event.sessionId || event.cut) return;
      const params = event.params;
      if (event.method === "Runtime.executionContextCreated" && params?.context?.auxData?.isDefault &&
          typeof params.context.auxData.frameId === "string" && Number.isSafeInteger(params.context.id)) {
        mainContexts.set(params.context.auxData.frameId, params.context.id);
      }
      if ((event.method === "Page.frameNavigated" && params?.frame?.id === frameId) ||
          (event.method === "Page.navigatedWithinDocument" && params?.frameId === frameId) ||
          event.method === "Runtime.executionContextsCleared" ||
          (event.method === "Runtime.executionContextDestroyed" && params?.executionContextId === contextId)) {
        cancel();
        return;
      }
      if (event.method !== "Runtime.bindingCalled" || params?.name !== "ardiaBoostZap" ||
          params?.executionContextId !== contextId || contextId === undefined) return;
      const payload = pickedPayload(params.payload);
      if (payload === null) return;
      if (payload.kind === "cancel") return cancel();
      const selector = selectorFor(payload.path, (_, depth) => payload.counts[depth] === 1);
      picked = true;
      void finish().then(() => onPicked(selector)).catch(() => {});
    });
    await cdp.send(session, "Page.enable", {});
    if (stopped) return;
    await cdp.send(session, "Runtime.enable", {});
    if (stopped) return;
    const tree = await cdp.send(session, "Page.getFrameTree", {}) as { result: { frameTree: { frame: { id: string } } } };
    if (stopped) return;
    frameId = tree.result.frameTree.frame.id;
    const evaluate = async () => {
      evaluated = true;
      const reply = await cdp.send(session!, "Runtime.evaluate", {
        expression: `(${installZapPicker.toString()})(${selectorFor.toString()})`, contextId,
      }) as { result: { exceptionDetails?: unknown } };
      return reply.result;
    };
    let result: { exceptionDetails?: unknown };
    try {
      const world = await cdp.send(session, "Page.createIsolatedWorld", { frameId, worldName }) as { result: { executionContextId: number } };
      if (stopped) return;
      contextId = world.result.executionContextId;
      if (!Number.isSafeInteger(contextId)) throw new Error("The page did not provide an isolated picker context.");
      bound = true;
      await cdp.send(session, "Runtime.addBinding", { name: "ardiaBoostZap", executionContextName: worldName });
      if (stopped) return;
      result = await evaluate();
    } catch (error) {
      if (stopped) return;
      if (evaluated) {
        try {
          await cdp.send(session, "Runtime.evaluate", { expression: "globalThis.__ardiaBoostZapCleanup?.(); delete globalThis.ardiaBoostZap;", contextId });
        } catch {}
        evaluated = false;
      }
      if (stopped) return;
      if (bound) await cdp.send(session, "Runtime.removeBinding", { name: "ardiaBoostZap" });
      if (stopped) return;
      bound = false;
      contextId = mainContexts.get(frameId!);
      if (contextId === undefined) throw error;
      await options.onFallback?.();
      if (stopped) return;
      bound = true;
      await cdp.send(session, "Runtime.addBinding", { name: "ardiaBoostZap", executionContextId: contextId });
      if (stopped) return;
      result = await evaluate();
    }
    if (result?.exceptionDetails) throw new Error("The element picker could not start on this page.");
  };
  let failure: unknown;
  try {
    await setup();
  } catch (error) {
    failure = error;
    cancel();
  } finally {
    setupFinished();
  }
  if (stopped) await finish();
  if (failure !== undefined) throw failure;
  return cancel;
}
