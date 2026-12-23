(() => {
  "use strict";
  const { localized, language: locale } = YuOsApp;
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  const form = $("#capture-form");
  const capture = $("#capture");
  const directory = $("#directory");
  const modal = $("#modal");
  const resultIcon = $(".output-icon svg");
  const notice = $("#notice");
  const history = [];
  const icons = { idle: "camera", pending: "clock", saved: "check", cancelled: "cancel", unknown: "warning", failed: "warning" };
  const titles = {
    idle: localized("No capture requested"), pending: localized("Capture requested once"), saved: localized("PNG path returned by the service"), cancelled: localized("Capture cancelled"), unknown: localized("No saved output confirmed"), failed: localized("Capture failed or unconfirmed"),
  };
  const timeFormat = new Intl.DateTimeFormat(locale, { timeStyle: "medium" });

  function showPage(page) {
    for (const name of ["capture", "history"]) {
      $(`#${name}-view`).hidden = name !== page;
      if (name === page) $(`#nav-${name}`).setAttribute("aria-current", "page");
      else $(`#nav-${name}`).removeAttribute("aria-current");
    }
    $("#page-title").textContent = page === "capture" ? localized("New Screenshot") : localized("This Session");
  }

  function showResult(kind, detail, received) {
    resultIcon.firstElementChild.setAttribute("href", `#icon-${icons[kind]}`);
    $("#output").dataset.kind = kind;
    $("#result-title").textContent = titles[kind];
    $("#result-detail").textContent = detail;
    $("#result-time").textContent = received ? localized("Response received locally at {time}.", { time: received }) : "";
    $("#result-time").hidden = !received;
    $("#output-note").hidden = kind === "idle";
  }

  function record(kind, detail) {
    const received = timeFormat.format(new Date());
    history.unshift({ kind, detail, received });
    history.splice(20);
    const count = $("#history-count");
    count.textContent = history.length;
    count.hidden = false;
    $("#history-empty").hidden = true;
    $("#history-table").hidden = false;
    ui.replace($("#history"), history.map((entry) => {
      const row = ui.node("tr", null, { "data-kind": entry.kind });
      const result = ui.node("td");
      const label = ui.node("span", null, { class: "history-result" });
      const icon = resultIcon.cloneNode(true);
      icon.firstElementChild.setAttribute("href", `#icon-${icons[entry.kind]}`);
      label.append(icon, ui.node("span", titles[entry.kind]));
      result.append(label);
      row.append(result, ui.node("td", entry.detail, { class: "history-detail" }), ui.node("td", entry.received));
      return row;
    }));
    showResult(kind, detail, received);
  }

  $("#nav-capture").onclick = () => showPage("capture");
  $("#nav-history").onclick = () => showPage("history");
  showPage("capture");
  showResult("idle", localized("The service returns a saved path or explicit cancellation, not image bytes. This view shows neither a live desktop nor a file preview. A display, portal, authenticated session and screen/output grants are required."));

  function setBusy(busy) {
    for (const control of [capture, directory, modal]) control.disabled = busy;
    $("#progress").hidden = !busy;
  }

  YuOsApp.ready.then((app) => {
    const tool = YuOsApp.tool(app, "capture");
    $("#app-id").textContent = app.id;
    capture.disabled = !tool;
    if (!tool) notice.textContent = localized("This entry declares no capture service.");

    form.onsubmit = async (event) => {
      event.preventDefault();
      if (capture.disabled || !tool || !form.reportValidity()) return;
      const path = directory.value.trim();
      if (path && (!path.startsWith("/") || path.includes("\0"))) {
        notice.textContent = localized("Enter an existing authorized absolute Linux directory, or leave it blank for the Host-resolved default.");
        directory.setAttribute("aria-invalid", "true");
        directory.focus();
        return;
      }
      const args = { interactive: false, modal: modal.checked };
      if (path) args.save_dir = path;
      directory.removeAttribute("aria-invalid");
      notice.textContent = "";
      setBusy(true);
      showResult("pending", localized("Waiting for a confirmed saved path or cancellation. If the call fails or times out, the outcome may be unknown; nothing is retried automatically."));
      try {
        const value = await YuOsApp.call(tool.name, args);
        ui.output($("#raw"), value);
        $("#raw-empty").hidden = true;
        if (value?.error) throw new Error(String(value.error));
        if (value?.cancelled === true) record("cancelled", localized("The service explicitly reported cancellation. No saved screenshot is claimed."));
        else if (value?.cancelled === false && typeof value.path === "string" && value.path) record("saved", value.path);
        else record("unknown", localized("The response contains neither an explicit cancellation nor a confirmed saved path. Inspect the response and destination before retrying."));
      } catch (error) {
        notice.textContent = error.message;
        showResult("failed", localized("See the service error. No saved path or cancellation was confirmed; inspect the destination before trying again."));
      } finally {
        setBusy(false);
      }
    };
    directory.oninput = () => {
      if (!directory.hasAttribute("aria-invalid")) return;
      directory.removeAttribute("aria-invalid");
      notice.textContent = "";
    };
  });
})();
