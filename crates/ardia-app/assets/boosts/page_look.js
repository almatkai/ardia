(look) => {
  const KEY = Symbol.for("ardia.site.boost.look");
  const known = globalThis[KEY];
  if (known) {
    known.show(look);
    return;
  }
  if (!look) return;

  const MARK = "data-ardia-boost-look";
  const REST_MS = 400;
  const MAX_ELEMENTS = 6000;
  const LONG_TEXT = 140;
  const CARD_TEXT = 420;
  const TIGHT_PADDING = 10;
  const ICON_FONT = /icon|awesome|symbol|glyph|material/i;
  const CODE_FONT = /mono|consol|courier|menlo/i;
  const BUTTONS = 'button,[role="button"],input[type="submit"],input[type="button"],input[type="reset"],a[class*="btn"],a[class*="button"]';
  const FIELDS = 'input:not([type]),input[type="text"],input[type="search"],input[type="email"],input[type="password"],input[type="url"],input[type="tel"],input[type="number"],select,textarea';
  const APART = 'svg,canvas,iframe,pre,code,[contenteditable=""],[contenteditable="true"],[role="application"],[class*="monaco"],[class*="CodeMirror"],[class*="cm-editor"]';
  const PADS = [12, 8, 5, 0];

  const at = (part) => `[${MARK}~="${part}"]`;
  const wash = (percent) => `color-mix(in oklab,currentColor ${percent}%,transparent)`;
  const SYSTEM = 'system-ui,"Segoe UI",sans-serif';
  const SERIF = 'ui-serif,"New York",Georgia,serif';
  const LOOKS = {
    soft: { corner: 16, pill: 999, text: SYSTEM, title: SYSTEM, weight: 700, track: "-.022em", fill: 5, lift: true },
    night: { corner: 18, pill: 999, text: SYSTEM, title: SYSTEM, weight: 750, track: "-.028em", fill: 7, lift: true },
    paper: { corner: 3, pill: 3, text: SERIF, title: SERIF, weight: 600, track: "-.01em", fill: 0, lift: false },
  };
  const sheetFor = ({ corner, pill, text, title, weight, track, fill, lift }) => {
    const pads = PADS.map((pad) => {
      const round = Math.max(corner - pad, Math.min(corner, 4));
      const line = lift ? "" : `outline:1px solid ${wash(18)}!important;outline-offset:${Math.max(pad - 1, -1)}px!important;`;
      return `${at(`card-${pad}`)}{${line}border-radius:${round}px!important;box-shadow:0 0 0 ${pad}px ${wash(fill)}!important}
${at(`card-${pad}`)}:hover{box-shadow:0 0 0 ${pad}px ${wash(lift ? fill * 2 : 4)}!important}`;
    });
    return `${at("text")}{font-family:${text}!important;text-shadow:none!important}
${at("title")}{font-family:${title}!important;font-weight:${weight}!important;letter-spacing:${track}!important;line-height:1.25!important;text-wrap:balance;text-shadow:none!important}
${at("prose")}{line-height:1.65!important;text-wrap:pretty}
${at("card")}{background:${wash(fill)}!important;border-color:transparent!important;transition:box-shadow .16s ease-out,background-color .16s ease-out!important}
${at("card")}:hover{background:${wash(lift ? fill * 2 : 4)}!important}
${pads.join("\n")}
${lift ? `${at("tight")}{clip-path:inset(4px round ${corner}px)}` : ""}
${at("media")}{border-radius:${Math.min(corner, 12)}px!important}
${at("panel")}{border-radius:${corner}px!important}
${at("button")}{border-radius:${pill}px!important;box-shadow:none!important;text-shadow:none!important;transition:filter .12s ease-out!important}
${at("button")}:hover{filter:brightness(1.08)}
${at("flat")}{background-image:none!important}
${at("field")}{border:1px solid ${wash(22)}!important;border-radius:${Math.min(corner, 12)}px!important;box-shadow:none!important}
${at("field")}:focus{outline:2px solid ${wash(55)}!important;outline-offset:1px!important}
${at("tab")}{border-radius:${Math.min(pill, 10)}px!important;text-decoration:none!important;text-shadow:none!important;transition:background-color .12s ease-out!important}
${at("tab")}:hover{background-color:${wash(10)}!important}
@media (prefers-reduced-motion:reduce){[${MARK}]{transition:none!important}}`;
  };

  const sheet = new CSSStyleSheet();
  const still = new CSSStyleSheet();
  still.replaceSync("*,*::before,*::after{transition:none!important}");
  still.disabled = true;
  let shown = null;
  let timer = 0;

  const alphaOf = (color) => {
    if (color === "transparent") return 0;
    const parts = color.match(/-?[\d.]+(?:e-?\d+)?%?/g) || [];
    if (color.includes("/")) return Number.parseFloat(parts.at(-1));
    return color.startsWith("rgba") ? Number.parseFloat(parts[3]) : 1;
  };
  const isFilled = (style) => alphaOf(style.backgroundColor) > 0.05 || style.backgroundImage !== "none";
  const hasEdge = (style) =>
    ["Top", "Right", "Bottom", "Left"].every(
      (side) => style[`border${side}Width`] !== "0px" && style[`border${side}Style`] !== "none" && alphaOf(style[`border${side}Color`]) > 0.05,
    );
  const isRound = (style) => Number.parseFloat(style.borderTopLeftRadius) > 8 || style.borderTopLeftRadius.endsWith("%");
  const ownText = (element) => {
    let text = "";
    for (const node of element.childNodes) if (node.nodeType === 3) text += node.data;
    return text.trim();
  };

  const isBrief = (text) => {
    const length = text.replace(/\s+/g, " ").trim().length;
    return length > 0 && length < CARD_TEXT;
  };
  const touches = (a, b) =>
    Math.abs(a.top - b.top) < 6 && Math.abs(a.bottom - b.bottom) < 6 && Math.min(Math.abs(a.right - b.left), Math.abs(b.right - a.left)) < 3;
  const isStacked = (element, box) =>
    [element.previousElementSibling, element.nextElementSibling].some((other) => {
      const near = other?.getBoundingClientRect();
      return near && near.height > 0 && near.width > box.width * 0.9 && Math.min(Math.abs(near.top - box.bottom), Math.abs(box.top - near.bottom)) < 2;
    });
  const findJoined = (seen) => {
    const fields = seen.filter(({ element }) => element.matches(FIELDS));
    const buttons = seen.filter(({ element }) => element.matches(BUTTONS));
    const joined = new Set();
    for (const field of fields) {
      for (const button of buttons) {
        if (!touches(field.box, button.box)) continue;
        joined.add(field.element);
        joined.add(button.element);
      }
    }
    return joined;
  };

  const playerRoots = () => {
    const roots = new Set();
    for (const video of document.querySelectorAll("video")) {
      const size = video.getBoundingClientRect();
      let root = video;
      while (root.parentElement && root.parentElement !== document.body) {
        const box = root.parentElement.getBoundingClientRect();
        if (box.width > size.width * 1.1 || box.height > size.height * 1.25) break;
        root = root.parentElement;
      }
      roots.add(root);
    }
    return roots;
  };

  const survey = () => {
    const players = playerRoots();
    const seen = [];
    const visit = (element, depth) => {
      if (seen.length >= MAX_ELEMENTS || depth > 60) return;
      if (players.has(element) || element.matches(APART)) return;
      const style = getComputedStyle(element);
      if (style.display === "none") return;
      const box = element.getBoundingClientRect();
      if (style.display !== "contents" && style.visibility === "visible" && box.width > 0 && box.height > 0) seen.push({ element, style, box });
      for (const child of element.children) visit(child, depth + 1);
    };
    for (const child of document.body.children) visit(child, 0);
    return seen;
  };

  const roomAround = (box, element) => {
    let room = Math.min(box.left, innerWidth - box.right);
    for (let holder = element.parentElement; holder && holder !== document.body; holder = holder.parentElement) {
      const { overflowX, overflowY } = getComputedStyle(holder);
      if (overflowX === "visible" && overflowY === "visible") continue;
      const edge = holder.getBoundingClientRect();
      room = Math.min(room, box.left - edge.left, box.top - edge.top);
      break;
    }
    return room;
  };
  const gapBetween = (boxes) => {
    let gap = Number.POSITIVE_INFINITY;
    for (let index = 1; index < boxes.length; index += 1) {
      const [a, b] = [boxes[index - 1], boxes[index]];
      const across = b.left - a.right;
      const down = b.top - a.bottom;
      gap = Math.min(gap, Math.max(across, down));
    }
    return gap;
  };
  const findCards = (seen) => {
    const families = new Map();
    for (const item of seen) {
      const { element, box, style } = item;
      if (box.width < 100 || box.height < 72 || box.width > innerWidth * 0.6) continue;
      if (/^(?:TD|TR|TH|TBODY|THEAD|IMG|PICTURE|VIDEO|INPUT|TEXTAREA|SELECT|BUTTON|P|SPAN|H[1-6])$/.test(element.tagName)) continue;
      if (style.position === "fixed" || style.position === "sticky" || style.display === "inline") continue;
      const parent = element.parentElement;
      const kin = `${element.tagName}.${element.classList[0] || ""}`;
      if (!families.has(parent)) families.set(parent, new Map());
      const groups = families.get(parent);
      if (!groups.has(kin)) groups.set(kin, []);
      groups.get(kin).push(item);
    }
    const cards = new Map();
    for (const groups of families.values()) {
      for (const items of groups.values()) {
        if (items.length < 3) continue;
        const widths = items.map(({ box }) => box.width).sort((a, b) => a - b);
        const usual = widths[widths.length >> 1];
        const alike = items.filter(({ box }) => Math.abs(box.width - usual) < usual * 0.15);
        const rich = alike.filter(({ element }) => element.querySelector("img,picture,video,[style*='background-image']") && isBrief(element.textContent));
        if (rich.length < 3 || rich.length < alike.length * 0.6) continue;
        const gap = gapBetween(rich.map(({ box }) => box));
        if (gap < -1) continue;
        for (const { element, box, style } of rich) {
          const room = Math.min(gap / 2 - 1, roomAround(box, element));
          const inner = Math.min(Number.parseFloat(style.paddingLeft), Number.parseFloat(style.paddingRight));
          const pad = PADS.find((size) => size <= Math.max(room, 0));
          cards.set(element, `card-${pad}${gap < 4 && inner >= TIGHT_PADDING ? " tight" : ""}`);
        }
      }
    }
    for (const element of [...cards.keys()]) {
      for (let holder = element.parentElement; holder; holder = holder.parentElement) {
        if (cards.has(holder)) {
          cards.delete(element);
          break;
        }
      }
    }
    return cards;
  };

  const partsOf = ({ element, style, box }, cards, joined) => {
    const parts = [];
    const put = (part) => parts.push(part);
    const icon = ICON_FONT.test(style.fontFamily);
    const text = ownText(element);
    const button = element.matches(BUTTONS);
    const field = element.matches(FIELDS);
    if ((text || button || field) && !icon && !CODE_FONT.test(style.fontFamily)) put("text");
    if (/^H[1-4]$/.test(element.tagName) && !icon) put("title");
    if (/^(?:P|LI|DD|BLOCKQUOTE)$/.test(element.tagName) && text.length > LONG_TEXT) put("prose");
    if (cards.has(element)) {
      put("card");
      put(cards.get(element));
      return parts;
    }
    if (joined.has(element)) return parts;
    if (field) {
      if (box.height >= 20 && box.width >= 60 && (isFilled(style) || hasEdge(style))) put("field");
      return parts;
    }
    if (button) {
      const holdsText = element.value || element.textContent.trim();
      if (holdsText && box.height >= 20 && box.height <= 72 && (isFilled(style) || hasEdge(style))) {
        put("button");
        if (style.backgroundImage.includes("gradient(") && !style.backgroundImage.includes("url(") && alphaOf(style.backgroundColor) > 0.5) put("flat");
      }
      return parts;
    }
    if (element.tagName === "IMG" || element.tagName === "VIDEO") {
      if (box.width >= 72 && box.height >= 72 && box.width < innerWidth * 0.9 && !isRound(style) && !/\.svg|logo/i.test(element.currentSrc || "")) put("media");
      return parts;
    }
    if (element.tagName === "A") {
      const top = box.top + scrollY;
      if (text && style.borderBottomWidth === "0px" && text.length < 32 && top < 220 && box.height < 72 && element.closest('nav,header,[role="navigation"],[id*="nav" i],[class*="nav" i],[id*="menu" i],[class*="menu" i]')) put("tab");
      return parts;
    }
    const block = style.display !== "inline" && !/^(?:TR|TD|TH|TBODY|THEAD|TABLE)$/.test(element.tagName);
    const inset = box.left > 8 && box.right < innerWidth - 8;
    if (block && inset && box.width >= 120 && box.height >= 56 && !isRound(style) && (alphaOf(style.backgroundColor) > 0.05 || hasEdge(style)) && !isStacked(element, box)) put("panel");
    return parts;
  };

  const clearMarks = () => {
    for (const element of document.querySelectorAll(`[${MARK}]`)) element.removeAttribute(MARK);
  };
  const measure = () => {
    timer = 0;
    if (!shown || !document.body) return;
    still.disabled = false;
    sheet.disabled = true;
    const seen = survey();
    const cards = findCards(seen);
    const joined = findJoined(seen);
    const marks = seen.map((item) => partsOf(item, cards, joined).join(" "));
    sheet.disabled = false;
    seen.forEach(({ element }, index) => {
      const mark = marks[index];
      if ((element.getAttribute(MARK) || "") === mark) return;
      if (mark) element.setAttribute(MARK, mark);
      else element.removeAttribute(MARK);
    });
    getComputedStyle(document.body).color;
    for (const { element } of seen) getComputedStyle(element).backgroundColor;
    still.disabled = true;
  };
  const later = () => {
    if (!timer && shown) timer = setTimeout(measure, REST_MS);
  };
  const watcher = new MutationObserver(later);
  const EVENTS = ["load", "resize"];

  const begin = () => {
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet, still];
    watcher.observe(document, { subtree: true, childList: true });
    document.addEventListener("DOMContentLoaded", measure);
    for (const name of EVENTS) addEventListener(name, later);
    measure();
  };
  const end = () => {
    clearTimeout(timer);
    timer = 0;
    watcher.disconnect();
    document.removeEventListener("DOMContentLoaded", measure);
    for (const name of EVENTS) removeEventListener(name, later);
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((other) => other !== sheet && other !== still);
    clearMarks();
  };
  const show = (next) => {
    const wanted = Object.hasOwn(LOOKS, next || "") ? next : null;
    const was = shown;
    if (wanted === was) return;
    shown = wanted;
    if (wanted) sheet.replaceSync(sheetFor(LOOKS[wanted]));
    if (wanted && !was) begin();
    else if (!wanted && was) end();
  };
  Object.defineProperty(globalThis, KEY, { value: Object.freeze({ show, sheets: [sheet, still] }) });
  show(look);
}
