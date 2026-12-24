// Shows an HTML message inside the page: cleaned of anything active, isolated in its own shadow
// tree, and limited to the images the App hands over.
(function () {
  "use strict";
  const REMOVED = "script,style[media=print],link,meta,base,iframe,frame,object,embed,applet,form,svg,math,template,noscript,audio,video,source,track,dialog";
  const CSS_URL = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)'"]*))\s*\)/gi;

  function address(url) {
    const value = (url || "").trim();
    return value.startsWith("//") ? `https:${value}` : value;
  }

  function css(text, images) {
    return text
      .replace(CSS_URL, (_, a, b, c) => {
        const image = images[address(a ?? b ?? c)];
        return image ? `url("${image}")` : "none";
      })
      .replace(/@import[^;]*;?/gi, "")
      // The page follows the App's theme, not the browser's.
      .replace(/prefers-color-scheme/gi, "prefers-no-scheme");
  }

  function clean(root, images) {
    for (const form of root.querySelectorAll("form")) form.replaceWith(...form.childNodes);
    for (const element of root.querySelectorAll(REMOVED)) element.remove();
    for (const element of [root, ...root.querySelectorAll("*")]) {
      for (const { name, value } of [...element.attributes]) {
        if (name.startsWith("on") || ["srcset", "ping", "formaction", "autofocus", "contenteditable", "popover"].includes(name)) {
          element.removeAttribute(name);
        } else if (name === "style") {
          element.setAttribute(name, css(value, images));
        } else if (name === "src" || name === "background") {
          const image = images[address(value)];
          if (image) element.setAttribute(name, image);
          else element.removeAttribute(name);
        } else if (name === "href" && !/^\s*(https?:|mailto:)/i.test(value)) {
          element.removeAttribute(name);
        }
      }
    }
  }

  const styled = (html) => /bgcolor|background|color[:=]/i.test(html);

  /** Fill `host` with the message and shrink layouts that are wider than it. */
  function show(host, html, images, onLink) {
    const parsed = new DOMParser().parseFromString(html, "text/html");
    const styles = [...parsed.querySelectorAll("style")].map((element) => css(element.textContent, images));
    for (const element of parsed.querySelectorAll("style")) element.remove();
    clean(parsed.body, images);

    const root = host.shadowRoot || host.attachShadow({ mode: "open" });
    const base = document.createElement("style");
    const own = styled(html);
    host.classList.toggle("paper", own);
    base.textContent = `
      :host { display: block; contain: layout paint; overflow-wrap: break-word; }
      :where(body) { margin: 0; display: block; font: ${own ? "14px/1.5" : "14.5px/1.65"} Inter, system-ui, sans-serif; }
      :where(img:not([height])) { max-width: 100%; }
      :where(a[href]) { color: ${own ? "#0a6fd6" : "var(--link)"}; }
      :where(blockquote) { margin: .6em 0; padding-left: 1em; border-left: 2px solid ${own ? "#e4e4e7" : "var(--line)"}; }`;
    const sheets = styles.map((text) => {
      const element = document.createElement("style");
      element.textContent = text;
      return element;
    });
    const body = document.importNode(parsed.body, true);
    root.replaceChildren(base, ...sheets, body);
    // A link must never take the App's own page elsewhere.
    for (const type of ["click", "auxclick"]) {
      body.addEventListener(type, (event) => {
        const link = event.target.closest?.("a[href], area[href]");
        if (!link) return;
        event.preventDefault();
        if (type === "click") onLink(link.getAttribute("href").trim());
      });
    }
    fit(host);
    for (const image of body.querySelectorAll("img")) image.addEventListener("load", () => fit(host), { once: true });
  }

  function fit(host) {
    const body = host.shadowRoot?.querySelector("body");
    if (!body) return;
    body.style.zoom = "";
    const space = host.clientWidth;
    if (space && body.scrollWidth > space + 1) body.style.zoom = String(Math.max(0.4, space / body.scrollWidth));
  }

  window.YuLetter = Object.freeze({ show, fit });
}());
