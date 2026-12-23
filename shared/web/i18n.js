// The page's language and its text. The window that hosts the page picks the language and hands
// over the App's web/locales/<language>.json, which maps the page's English text to that language.
(function () {
  "use strict";
  let language = "en";
  let strings = new Map();

  function localized(text, values = {}) {
    return (strings.get(text) ?? text)
      .replace(/\{(\w+)\}/g, (placeholder, name) => (name in values ? String(values[name]) : placeholder));
  }

  function localize(chosen, translations) {
    language = chosen || "en";
    strings = new Map(Object.entries(translations || {}));
    document.documentElement.lang = language;
    const walker = document.createTreeWalker(document.documentElement, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const { currentNode: node } = walker;
      const text = strings.get(node.data.replace(/\s+/g, " ").trim());
      if (text !== undefined) node.data = node.data.replace(node.data.trim(), () => text);
    }
    for (const name of ["placeholder", "title", "aria-label", "alt"]) {
      for (const element of document.querySelectorAll(`[${name}]`)) {
        element.setAttribute(name, localized(element.getAttribute(name)));
      }
    }
  }

  window.YuOsLocale = Object.freeze({ get language() { return language; }, localized, localize });
}());
