(picture) => {
  const KEY = Symbol.for("ardia.space.behind");
  const MARK = "data-ardia-boost-behind";
  const known = globalThis[KEY];
  if (!picture) {
    document.documentElement?.removeAttribute(MARK);
    known?.host.remove();
    delete globalThis[KEY];
    return;
  }
  if (known?.id === picture.id) return;

  const layer = (tag, css) => {
    const element = document.createElement(tag);
    element.style.cssText = `position:absolute;inset:0;width:100%;height:100%;${css}`;
    return element;
  };
  const build = () => {
    const host = document.createElement("div");
    host.setAttribute("aria-hidden", "true");
    host.style.cssText =
      "all:initial!important;position:fixed!important;inset:0!important;z-index:-1!important;pointer-events:none!important;contain:strict!important";
    const canvas = layer("canvas", "object-fit:cover;opacity:var(--ab-on,0)");
    const veil = layer("div", "background:var(--ab-veil,transparent);opacity:var(--ab-ga,1)");
    const inside = host.attachShadow({ mode: "closed" });
    const print = new CSSStyleSheet();
    print.replaceSync("@media print{canvas,div{display:none!important}}");
    inside.adoptedStyleSheets = [print];
    inside.append(canvas, veil);
    return { host, canvas, veil };
  };
  const shown = known || build();
  shown.id = picture.id;
  Object.defineProperty(globalThis, KEY, { value: shown, configurable: true });

  const place = () => {
    if (globalThis[KEY] !== shown || shown.host.isConnected) return;
    document.documentElement.append(shown.host);
    document.documentElement.setAttribute(MARK, "");
    const target = getComputedStyle(shown.veil).opacity;
    shown.veil.animate({ opacity: [1, target] }, { duration: 180, easing: "ease-out" });
  };
  const bytes = Uint8Array.from(atob(picture.data), (letter) => letter.charCodeAt(0));
  createImageBitmap(new Blob([bytes], { type: "image/jpeg" })).then((bitmap) => {
    if (globalThis[KEY] !== shown || shown.id !== picture.id) return;
    shown.canvas.width = bitmap.width;
    shown.canvas.height = bitmap.height;
    shown.canvas.getContext("2d").drawImage(bitmap, 0, 0);
    bitmap.close();
    if (document.body) place();
    else document.addEventListener("DOMContentLoaded", place, { once: true });
  });
}
