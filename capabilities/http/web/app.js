YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi; ui.showApp(app); const form = document.querySelector("#request");
  const notice = document.querySelector("#notice");
  function output(value) {
    document.querySelector("#response-status").textContent = localized("HTTP {status} - {url}{value}", { status: value.status, url: value.url, value: value.truncated ?
      localized(" - body truncated by the App") : "" });
    const headers = ui.node("dl", null, { class: "detail-grid" });
    for (const [name, text] of Object.entries(value.headers || {})) headers.append(ui.node("dt", name), ui.node("dd", text));
    ui.replace(document.querySelector("#response-headers"), [headers]);
    let body = value.body || "";
    try { body = JSON.stringify(JSON.parse(body), null, 2); } catch {}
    document.querySelector("#response").value = body;
  }
  form.onsubmit = (event) => {
    event.preventDefault();
    const args = { method: form.elements.method.value, url: form.elements.url.value };
    if (form.elements.data.value) args.data = form.elements.data.value;
    if (form.elements.header.value.trim()) args.header = form.elements.header.value.split(/\r?\n/).filter((line) => line.trim());
    args.timeout = Number(form.elements.timeout.value);
    void ui.run(form.querySelector("button"), () => YuOsApp.call("fetch", args), output, notice);
  };
  const download = ui.node("button", localized("Download to file"));
  download.disabled = !YuOsApp.tool(app, "download");
  download.onclick = () => ui.command(app, "download", { url: form.elements.url.value }, (value) => {
    document.querySelector("#download-result").textContent = localized("Download reported: {path} - {bytes} bytes", { path: value.path || value.output, bytes: value.bytes });
  }, { title: localized("Download to an authorized path"), submitLabel: localized("Download"), fields: {
    url: { label: localized("Source URL"), type: "url" },
    output: { label: localized("Canonical absolute destination"), type: "text", placeholder: "/home/user/Downloads/file" },
  }, description: localized("The OS checks this App's network and exact file-write authority. A failed download preserves the old destination.") });
  document.querySelector("#actions").append(download);
  ui.allTools(document.querySelector("#more"), app, (value) => {
    if (value.body !== undefined) output(value);
    else document.querySelector("#download-result").textContent = localized("Download reported: {path} - {bytes} bytes", { path: value.path || value.output, bytes: value.bytes });
  }, () => ({ url: form.elements.url.value }));
});
