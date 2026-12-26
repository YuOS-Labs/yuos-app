// The window's side of `YuOsApp`: the calls a Web page makes, answered by this program, and the frame itself.
(function () {
  "use strict";

  const dark = matchMedia("(prefers-color-scheme: dark)");
  const theme = () => { document.documentElement.dataset.theme = dark.matches ? "dark" : "light"; };
  dark.addEventListener("change", theme);
  theme();

  const url = (name, args = {}) => `/call/${name}?${encodeURIComponent(JSON.stringify(args))}`;

  const call = (name, args) => new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open("GET", url(name, args));
    request.onload = () => {
      const { result, error } = JSON.parse(request.responseText);
      if (error) reject(new Error(error));
      else resolve(result);
    };
    request.onerror = () => reject(new Error(YuOsLocale.localized("This App has stopped. Open it again.")));
    request.send();
  });

  window.YuOsWindow = (layout, files) => {
    const heard = new Map();
    window.YuOsApp = Object.freeze({
      ready: Promise.resolve(),
      localized: YuOsLocale.localized,
      get language() { return YuOsLocale.language; },
      call,
      window: {
        layout,
        files,
        // Where a picture that a call gives back is.
        url,
        call: (name, args) => call(`window.${name}`, args),
        // Takes over what this program says by itself.
        on: (what, take) => void heard.set(what, take),
        hear: (what, value) => heard.get(what)?.(value),
      },
    });
  };
}());
