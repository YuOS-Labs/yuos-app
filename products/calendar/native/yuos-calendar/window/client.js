// The window's side of `YuOsApp`: the calls a Web page makes, answered by this program, and the frame itself.
(function () {
  "use strict";

  const dark = matchMedia("(prefers-color-scheme: dark)");
  const theme = () => { document.documentElement.dataset.theme = dark.matches ? "dark" : "light"; };
  dark.addEventListener("change", theme);
  theme();

  const call = (name, args = {}) => new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open("GET", `/call/${name}?${encodeURIComponent(JSON.stringify(args))}`);
    request.onload = () => {
      const { result, error } = JSON.parse(request.responseText);
      if (error) reject(new Error(error));
      else resolve(result);
    };
    request.onerror = () => reject(new Error(YuOsLocale.localized("Calendar has stopped. Open it again.")));
    request.send();
  });

  window.YuOsWindow = (layout, link) => {
    window.YuOsApp = Object.freeze({
      ready: Promise.resolve(),
      localized: YuOsLocale.localized,
      get language() { return YuOsLocale.language; },
      call,
      // The page takes `open` over, for links that arrive while it is there.
      window: { layout, link, open: () => {}, call: (name, args) => call(`window.${name}`, args) },
    });
  };
}());
