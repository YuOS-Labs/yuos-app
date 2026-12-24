// The native window's side of `YuOsApp`: the same calls a Web page makes, answered
// by this App's own process, plus the window itself.
(function () {
  "use strict";

  const dark = matchMedia("(prefers-color-scheme: dark)");
  const theme = () => { document.documentElement.dataset.theme = dark.matches ? "dark" : "light"; };
  dark.addEventListener("change", theme);
  theme();

  const pending = new Map();
  const page = crypto.randomUUID();
  let sequence = 0;
  let bridge = null;
  const ready = new Promise((resolve) => {
    new QWebChannel(qt.webChannelTransport, (channel) => {
      bridge = channel.objects.notes;
      bridge.settled.connect((id, ok, payload) => {
        const request = pending.get(id);
        if (!request) return;
        pending.delete(id);
        if (ok) request.resolve(JSON.parse(payload));
        else request.reject(new Error(payload));
      });
      resolve();
    });
  });

  window.YuOsApp = Object.freeze({
    ready,
    localized: YuOsLocale.localized,
    get language() { return YuOsLocale.language; },
    async call(name, args) {
      await ready;
      const id = `${page}-${++sequence}`;
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject });
        bridge.invoke(id, name, JSON.stringify(args));
      });
    },
    window: Object.freeze({
      first: new URLSearchParams(location.search).get("first"),
      layout: JSON.parse(new URLSearchParams(location.search).get("layout")),
      keep: (layout) => bridge.keepLayout(JSON.stringify(layout)),
      act: (action) => bridge.act(new URLSearchParams(location.search).get("window"), action),
      note: (id) => bridge.openNote(id),
      open: (href) => bridge.openLink(href),
    }),
  });
}());
