(spec) => {
  const KEY = Symbol.for("ardia.site.boost.paint");
  const known = globalThis[KEY];
  if (known) {
    known.show(spec);
    return;
  }
  const ASK = "ardia-boost-paint";
  const asked = new CustomEvent(ASK, { cancelable: true, detail: JSON.stringify(spec) });
  if (!document.dispatchEvent(asked) || !spec) return;

  const SWEEP_MS = 1200;
  const BATCH_MS = 60;
  const MAX_INLINE = 800;
  const SURFACES = ["background-color"];
  const INKS = [
    "color",
    "fill",
    "stroke",
    "caret-color",
    "-webkit-text-fill-color",
    "text-decoration-color",
  ];
  const EDGES = [
    "border-top-color",
    "border-right-color",
    "border-bottom-color",
    "border-left-color",
    "border-block-start-color",
    "border-block-end-color",
    "border-inline-start-color",
    "border-inline-end-color",
    "outline-color",
    "column-rule-color",
  ];
  const EDGE_SHORTHANDS = [
    ["border", ["border-color"]],
    ["border-top", ["border-top-color"]],
    ["border-right", ["border-right-color"]],
    ["border-bottom", ["border-bottom-color"]],
    ["border-left", ["border-left-color"]],
    ["outline", ["outline-color"]],
  ];
  const KEYWORDS = new Set([
    "none",
    "auto",
    "inherit",
    "initial",
    "unset",
    "revert",
    "revert-layer",
    "transparent",
    "currentcolor",
    "context-fill",
    "context-stroke",
  ]);
  const LITERAL = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\((?:[^()]|\([^()]*\))*\)|(?<![\w-])(?:white|black|whitesmoke|snow|ivory|gr[ae]y|silver|gainsboro|lightgr[ae]y|darkgr[ae]y|dimgr[ae]y)(?![\w-])/gi;
  const INLINE = /(?:^|;)\s*(background-color|background|color|fill|stroke|border(?:-(?:top|right|bottom|left))?(?:-color)?)\s*:\s*([^;]+)/gi;
  const MEASURE_MS = 2500;
  const MAX_TEXTS = 4000;
  const PICTURE = "img,video,canvas";
  const PHOTOS = 'img:where(:not([src*=".svg"],[src^="data:image/svg"])),video';
  const INK_MARK = "data-ardia-boost-ink";
  const PART_MARK = "data-ardia-boost-part";
  const SOLID_MARK = "data-ardia-boost-solid";
  const BEHIND_MARK = "data-ardia-boost-behind";
  const BAND_MARK = "data-ardia-boost-band";
  const PAINTED = "ardia-boost-painted";
  const OVERLAYS = [
    `[${SOLID_MARK}]`,
    "dialog",
    "[popover]",
    '[aria-modal="true"]',
    '[role="dialog"]',
    '[role="alertdialog"]',
    '[role="menu"]',
    '[role="listbox"]',
    '[role="tooltip"]',
  ].join(",");
  const PLATES = 'button,[role="button"],[class*="btn"],[class*="button"],input,select,textarea,summary';
  const SOURCE = "--ab-from-";
  const OWN = [
    ["--ab-ea", 1],
    ["--ab-least", 0],
    ["--ab-most", 1],
  ]
    .map(([name, value]) => `@property ${name}{syntax:"<number>";inherits:false;initial-value:${value}}`)
    .join("");
  const FOREMOST = "#ab#ab#ab#ab";
  const MAX_ELEMENTS = 6000;
  const GLOWS = "#cinematics-container,#cinematics{mix-blend-mode:lighten}";

  const ACCENT = "clamp(0,c*50 - 11,1)";
  const OPEN = "clamp(0,l*var(--ab-oa) + var(--ab-ob),1)";
  const lightness = {
    surface:
      `calc(max(min(l,var(--ab-lo) + (1 - l)*.5)*(1 - var(--ab-sh)*l) + var(--ab-up)*clamp(0,(.42 - l)*5,1),var(--ab-su) - l*.35)*(1 + var(--ab-sm)*(1 - ${ACCENT})) + var(--ab-al)*${ACCENT})`,
    ink: `calc((max(l,var(--ab-hi) - l*.35) - var(--ab-ink)*clamp(0,var(--ab-ix) - l,.4)*clamp(0,(l - var(--ab-ik))*8,1) - var(--ab-id)*max(0,l - .8))*(1 + var(--ab-im)*${OPEN}) + var(--ab-il)*${OPEN}*(1 - ${ACCENT}) + (var(--ab-al) + var(--ab-ai))*${ACCENT})`,
    edge: `calc((min(l,var(--ab-lo) + .12 + (1 - l)*.5)*(1 - var(--ab-sh)*l) + var(--ab-up)*clamp(0,(.42 - l)*5,1))*(1 + var(--ab-sm)*(1 - ${ACCENT})) + var(--ab-al)*${ACCENT})`,
  };
  const holding = (part) => `c*.25*clamp(var(--ab-${part}g),c*100 - 1.2,1)*(1 + var(--ab-ac)*${ACCENT})`;
  const ground = `max(${holding("g")},(var(--ab-c0) + var(--ab-c1)*l)*(1 - ${ACCENT}*var(--ab-ao)))`;
  const chroma = {
    surface: ground,
    ink: `max(${holding("i")},var(--ab-ct)*${OPEN}*(1 - ${ACCENT}*var(--ab-ao)))`,
    edge: ground,
  };
  const hueOf = (part) => {
    const target = `(var(--ab-${part}h) + ${ACCENT}*(var(--ab-ah) - var(--ab-${part}h)))`;
    const hold = `(var(--ab-${part}n) + clamp(0,c*7.5 - .9,1)*(var(--ab-ar) - var(--ab-${part}n)))`;
    return `calc(${target} + ${hold}*(mod(h - ${target} + 540,360) - 180))`;
  };
  const hues = { surface: hueOf("g"), ink: hueOf("i"), edge: hueOf("g") };
  const KEPT = "clamp(0,max(l - var(--ab-bl,1),var(--ab-bl,1) - l,(c - var(--ab-bc,0))*.5)*10 - .3,1)";
  const alphas = {
    surface: `calc(alpha*var(--ab-ea,1)*(1 - var(--ab-on,0)*(1 - clamp(var(--ab-least,0),${KEPT},var(--ab-most,1)))))`,
    ink: "alpha",
    edge: "alpha",
  };
  const paint = (role, color, alpha = alphas[role]) =>
    `oklch(from oklab(from ${color} l calc(a*4) calc(b*4)/alpha) ${lightness[role]} ${chroma[role]} ${hues[role]}/${alpha})`;

  const toLinear = (l, c, hue) => {
    const angle = (hue * Math.PI) / 180;
    const a = c * Math.cos(angle);
    const b = c * Math.sin(angle);
    const x = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const y = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const z = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return [
      4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
      -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
      -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
    ];
  };
  const roomFor = (l, hue) => {
    let low = 0;
    let high = 0.4;
    for (let step = 0; step < 18; step += 1) {
      const middle = (low + high) / 2;
      const fits = toLinear(l, middle, hue).every((part) => part >= -0.0005 && part <= 1.0005);
      if (fits) low = middle;
      else high = middle;
    }
    return low;
  };
  const oklabHue = (hue) => {
    const channel = (n) => {
      const k = (n + hue / 30) % 12;
      const value = 0.5 - 0.5 * Math.max(-1, Math.min(k - 3, 9 - k, 1));
      return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    };
    const [r, g, b] = [channel(0), channel(8), channel(4)];
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
    const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    return ((Math.atan2(bb, a) * 180) / Math.PI + 360) % 360;
  };

  const PLAIN = { tint: null, light: 100, saturation: 100 };
  const settings = ({ tint, dark, darkAlready, background, text, accents }) => {
    const parts = [background, text, accents].map((part) => part || PLAIN);
    const [ground, ink, accent] = parts.map((part) => part.tint || tint || null);
    const [ownInk, ownAccent] = [parts[1].tint, parts[2].tint];
    const [groundLight, inkLight, accentLight] = parts.map((part) => part.light / 100 - 1);
    const hues = [ground, ink, accent].map((part) => part && oklabHue(part.hue));
    const anyHue = hues.find((hue) => hue !== null) ?? 0;
    const [groundHue, inkHue, accentHue] = hues.map((hue) => hue ?? hues[2] ?? anyHue);
    const strength = ground ? ground.strength : 0;
    const inkStrength = ink ? ink.strength : 0;
    const night = dark || darkAlready;
    const scale = groundLight * (groundLight < 0 ? 0.8 : night ? 1.5 : 1);
    const lift = 0.07 * strength;
    const depth = background?.tint ? 0.85 : 0.55;
    const deep = roomFor(Math.min(0.2 * (1 + scale), 0.6), groundHue) * depth * strength;
    const pale = roomFor(Math.min(0.92 * (1 + scale), 0.92), groundHue) * (0.95 + 0.3 * Math.min(scale, 0)) * strength;
    const slope = dark && background?.tint ? 0 : (pale - deep) / 0.8;
    const guarded = Boolean(ownInk) || inkLight !== 0 || scale !== 0;
    let inkPull = night ? -0.5 * inkStrength : 0.22 * Math.max(inkStrength, strength);
    let inkLift = inkLight * 0.7;
    if (ownInk) {
      inkPull = (dark ? 0.15 : darkAlready ? -0.5 : -0.75) * inkStrength;
    }
    if (night && scale > 0) inkLift += scale * 0.15;
    return {
      "--ab-lo": dark ? 0.19 + lift : 2,
      "--ab-hi": dark ? 0.95 : -1,
      "--ab-su": -1,
      "--ab-mlo": 2,
      "--ab-mhi": dark ? 0.95 : -1,
      "--ab-up": lift,
      "--ab-sh": 0.1 * strength,
      "--ab-sm": scale,
      "--ab-ink": inkPull,
      "--ab-ix": ownInk && !night ? 0.5 : 0.75,
      "--ab-ik": darkAlready ? 0.42 : -1,
      "--ab-id": ownInk && darkAlready ? 0.6 * inkStrength : 0,
      "--ab-im": night ? 0 : 1.5 * Math.min(scale, 0) - (ownInk ? 0.12 * strength : 0),
      "--ab-il": inkLift,
      "--ab-oa": !guarded || dark ? 0 : darkAlready ? 10 : -10,
      "--ab-ob": !guarded || dark ? 1 : darkAlready ? -3 : 9,
      "--ab-gg": ground ? 1 : 0,
      "--ab-ig": ink ? 1 : 0,
      "--ab-c0": ground ? deep - slope * 0.12 : 0,
      "--ab-c1": ground ? slope : 0,
      "--ab-ct": (ownInk ? 0.2 : 0.045) * inkStrength,
      "--ab-gn": ground ? 0 : 1,
      "--ab-in": ink ? 0 : 1,
      "--ab-ih": inkHue,
      "--ab-ah": accentHue,
      "--ab-ar": ownAccent ? Math.max(0, 1 - 6 * accent.strength) : accent ? Math.max(0.2, 1 - 4 * accent.strength) : 1,
      "--ab-ac": ownAccent ? accent.strength * 1.1 - 0.7 : 0,
      "--ab-al": accentLight * 0.4,
      "--ab-ai": ownAccent && !night ? -0.05 : 0,
      "--ab-ao": background?.tint || ownInk || ownAccent ? 1 : 0,
      "--ab-gh": groundHue,
    };
  };

  const SEPIA = [0.6755, 0.6015, 0.469];
  const turned = (degrees) => {
    const angle = (degrees * Math.PI) / 180;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const [r, g, b] = SEPIA;
    return [
      (0.213 + cos * 0.787 - sin * 0.213) * r + (0.715 - cos * 0.715 - sin * 0.715) * g + (0.072 - cos * 0.072 + sin * 0.928) * b,
      (0.213 - cos * 0.213 + sin * 0.143) * r + (0.715 + cos * 0.285 + sin * 0.14) * g + (0.072 - cos * 0.072 - sin * 0.283) * b,
      (0.213 - cos * 0.213 - sin * 0.787) * r + (0.715 - cos * 0.715 + sin * 0.715) * g + (0.072 + cos * 0.928 + sin * 0.072) * b,
    ];
  };
  const wheelHue = ([r, g, b]) => ((Math.atan2(Math.sqrt(3) * (g - b), 2 * r - g - b) * 180) / Math.PI + 360) % 360;
  const turnTo = (hue) => {
    let best = 0;
    let least = 360;
    for (let degrees = 0; degrees < 360; degrees += 3) {
      const away = Math.abs(((wheelHue(turned(degrees)) - hue + 540) % 360) - 180);
      if (away < least) [best, least] = [degrees, away];
    }
    return best;
  };
  const pictureFilter = ({ tint, light, saturation }) => {
    const steps = [];
    if (saturation !== 100) steps.push(`saturate(${saturation}%)`);
    if (tint) {
      const turn = turnTo(tint.hue);
      const amount = Number(tint.strength.toFixed(3));
      steps.push(`hue-rotate(${-turn}deg) sepia(${amount}) hue-rotate(${turn}deg)`);
      steps.push(`saturate(${Number((1 + 1.4 * amount ** 2).toFixed(3))})`);
    }
    if (light !== 100) steps.push(`brightness(${light}%)`);
    return steps.join(" ");
  };

  const closing = (value, open) => {
    let depth = 0;
    for (let at = open; at < value.length; at += 1) {
      if (value[at] === "(") depth += 1;
      else if (value[at] === ")" && (depth -= 1) === 0) return at + 1;
    }
    return value.length;
  };
  const split = (value, gap = /\s/) => {
    const parts = [];
    let from = 0;
    let at = 0;
    while (at < value.length) {
      if (value[at] === "(") at = closing(value, at);
      else if (gap.test(value[at])) {
        if (at > from) parts.push(value.slice(from, at));
        at += 1;
        from = at;
      } else at += 1;
    }
    if (at > from) parts.push(value.slice(from));
    return parts;
  };
  const oneVariable = (value) => {
    const text = value.trim();
    return text.startsWith("var(") && closing(text, 3) === text.length;
  };
  let variables = new Map();
  const holdsColor = (variable) => {
    const name = variable.slice(4).match(/^\s*(--[^\s,)]+)/)?.[1];
    if (!name || name.startsWith("--ab-")) return false;
    if (!variables.has(name)) {
      const element = [document.documentElement, document.body].find(
        (candidate) => candidate && getComputedStyle(candidate).getPropertyValue(name),
      );
      const value = element && getComputedStyle(element).getPropertyValue(name).trim();
      variables.set(name, Boolean(value) && !KEYWORDS.has(value) && CSS.supports("color", value));
    }
    return variables.get(name);
  };
  const recolored = (role, value) => {
    const text = value.trim();
    if (!text || text.includes("--ab-")) return null;
    if (KEYWORDS.has(text.toLowerCase())) return text;
    return paint(role, text);
  };
  const swapped = (role, value) => {
    let out = "";
    let at = 0;
    while (at < value.length) {
      const open = value.indexOf("var(", at);
      const stop = open < 0 ? value.length : open;
      out += value.slice(at, stop).replace(LITERAL, (color) => paint(role, color));
      if (open < 0) break;
      at = closing(value, open + 3);
      const variable = value.slice(open, at);
      out += holdsColor(variable) ? paint(role, variable) : variable;
    }
    return out;
  };
  const trailingColor = (value) => {
    const parts = split(value);
    const colors = parts.filter((part) => part.startsWith("var(") || part.search(LITERAL) === 0);
    const lined = parts.some((part) => /^(?:solid|dashed|dotted|double|inset|outset|groove|ridge)$/i.test(part));
    return lined && colors.length && parts.length === 3 ? colors.at(-1) : null;
  };
  const shorthandBackground = (value) => {
    const parts = split(value, /[\s,]/);
    const images = parts.filter((part) => /^[a-z-]*gradient\(/i.test(part));
    const color = parts.filter(
      (part) => (part.startsWith("var(") && (parts.length === 1 || holdsColor(part))) || part.search(LITERAL) === 0 || (parts.length === 1 && !images.length && CSS.supports("color", part)),
    );
    const out = [];
    if (color.length === 1) out.push(["background-color", recolored("surface", color[0])]);
    if (images.length && !value.includes("url(")) {
      const image = images.join(",");
      const next = swapped("surface", image);
      if (next !== image) out.push(["background-image", next]);
    }
    return out.filter(([, next]) => next);
  };

  let folder = document.baseURI;
  const anchored = (value) =>
    value.replace(/url\((["']?)(?!data:|#)([^"')]+)\1\)/g, (whole, _quote, path) =>
      URL.canParse(path, folder) ? `url("${new URL(path, folder).href}")` : whole,
    );
  const annotated = (text) => {
    let out = "";
    let from = 0;
    for (const match of text.matchAll(/(?<=[;{\s}])(background|border(?:-(?:top|right|bottom|left|color))?)\s*:/gi)) {
      const start = match.index + match[0].length;
      if (match.index < from) continue;
      let end = start;
      while (end < text.length && text[end] !== ";" && text[end] !== "}") {
        end = text[end] === "(" ? closing(text, end) : end + 1;
      }
      const value = text.slice(start, end).replace(/\s*!important\s*$/i, "");
      if (!value.includes("var(") || value.includes("url(")) continue;
      out += `${text.slice(from, match.index)}${SOURCE}${match[1].toLowerCase()}:${value};`;
      from = match.index;
    }
    return out + text.slice(from);
  };
  const declarations = (style) => {
    const written = (name) => style.getPropertyValue(name) || style.getPropertyValue(`${SOURCE}${name}`).trim();
    const out = [];
    const put = (name, value, from) => {
      if (value) out.push(`${name}:${value}${style.getPropertyPriority(from) ? "!important" : ""}`);
    };
    const each = (names, role) => {
      for (const name of names) {
        const value = style.getPropertyValue(name);
        if (value) put(name, recolored(role, value), name);
      }
    };
    each(SURFACES, "surface");
    each(INKS, "ink");
    each(EDGES, "edge");
    const background = written("background");
    if (background.includes("var(") && !style.getPropertyValue("background-color")) {
      for (const [name, value] of shorthandBackground(background)) put(name, value, "background");
    }
    for (const [shorthand, names] of EDGE_SHORTHANDS) {
      const value = written(shorthand);
      if (!value || !value.includes("var(")) continue;
      const color = trailingColor(value);
      if (color) for (const name of names) put(name, paint("edge", color), shorthand);
    }
    const borderColor = written("border-color");
    if (borderColor.includes("var(") && !style.getPropertyValue("border-top-color")) {
      if (oneVariable(borderColor)) put("border-color", paint("edge", borderColor), "border-color");
    }
    const image = style.getPropertyValue("background-image");
    if (image) put("background-image", image.includes("url(") ? anchored(image) : swapped("surface", image), "background-image");
    const shadow = style.getPropertyValue("box-shadow");
    if (shadow) put("box-shadow", swapped("edge", shadow), "box-shadow");
    if (/url\(/.test(style.getPropertyValue("mask-image") || style.getPropertyValue("mask"))) {
      put("--ab-lo", "var(--ab-mlo)", "mask-image");
      put("--ab-su", "var(--ab-mhi)", "mask-image");
    }
    for (const name of style) {
      if (!name.startsWith("--") || name.startsWith("--ab-") || !/gradient|shadow/.test(name)) continue;
      const value = style.getPropertyValue(name);
      const next = swapped(name.includes("shadow") ? "edge" : "surface", value);
      if (next !== value) put(name, next, name);
    }
    return out.join(";");
  };

  const prelude = (rule) => {
    if (rule instanceof CSSMediaRule) return `@media ${rule.media.mediaText}`;
    if (rule instanceof CSSSupportsRule) return `@supports ${rule.conditionText}`;
    if (rule instanceof CSSContainerRule) return `@container ${rule.conditionText}`;
    if (rule instanceof CSSLayerBlockRule) return `@layer ${rule.name}`;
    if (globalThis.CSSScopeRule && rule instanceof CSSScopeRule) {
      return `@scope${rule.start ? ` (${rule.start})` : ""}${rule.end ? ` to (${rule.end})` : ""}`;
    }
    return null;
  };

  const mirrored = (rules, out, unread) => {
    for (const rule of rules) {
      if (rule instanceof CSSStyleRule) {
        const own = declarations(rule.style);
        if (!rule.cssRules.length) {
          if (own) out.push(`${rule.selectorText}{${own}}`);
          continue;
        }
        const nested = [];
        mirrored(rule.cssRules, nested, unread);
        if (own || nested.length) out.push(`${rule.selectorText}{${own}${own && ";"}${nested.join("\n")}}`);
        continue;
      }
      if (globalThis.CSSNestedDeclarations && rule instanceof CSSNestedDeclarations) {
        const own = declarations(rule.style);
        if (own) out.push(`&{${own}}`);
        continue;
      }
      if (rule instanceof CSSImportRule) {
        const inner = [];
        const outer = folder;
        read(rule.styleSheet, inner, unread, URL.canParse(rule.href, outer) ? new URL(rule.href, outer).href : rule.href);
        folder = outer;
        if (!inner.length) continue;
        let text = inner.join("\n");
        if (rule.layerName !== null && rule.layerName !== undefined) text = `@layer ${rule.layerName}{${text}}`;
        if (rule.media.mediaText) text = `@media ${rule.media.mediaText}{${text}}`;
        out.push(text);
        continue;
      }
      const head = prelude(rule);
      if (head === null) continue;
      const inner = [];
      mirrored(rule.cssRules, inner, unread);
      if (inner.length) out.push(`${head}{${inner.join("\n")}}`);
    }
  };

  const fetched = new Map();
  const sources = new WeakMap();
  const isLossy = (rules) => {
    for (const rule of rules) {
      if (rule.style && rule.style.cssText.includes("-color: ;")) return true;
      if (rule.cssRules && rule.cssRules.length && isLossy(rule.cssRules)) return true;
    }
    return false;
  };
  const constructed = (text) => {
    const copy = new CSSStyleSheet();
    copy.replaceSync(annotated(text));
    return copy;
  };
  const sourceOf = (sheet, rules, unread) => {
    const kept = sources.get(sheet);
    if (kept && kept.size === rules.length) return kept.rules;
    let found = rules;
    if ([...rules].some((rule) => rule instanceof CSSImportRule) || !isLossy(rules)) return rules;
    const owner = sheet.ownerNode;
    if (sheet.href) {
      if (!fetched.has(sheet.href) && !refused.has(sheet.href)) {
        unread.add(sheet.href);
        return rules;
      }
      found = fetched.get(sheet.href)?.cssRules || rules;
    } else if (owner instanceof HTMLStyleElement) {
      found = constructed(owner.textContent).cssRules;
    }
    if (found.length !== rules.length) found = rules;
    sources.set(sheet, { size: rules.length, rules: found });
    return found;
  };
  function read(sheet, out, unread, href) {
    let rules = null;
    try {
      rules = sheet && sheet.cssRules;
    } catch (error) {
      rules = null;
    }
    folder = (sheet && sheet.href) || href || document.baseURI;
    if (rules) {
      mirrored(sheet.href || sheet.ownerNode ? sourceOf(sheet, rules, unread) : rules, out, unread);
      return;
    }
    const url = (sheet && sheet.href) || href;
    if (!url) return;
    const copy = fetched.get(url);
    if (copy) mirrored(copy.cssRules, out, unread);
    else unread.add(url);
  }

  const mirrors = new WeakMap();
  const waiting = new Set();
  const refused = new Set();
  let shown = spec;
  let timer = 0;
  let remeasure = 0;
  let due = false;
  let sweeper = 0;
  const roots = new Set([document]);
  const inlineSheets = new WeakMap();
  const base = new CSSStyleSheet();
  const pictures = new CSSStyleSheet();

  const ask = (url) => {
    if (waiting.has(url) || refused.has(url)) return;
    waiting.add(url);
    fetch(url, { credentials: "omit", cache: "force-cache" })
      .then((reply) => (reply.ok ? reply.text() : Promise.reject(new Error("refused"))))
      .then((text) => {
        fetched.set(url, constructed(text));
      })
      .catch(() => {
        refused.add(url);
        measured = 0;
      })
      .finally(() => {
        waiting.delete(url);
        later();
      });
  };

  const sizeOf = (sheet) => {
    try {
      return sheet.cssRules.length;
    } catch (error) {
      return fetched.has(sheet.href) ? -2 : -1;
    }
  };

  const mirrorOf = (sheet) => {
    const size = sizeOf(sheet);
    const kept = mirrors.get(sheet);
    if (kept && kept.size === size) return kept.sheet;
    const out = [];
    const unread = new Set();
    read(sheet, out, unread);
    unread.forEach(ask);
    const made = kept ? kept.sheet : new CSSStyleSheet({ media: sheet.media.mediaText });
    made.replaceSync(out.join("\n"));
    tell();
    mirrors.set(sheet, { sheet: made, size: unread.size ? -3 : size });
    ours.add(made);
    return made;
  };
  const ours = new WeakSet([base, pictures]);

  const quote = (value) => `"${value.replace(/["\\]/g, "\\$&").replace(/\n/g, "\\a ")}"`;
  const inlineRules = (root) => {
    const seen = new Set();
    const out = [];
    for (const element of root.querySelectorAll("[style],[bgcolor],[fill],[stroke],font[color]")) {
      if (seen.size > MAX_INLINE) break;
      const style = element.getAttribute("style");
      if (style) {
        for (const match of style.matchAll(INLINE)) {
          if (seen.has(match[0])) continue;
          seen.add(match[0]);
          const name = match[1].toLowerCase();
          const value = match[2].replace(/\s*!important\s*$/i, "");
          const text = quote(match[0]);
          const selector = match[0].startsWith(";") ? `[style*=${text}]` : `[style^=${text}]`;
          const role = name.startsWith("background") ? "surface" : name.startsWith("border") ? "edge" : "ink";
          const border = /^border(?:-(?:top|right|bottom|left))?$/.test(name) && trailingColor(value);
          const pairs = [[name, null]];
          if (name === "background") pairs.splice(0, 1, ...shorthandBackground(value));
          else if (border) pairs[0] = [`${name}-color`, paint(role, border)];
          else if (!/^border(?:-(?:top|right|bottom|left))?$/.test(name)) pairs[0][1] = recolored(role, value);
          for (const [property, next] of pairs) if (next) out.push(`${selector}{${property}:${next}!important}`);
        }
      }
      for (const [attribute, property, role] of [
        ["bgcolor", "background-color", "surface"],
        ["fill", "fill", "ink"],
        ["stroke", "stroke", "ink"],
        ["color", "color", "ink"],
      ]) {
        const value = element.getAttribute(attribute);
        if (!value || value.startsWith("url")) continue;
        const key = `${attribute}=${value}`;
        if (seen.has(key)) continue;
        seen.add(key);
        const next = CSS.supports("color", value) && recolored(role, value);
        if (next) out.push(`:where([${attribute}=${quote(value)}]){${property}:${next}}`);
      }
    }
    return out.join("\n");
  };

  const mirrorsIn = (root, theirs) => {
    const made = [...root.styleSheets, ...theirs].filter((sheet) => !sheet.disabled).map(mirrorOf);
    let inline = inlineSheets.get(root);
    if (!inline) {
      inline = { sheet: new CSSStyleSheet(), text: "" };
      inlineSheets.set(root, inline);
      ours.add(inline.sheet);
    }
    const text = inlineRules(root);
    if (text !== inline.text) {
      inline.text = text;
      inline.sheet.replaceSync(text);
    }
    return [...made, inline.sheet];
  };

  const dress = (root) => {
    const theirs = root.adoptedStyleSheets.filter((sheet) => !ours.has(sheet));
    const wanted = root === document ? [base] : [];
    if (shown.photos) wanted.push(pictures);
    const look = globalThis[Symbol.for("ardia.site.boost.look")];
    if (isColored()) wanted.push(...mirrorsIn(root, theirs.filter((sheet) => !look?.sheets.includes(sheet))));
    const next = [...theirs, ...wanted];
    const now = root.adoptedStyleSheets;
    if (now.length !== next.length || now.some((sheet, at) => sheet !== next[at])) {
      root.adoptedStyleSheets = next;
      tell();
    }
  };

  const undress = (root) => {
    root.adoptedStyleSheets = root.adoptedStyleSheets.filter((sheet) => !ours.has(sheet));
  };

  const levelOf = (color) => {
    const parts = (color.match(/-?[\d.]+(?:e-?\d+)?%?/g) || []).map(Number.parseFloat);
    const alpha = parts.length > 3 ? parts[3] : 1;
    if (/^ok/.test(color)) return { level: parts[0], alpha };
    const [r, g, b] = color.startsWith("rgb") ? parts.map((part) => part / 255) : parts;
    return { level: Math.cbrt(0.2126 * r ** 2.2 + 0.7152 * g ** 2.2 + 0.0722 * b ** 2.2), alpha };
  };
  const covers = (element) => {
    const style = getComputedStyle(element);
    return levelOf(style.backgroundColor).alpha > 0.5 || style.backgroundImage !== "none";
  };
  const above = (element) => element.parentElement || element.getRootNode().host || null;
  const canvasLevel = () => {
    const scheme = getComputedStyle(document.documentElement).colorScheme;
    return scheme.includes("dark") && (!scheme.includes("light") || matchMedia("(prefers-color-scheme:dark)").matches)
      ? 0.15
      : 1;
  };
  const chromaOf = (color) => {
    const parts = (color.match(/-?[\d.]+(?:e-?\d+)?/g) || []).map(Number.parseFloat);
    if (color.startsWith("oklch")) return (parts[1] || 0) * 4;
    if (color.startsWith("oklab")) return Math.hypot(parts[1] || 0, parts[2] || 0) * 4;
    const channels = parts.slice(0, 3).map((part) => (color.startsWith("rgb") ? part / 255 : part));
    return channels.length === 3 ? Math.max(...channels) - Math.min(...channels) : 0;
  };
  const backdropColor = () =>
    [document.documentElement, document.body]
      .map((element) => getComputedStyle(element).backgroundColor)
      .find((color) => levelOf(color).alpha > 0.5) ?? null;
  const sampledColors = () => {
    const backdrop = backdropColor();
    const found = [];
    for (const x of [0.15, 0.5, 0.85]) {
      for (const y of [0.1, 0.5, 0.9]) {
        let element = document.elementFromPoint(innerWidth * x, innerHeight * y);
        let color = null;
        while (element && color === null) {
          const own = getComputedStyle(element).backgroundColor;
          if (levelOf(own).alpha > 0.5) color = own;
          element = above(element);
        }
        found.push(color ?? backdrop);
      }
    }
    return found;
  };
  const levelAt = (color) => (color === null ? canvasLevel() : levelOf(color).level);
  const isDark = (colors) => colors.map(levelAt).sort((a, b) => a - b)[4] < 0.45;
  const commonest = (colors) => {
    const counts = new Map();
    for (const color of colors) counts.set(color, (counts.get(color) || 0) + 1);
    const [color] = [...counts].sort((a, b) => b[1] - a[1])[0];
    return color || (canvasLevel() > 0.5 ? "rgb(255, 255, 255)" : "rgb(18, 18, 18)");
  };
  const seesThrough = () => shown.opacity !== null && shown.opacity !== undefined;
  const fillOf = (style) => {
    if (levelOf(style.backgroundColor).alpha > 0.02) return style.backgroundColor;
    const image = style.backgroundImage;
    return image.includes("gradient(") && !image.includes("url(") ? image.match(LITERAL)?.[0] : null;
  };
  const isBand = (element) => {
    if (element === document.documentElement || element === document.body || element.matches(PLATES)) return false;
    const fill = fillOf(getComputedStyle(element));
    if (!fill || element.getBoundingClientRect().width < innerWidth * 0.6) return false;
    return Math.abs(levelOf(fill).level - levelOf(floor).level) < 0.22 && Math.abs(chromaOf(fill) - chromaOf(floor)) < 0.12;
  };
  const isSolid = (element) => {
    const { position, zIndex } = getComputedStyle(element);
    if (position === "static" || position === "relative") return false;
    const raised = position !== "absolute" || Number.parseInt(zIndex, 10) > 0;
    const box = element.getBoundingClientRect();
    if (!raised || !box.width || !box.height) return raised;
    if (box.width * box.height > innerWidth * innerHeight * 0.6) return false;
    const beside = box.left <= 40 || box.right >= innerWidth - 40;
    return !(beside && box.height > innerHeight * 0.55 && box.width < innerWidth * 0.45);
  };
  const markSolids = (elements) => {
    const solids = elements.map(isSolid);
    const bands = elements.map((element, at) => !solids[at] && isBand(element));
    elements.forEach((element, at) => {
      if (element.hasAttribute(SOLID_MARK) !== solids[at]) element.toggleAttribute(SOLID_MARK, solids[at]);
      if (element.hasAttribute(BAND_MARK) !== bands[at]) element.toggleAttribute(BAND_MARK, bands[at]);
    });
  };
  const clearSolids = () => {
    for (const mark of [SOLID_MARK, BAND_MARK]) {
      for (const element of document.querySelectorAll(`[${mark}]`)) element.removeAttribute(mark);
    }
  };

  const isShown = (picture) =>
    picture instanceof HTMLImageElement
      ? picture.complete && picture.naturalWidth > 32
      : !(picture instanceof HTMLVideoElement) || picture.readyState > 1 || Boolean(picture.poster);
  const picturedTexts = () => {
    const boxes = [...document.querySelectorAll(PICTURE)]
      .filter(isShown)
      .map((element) => ({ element, box: element.getBoundingClientRect() }))
      .filter(({ box }) => box.width >= 240 && box.height >= 140);
    const found = new Map();
    if (!boxes.length || !document.body) return found;
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let count = 0; count < MAX_TEXTS && walker.nextNode(); count += 1) {
      const element = walker.currentNode.parentElement;
      if (!walker.currentNode.data.trim() || found.has(element)) continue;
      const box = element.getBoundingClientRect();
      const x = box.left + box.width / 2;
      const y = box.top + box.height / 2;
      const under = boxes.find((picture) => x > picture.box.left && x < picture.box.right && y > picture.box.top && y < picture.box.bottom);
      if (!box.width || !under) continue;
      let holder = element;
      while (holder && !holder.contains(under.element) && !covers(holder)) holder = holder.parentElement;
      if (holder && holder.contains(under.element)) found.set(element, getComputedStyle(element).color);
    }
    return found;
  };
  const keepInks = (texts) => {
    for (const element of document.querySelectorAll(`[${INK_MARK}]`)) {
      if (!texts.has(element)) element.removeAttribute(INK_MARK);
    }
    const colors = [...new Set(texts.values())];
    for (const [element, color] of texts) element.setAttribute(INK_MARK, colors.indexOf(color));
    return colors.map((color, at) => `[${INK_MARK}="${at}"]{color:${color}!important}`).join("\n");
  };

  const logos = new Map();
  const isDarkLogo = (image) => {
    try {
      const context = new OffscreenCanvas(24, 24).getContext("2d");
      context.drawImage(image, 0, 0, 24, 24);
      const { data } = context.getImageData(0, 0, 24, 24);
      let filled = 0;
      let dark = 0;
      let light = 0;
      for (let at = 0; at < data.length; at += 4) {
        if (data[at + 3] < 40) continue;
        filled += 1;
        const level = (0.2126 * data[at] + 0.7152 * data[at + 1] + 0.0722 * data[at + 2]) / 255;
        if (level < 0.25) dark += 1;
        if (level > 0.75) light += 1;
      }
      return filled > 0 && filled < 24 * 24 * 0.75 && dark / filled > 0.4 && light / filled < 0.1;
    } catch (error) {
      return null;
    }
  };
  const askLogo = (source, url) => {
    const copy = new Image();
    copy.crossOrigin = "anonymous";
    copy.onload = () => {
      logos.set(source, Boolean(isDarkLogo(copy)));
      if (!logos.get(source)) return;
      measured = 0;
      later();
    };
    copy.src = url;
  };
  const logoRules = () => {
    const out = [];
    for (const image of document.images) {
      const source = image.getAttribute("src");
      if (!source || !image.complete || !image.naturalWidth || image.width > 480) continue;
      if (!logos.has(source)) {
        const dark = isDarkLogo(image);
        logos.set(source, Boolean(dark));
        if (dark === null) askLogo(source, image.currentSrc);
      }
      if (logos.get(source)) out.push(`img[src=${quote(source)}]{filter:invert(1) hue-rotate(180deg)}`);
    }
    return [...new Set(out)].join("\n");
  };

  const SIDES = ["top", "right", "bottom", "left"].map((side) => `border-${side}-color`);
  const painted = (element) => {
    const style = getComputedStyle(element);
    const drawn = element instanceof SVGElement;
    const image = style.backgroundImage;
    return {
      surface: levelOf(style.backgroundColor).alpha ? style.backgroundColor : "",
      ink: style.color,
      fill: drawn && style.fill.search(LITERAL) === 0 ? style.fill : "",
      stroke: drawn && style.stroke.search(LITERAL) === 0 ? style.stroke : "",
      image: image.includes("gradient(") && !image.includes("url(") ? image : "",
      edges: SIDES.some((side) => style.getPropertyValue(side.replace("color", "width")) !== "0px")
        ? SIDES.map((side) => style.getPropertyValue(side)).join("|")
        : "",
    };
  };
  const PART_RULES = {
    surface: (value) => `background-color:${paint("surface", value)}!important`,
    ink: (value) => `color:${paint("ink", value)}!important`,
    fill: (value) => `fill:${paint("ink", value)}!important`,
    stroke: (value) => `stroke:${paint("ink", value)}!important`,
    image: (value) => `background-image:${swapped("surface", value)}!important`,
    edges: (value) =>
      value.split("|").map((color, at) => `${SIDES[at]}:${paint("edge", color)}!important`).join(";"),
  };
  const everyElement = () => {
    const all = [];
    for (const element of document.querySelectorAll("*")) {
      if (all.length >= MAX_ELEMENTS) break;
      if (!element.closest("head")) all.push(element);
    }
    return all;
  };
  const clearParts = () => {
    for (const element of document.querySelectorAll(`[${PART_MARK}]`)) element.removeAttribute(PART_MARK);
  };
  const markParts = (elements, before) => {
    const names = new Map();
    const marks = elements.map((element, at) => {
      const was = before[at];
      const now = painted(element);
      const own = [];
      for (const part of Object.keys(PART_RULES)) {
        if (!was[part] || was[part] !== now[part]) continue;
        const key = `${part}:${was[part]}`;
        if (!names.has(key)) names.set(key, { name: `p${names.size}`, rule: PART_RULES[part](was[part]) });
        own.push(names.get(key).name);
      }
      return own.join(" ");
    });
    elements.forEach((element, at) => marks[at] && element.setAttribute(PART_MARK, marks[at]));
    return [...names.values()].map(({ name, rule }) => `[${PART_MARK}~="${name}"]{${rule}}`).join("\n");
  };

  let grounds = new Map();
  const groundIsDark = (selector) => {
    let element = document.querySelector(`:is(${selector})`);
    while (element) {
      const { level, alpha } = levelOf(getComputedStyle(element).backgroundColor);
      if (alpha > 0.5) return level < 0.55;
      element = above(element);
    }
    return canvasLevel() < 0.55;
  };
  const measureGrounds = () => {
    grounds = new Map((shown.elements || []).map(({ selector }) => [selector, groundIsDark(selector)]));
  };
  const plainColor = ({ tint, light }, level, share) => {
    const hue = oklabHue(tint.hue);
    const l = Math.min((level * light) / 100, 0.98);
    return `oklch(${l.toFixed(4)} ${(roomFor(l, hue) * 0.95 * tint.strength).toFixed(4)} ${hue.toFixed(2)}/${share})`;
  };
  const CLEARED =
    "background:none!important;border-color:transparent!important;box-shadow:none!important;backdrop-filter:none!important";
  const elementRules = ({ elements, dark, darkAlready }) =>
    (elements || [])
      .map(({ selector, background, text, opacity }) => {
        const own = opacity !== null && opacity !== undefined;
        const share = own ? opacity / 100 : 1;
        const page = Boolean(dark || darkAlready);
        const night = dark || (share < 0.5 ? page : (grounds.get(selector) ?? page));
        const target = `:is(${selector},${FOREMOST})`;
        const rules = own ? [`--ab-least:1;--ab-ea:${share}`] : [];
        if (own && share === 0) rules.push(CLEARED);
        else if (background?.tint) {
          rules.push(`background-image:none!important;background-color:${plainColor(background, night ? 0.32 : 0.9, share)}!important`);
        }
        const out = [`${target}{${rules.join(";")}}`];
        if (text?.tint) {
          const color = plainColor(text, night ? 0.88 : 0.42, 1);
          out.push(`${target},${target} *{color:${color}!important;-webkit-text-fill-color:currentcolor!important}`);
        }
        return out.join("\n");
      })
      .join("\n");

  const HELD = "*,*::before,*::after{transition:none!important}";
  const sheetFor = (next, extra) => {
    const values = Object.entries(settings(next))
      .map(([name, value]) => `${name}:${Number(value.toFixed(5))}`)
      .join(";");
    const canvas = bare ? `\n:where(html){background-color:${paint("surface", next.dark || canvasLight ? "white" : "#121212")}}` : "";
    const clear = next.opacity !== null && next.opacity !== undefined
      ? `\n:root{--ab-ga:${next.opacity / 100};--ab-bl:${levelOf(floor).level.toFixed(4)};--ab-bc:${chromaOf(floor).toFixed(4)};--ab-veil:${paint("surface", floor, "1")}}\n:root[${BEHIND_MARK}]{--ab-on:1}\n:is(${OVERLAYS}){--ab-on:0}\n[${BAND_MARK}]{--ab-most:var(--ab-ga)}`
      : "";
    return `${OWN}\n:root{${values}${next.dark ? ";color-scheme:dark!important" : ""}}${canvas}${clear}\n${extra}\n${elementRules(next)}`;
  };
  let bare = false;
  let floor = "rgb(255, 255, 255)";
  let arrived = [];
  let canvasLight = true;
  let darkAlready = false;
  let kept = "";
  let measured = 0;
  const effective = () => ({
    ...shown,
    dark: shown.dark && !darkAlready,
    darkAlready,
  });
  let parts = "";
  const isColored = () => Boolean(shown.tint || seesThrough() || shown.elements?.length || effective().dark || shown.background || shown.text || shown.accents);
  const isIdle = () => !isColored() && !shown.photos;
  const modeNow = () => `${isColored()} ${Boolean(shown.photos)} ${seesThrough()}`;
  let mode = "";
  const extras = () => `${effective().dark ? kept : ""}\n${parts}\n${GLOWS}`;
  const lay = () => {
    const changed = mode !== modeNow();
    mode = modeNow();
    if (shown.photos) pictures.replaceSync(`${PHOTOS}{filter:${pictureFilter(shown.photos)}}`);
    if (isIdle()) {
      roots.forEach(undress);
      tell();
      return;
    }
    base.replaceSync(sheetFor(effective(), extras()));
    if (changed || !document.adoptedStyleSheets.includes(base)) roots.forEach(dress);
    tell();
  };
  const measure = () => {
    if (!document.body) {
      lay();
      return;
    }
    measured = performance.now();
    due = false;
    bare = false;
    parts = "";
    clearParts();
    base.replaceSync(sheetFor({ tint: null, dark: false, darkAlready: false }, HELD));
    bare = ![document.documentElement, document.body].some(covers);
    canvasLight = canvasLevel() > 0.5;
    const sampled = sampledColors();
    darkAlready = isDark(sampled);
    floor = commonest(sampled);
    measureGrounds();
    if (seesThrough()) markSolids(everyElement());
    else clearSolids();
    kept = shown.dark && !darkAlready ? `${keepInks(picturedTexts())}\n${logoRules()}` : "";
    if (isIdle()) {
      lay();
      return;
    }
    const elements = refused.size && isColored() ? everyElement() : [];
    const before = elements.map(painted);
    base.replaceSync(sheetFor(effective(), HELD));
    if (elements.length) parts = markParts(elements, before);
    base.replaceSync(sheetFor(effective(), `${extras()}\n${HELD}`));
    getComputedStyle(document.body).color;
    lay();
  };

  const watcher = new MutationObserver((changes) => {
    for (const change of changes) {
      for (const node of change.addedNodes) {
        if (node.nodeType !== 1) continue;
        findRoots(node);
        if (shown && seesThrough() && arrived.length < MAX_INLINE) arrived.push(node);
      }
    }
    later();
  });
  const watch = (root) =>
    watcher.observe(root, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["style", "bgcolor", "fill", "stroke", "media", "disabled", "href"],
    });
  function findRoots(from) {
    const add = (element) => {
      const root = element.shadowRoot;
      if (!root || roots.has(root)) return;
      roots.add(root);
      if (shown) watch(root);
      findRoots(root);
    };
    if (from.shadowRoot) add(from);
    for (const element of from.querySelectorAll("*")) if (element.shadowRoot) add(element);
  }

  const refresh = () => {
    timer = 0;
    if (!shown) return;
    if (remeasure && performance.now() - measured > MEASURE_MS) {
      clearTimeout(remeasure);
      remeasure = 0;
    }
    variables = new Map();
    if (seesThrough()) {
      const added = arrived.filter((node) => node.isConnected);
      markSolids(added.flatMap((node) => [node, ...node.querySelectorAll("*")]).slice(0, MAX_ELEMENTS));
    }
    arrived = [];
    for (const root of roots) {
      if (root !== document && !root.host.isConnected) roots.delete(root);
      else if (!isIdle()) dress(root);
    }
    const rest = measured + MEASURE_MS - performance.now();
    if (!measured || rest <= 0) measure();
    else if ((due || refused.size) && !remeasure) remeasure = setTimeout(refresh, rest);
  };
  const settle = () => {
    measured = 0;
    refresh();
  };
  function later() {
    if (!timer && shown) timer = setTimeout(refresh, BATCH_MS);
  }
  const loaded = (event) => {
    if (event.target instanceof HTMLLinkElement && shown) refresh();
    else if (shown?.dark && event.target instanceof HTMLImageElement && !logos.has(event.target.getAttribute("src"))) {
      due = true;
      later();
    }
  };
  const sweep = () => {
    if (document.hidden || isIdle()) return;
    findRoots(document);
    for (const root of roots) {
      const stale = [...root.styleSheets].some((sheet) => {
        const kept = mirrors.get(sheet);
        return !sheet.disabled && (!kept || (kept.size !== -3 && kept.size !== sizeOf(sheet)));
      });
      if (stale) {
        later();
        return;
      }
    }
  };

  const THEME_MARKS = ["class", "data-theme", "data-color-mode", "data-bs-theme", "dark"];
  const rethemed = () => {
    measured = 0;
    later();
  };
  const themes = new MutationObserver(rethemed);
  const unnoticed = (change) => {
    if (themes.takeRecords().length) rethemed();
    change();
    themes.takeRecords();
  };
  let telling = false;
  function tell() {
    const root = document.documentElement;
    if (telling || !root || shown?.opacity === 0) return;
    telling = true;
    const own = root.getAttribute("class");
    const marked = own ? `${own} ${PAINTED}` : PAINTED;
    unnoticed(() => root.setAttribute("class", marked));
    queueMicrotask(() => {
      telling = false;
      unnoticed(() => {
        if (root.getAttribute("class") !== marked) root.classList.remove(PAINTED);
        else if (own === null) root.removeAttribute("class");
        else root.setAttribute("class", own);
      });
    });
  }
  const begin = () => {
    findRoots(document);
    for (const root of roots) watch(root);
    document.addEventListener("load", loaded, true);
    document.addEventListener("DOMContentLoaded", settle);
    addEventListener("load", settle);
    sweeper = setInterval(sweep, SWEEP_MS);
    for (const element of [document.documentElement, document.body]) {
      if (element) themes.observe(element, { attributes: true, attributeFilter: THEME_MARKS });
    }
    settle();
  };
  const end = () => {
    watcher.disconnect();
    themes.disconnect();
    keepInks(new Map());
    clearParts();
    clearSolids();
    document.removeEventListener("load", loaded, true);
    document.removeEventListener("DOMContentLoaded", settle);
    removeEventListener("load", settle);
    clearInterval(sweeper);
    clearTimeout(timer);
    clearTimeout(remeasure);
    timer = 0;
    remeasure = 0;
    roots.forEach(undress);
    tell();
  };

  const show = (next) => {
    const was = shown;
    shown = next;
    if (next && was) {
      const known = (next.elements || []).every(({ selector }) => grounds.has(selector));
      if (known && next.dark === was.dark && mode === modeNow()) lay();
      else settle();
    } else if (next) begin();
    else if (was) end();
  };
  Object.defineProperty(globalThis, KEY, {
    value: Object.freeze({ show, unread: () => [...refused] }),
  });
  document.addEventListener("transitionend", ({ target, propertyName }) => {
    if (propertyName === "background-color" && [document.documentElement, document.body].includes(target)) tell();
  });
  document.addEventListener(ASK, (event) => {
    event.preventDefault();
    show(JSON.parse(event.detail));
  });
  begin();
}
