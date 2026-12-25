const installZapPicker = (name, styling = false) => {
  const DEPTH = 32;
  const SELECTOR = 1024;
  const STATE_CLASS = /^(?:is-|has-)?(?:active|hover|hovered|focus|focused|open|opened|selected|visible|show|shown|hidden|current|loaded|loading)$/i;
  const usable = (token, limit) => token.length > 0 && token.length <= limit && !/\d{5,}/.test(token) && !/\p{Surrogate}/u.test(token);
  const escapeName = (value) =>
    Array.from(value, (char, index) => {
      const leads = index === 0 || (index === 1 && value.startsWith("-"));
      const plain = /[A-Za-z0-9_-]/.test(char) && !(leads && /[0-9]/.test(char)) && value !== "-";
      return plain ? char : "\\" + char.codePointAt(0).toString(16) + " ";
    }).join("");
  const nodeOf = (element) => {
    const tag = element.localName;
    if (!usable(tag, 64)) return null;
    const id = element.getAttribute("id") || "";
    if (/^[A-Za-z][\w-]{0,40}$/.test(id) && usable(id, 128)) return { tag, id, classes: [], nth: null };
    const classes = [...element.classList].filter((token) => usable(token, 128) && !STATE_CLASS.test(token)).slice(0, 2);
    const peers = [...(element.parentElement?.children || [])].filter((peer) => peer.localName === tag);
    const alike = peers.filter((peer) => classes.every((token) => peer.classList.contains(token)));
    const numbered = classes.length === 0 || alike.length > 1;
    return { tag, id: null, classes, nth: numbered ? Math.max(1, peers.indexOf(element) + 1) : null };
  };
  const partOf = (node) =>
    node.id !== null
      ? "#" + escapeName(node.id)
      : escapeName(node.tag) + node.classes.map((token) => "." + escapeName(token)).join("") + (node.nth === null ? "" : ":nth-of-type(" + node.nth + ")");
  const pathTo = (target) => {
    const path = [];
    for (let element = target; element && element !== document.documentElement && path.length < DEPTH; element = element.parentElement) {
      const node = nodeOf(element);
      if (!node) return null;
      path.push(node);
      const selector = path.map(partOf).reverse().join(" > ");
      if (selector.length > SELECTOR) return null;
      if (path.length === 1 && node.id === null && node.classes.length === 0) continue;
      const found = document.querySelectorAll(selector);
      if (found.length === 1 && found[0] === target) return path;
    }
    return null;
  };

  const host = document.createElement("ardia-zap");
  host.style.cssText = "all:initial;display:block;position:fixed;inset:0;width:100%;height:100%;margin:0;padding:0;border:0;background:transparent;overflow:hidden;cursor:crosshair;z-index:2147483647";
  const outline = document.createElement("div");
  outline.style.cssText = "position:fixed;box-sizing:border-box;border:2px solid;border-radius:2px;pointer-events:none;display:none";
  outline.style.borderColor = styling ? "#0a84ff" : "#d93036";
  host.attachShadow({ mode: "closed" }).append(outline);

  const key = Symbol.for(name);
  const queue = [];
  const listeners = [];
  let waiting = null;
  let done = false;
  let point = null;
  let candidate = null;
  const deliver = (reply) => {
    if (waiting) {
      const answer = waiting;
      waiting = null;
      answer(reply);
    } else if (queue.length < 32) {
      queue.push(reply);
    }
  };
  const block = (event) => {
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  const listen = (type, handler) => {
    const trusted = (event) => {
      if (event.isTrusted) handler(event);
    };
    const options = { capture: true, passive: false };
    window.addEventListener(type, trusted, options);
    listeners.push([type, trusted, options]);
  };
  const leave = () => {
    if (done) return;
    done = true;
    for (const [type, handler, options] of listeners) window.removeEventListener(type, handler, options);
    host.remove();
    deliver({ kind: "left" });
  };
  const seen = (color) => {
    const alpha = color.includes("/") ? color.split("/")[1] : color.startsWith("rgba") ? color.split(",")[3] : "1";
    return Number.parseFloat(alpha) > 0.02;
  };
  const filled = (element) => {
    const style = getComputedStyle(element);
    return seen(style.backgroundColor) || style.backgroundImage !== "none";
  };
  const HOLDS = "img,picture,video,canvas,svg,iframe,input,textarea,select,button";
  const isEmptyFrame = (element) =>
    !element.matches(HOLDS) && !filled(element) && ![...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.data.trim());
  const aimed = (target) => {
    if (!styling) return target;
    for (let at = target; at && at !== document.body && at !== document.documentElement; at = at.parentElement) if (!isEmptyFrame(at)) return at;
    return target;
  };
  const under = () => {
    const found = point ? document.elementsFromPoint(point.x, point.y).find((element) => element !== host) : null;
    const target = found?.ownerSVGElement || found;
    return target && target !== document.documentElement && target !== document.body ? aimed(target) : null;
  };
  const update = () => {
    const target = under();
    const path = target ? pathTo(target) : null;
    candidate = path ? { kind: "pick", path } : null;
    if (!candidate) {
      outline.style.display = "none";
      return;
    }
    const box = target.getBoundingClientRect();
    Object.assign(outline.style, { display: "block", left: box.left + "px", top: box.top + "px", width: box.width + "px", height: box.height + "px" });
  };
  const scrollerAt = (element, event) => {
    for (let at = element; at && at !== document.body && at !== document.documentElement; at = at.parentElement) {
      const style = getComputedStyle(at);
      const down = event.deltaY !== 0 && at.scrollHeight > at.clientHeight && /auto|scroll/.test(style.overflowY);
      const across = event.deltaX !== 0 && at.scrollWidth > at.clientWidth && /auto|scroll/.test(style.overflowX);
      if (down || across) return at;
    }
    return null;
  };

  listen("pointermove", (event) => {
    point = { x: event.clientX, y: event.clientY };
    update();
  });
  for (const type of ["pointerdown", "pointerup", "mousedown", "mouseup", "auxclick", "dblclick", "contextmenu", "touchstart", "touchend", "dragstart"]) listen(type, block);
  listen("click", (event) => {
    block(event);
    if (event.button !== 0) return;
    point = { x: event.clientX, y: event.clientY };
    update();
    if (!candidate) return;
    deliver(candidate);
    candidate = null;
    outline.style.display = "none";
  });
  listen("wheel", (event) => {
    if (event.ctrlKey) return;
    const scroller = scrollerAt(under(), event);
    if (!scroller) return;
    block(event);
    scroller.scrollBy(event.deltaX, event.deltaY);
  });
  listen("keydown", (event) => {
    if (event.key !== "Escape") return;
    block(event);
    window.addEventListener("keyup", (up) => up.key === "Escape" && block(up), { capture: true, once: true });
    leave();
  });
  listen("scroll", () => requestAnimationFrame(() => done || update()));
  listen("resize", update);
  listen("pagehide", leave);

  Object.defineProperty(globalThis, key, {
    configurable: true,
    value: Object.freeze({
      leave,
      next: (wait) => {
        if (queue.length > 0) return Promise.resolve(queue.shift());
        if (done) return Promise.resolve({ kind: "left" });
        waiting?.({ kind: "idle" });
        return new Promise((resolve) => {
          waiting = resolve;
          if (wait > 0)
            setTimeout(() => {
              if (waiting !== resolve) return;
              waiting = null;
              resolve({ kind: "idle" });
            }, wait);
        });
      },
    }),
  });
  document.documentElement.append(host);
};
