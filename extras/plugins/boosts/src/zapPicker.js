export function installZapPicker(selectorFor) {
  globalThis.__ardiaBoostZapCleanup?.();
  const host = document.createElement("div");
  host.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none";
  const shadow = host.attachShadow({ mode: "closed" });
  const outline = document.createElement("div");
  outline.style.cssText = "position:fixed;box-sizing:border-box;border:2px solid #8b5cf6;pointer-events:none;display:none";
  const label = document.createElement("div");
  label.style.cssText = "position:fixed;max-width:480px;padding:4px 6px;border-radius:4px;background:#8b5cf6;color:white;font:12px monospace;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;pointer-events:none;display:none";
  shadow.append(outline, label);
  const listeners = [];
  let active = true;
  let point = null;
  let candidate = null;
  const listen = (name, handler) => {
    window.addEventListener(name, handler, true);
    listeners.push([name, handler]);
  };
  const cleanup = () => {
    if (!active) return;
    active = false;
    for (const [name, handler] of listeners) window.removeEventListener(name, handler, true);
    host.remove();
    delete globalThis.__ardiaBoostZapCleanup;
  };
  globalThis.__ardiaBoostZapCleanup = cleanup;
  const finish = (payload) => {
    cleanup();
    globalThis.ardiaBoostZap(JSON.stringify(payload));
  };
  const update = () => {
    if (!point) return;
    const target = document.elementFromPoint(point.x, point.y);
    candidate = null;
    outline.style.display = "none";
    label.style.display = "none";
    if (!target || target === host) return;
    const path = [];
    for (let element = target; element && path.length < 5; element = element.parentElement) {
      let nth = 1;
      for (let sibling = element.previousElementSibling; sibling; sibling = sibling.previousElementSibling) {
        if (sibling.localName === element.localName) nth++;
      }
      const classes = Array.from(element.classList);
      const id = element.getAttribute("id") || null;
      if (element.localName.length > 64 || (id && id.length > 128) || classes.length > 16 ||
          classes.some((name) => name.length > 128) || nth > 1000000) return;
      path.push({ tag: element.localName, id, classes, nth });
    }
    const counts = [];
    const selector = selectorFor(path, (value) => {
      let count = 0;
      try {
        count = document.querySelectorAll(value).length;
      } catch {}
      counts.push(Math.min(count, 1000000));
      return count === 1;
    });
    if (!selector) return;
    candidate = { kind: "pick", path, counts };
    const rect = target.getBoundingClientRect();
    Object.assign(outline.style, { display: "block", left: `${rect.left}px`, top: `${rect.top}px`, width: `${rect.width}px`, height: `${rect.height}px` });
    label.textContent = selector;
    Object.assign(label.style, { display: "block", left: `${Math.max(0, Math.min(rect.left, innerWidth - 160))}px`, top: `${Math.max(0, rect.top - 28)}px` });
  };
  listen("pointermove", (event) => {
    point = { x: event.clientX, y: event.clientY };
    update();
  });
  for (const name of ["pointerdown", "mousedown", "mouseup", "click", "auxclick", "dblclick", "contextmenu"]) {
    listen(name, (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (name !== "click") return;
      point = { x: event.clientX, y: event.clientY };
      update();
      if (candidate) finish(candidate);
    });
  }
  listen("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopImmediatePropagation();
    finish({ kind: "cancel" });
  });
  listen("scroll", update);
  listen("resize", update);
  listen("pagehide", () => finish({ kind: "cancel" }));
  document.documentElement.append(host);
}
