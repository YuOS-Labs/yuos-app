YuOsApp.ready.then((app) => {
  "use strict";
  const ui = YuOsUi;
  const $ = (id) => document.getElementById(id);
  const { localized, language: locale } = YuOsApp;
  const previewLabel = localized("Preview is plain text. Hiding it does not clear the system selection.");
  let busy = false;
  let reviewing = false;
  let selectionVersion = 0;
  ui.showApp(app);
  if (app.id === "panel-clipboard") {
    $("selection-workspace").hidden = true;
    $("native-history").hidden = false;
    $("history-nav").hidden = false;
    $("history-actions").hidden = false;
    $("title").textContent = localized("CopyQ history");
    $("history-refresh").disabled = true;
    historyWorkspace();
    return;
  }
  if (app.id !== "clipboard-manager") {
    $("selection-workspace").hidden = true;
    $("notice").textContent = localized("This identity has no supported clipboard interface.");
    return;
  }
  $("selection-workspace").hidden = false;
  $("selection-nav").hidden = false;
  $("selection-actions").hidden = false;
  $("title").textContent = selectionName(selection());

  function historyWorkspace() {
    const relative = new Intl.RelativeTimeFormat(locale, { style: "short" });
    let selected = null;
    let loading = false;
    function select(entry) {
      selected = entry;
      $("history-preview").textContent = entry ? entry.preview : localized("No history item selected.");
      $("history-time").textContent = entry?.copied_at || localized("Copy time not reported.");
      $("history-identity").textContent = entry ? entry.identity : "";
      $("history-restore").disabled = loading || !entry;
      $("history-remove").disabled = loading || !entry;
      for (const control of $("history-items").querySelectorAll("button")) {
        control.setAttribute("aria-pressed", String(control.dataset.identity === (entry && entry.identity)));
      }
    }
    function hide(message = localized("History previews are hidden locally. Load history explicitly to view it again.")) {
      ui.replace($("history-items"), [ui.node("p", message, { class: "list-message" })]);
      select(null);
      $("history-refresh").disabled = true;
    }
    function age(time) {
      const number = /^\d+$/.test(time) ? Number(time) : NaN;
      const date = Number.isFinite(number) ? (number > 1e10 ? number : number * 1000) : Date.parse(time);
      if (!Number.isFinite(date)) return time;
      const minutes = Math.max(0, Math.floor((Date.now() - date) / 60000));
      if (minutes < 60) return relative.format(-minutes, "minute");
      if (minutes < 1440) return relative.format(-Math.floor(minutes / 60), "hour");
      return relative.format(-Math.floor(minutes / 1440), "day");
    }
    function show(value) {
      if (!value || !Array.isArray(value.entries) || value.entries.length > 20 ||
          value.entries.some((entry) => !entry || typeof entry.identity !== "string" ||
            !/^[A-Za-z0-9+/]{43}=$/.test(entry.identity) || typeof entry.preview !== "string" ||
            Array.from(entry.preview).length > 181 || entry.preview.includes("\0") ||
            entry.copied_at !== null && typeof entry.copied_at !== "string")) {
        hide(localized("The service returned an invalid history response. No entries are displayed."));
        throw new Error(localized("Invalid OS clipboard history result."));
      }
      select(null);
      const controls = value.entries.map((entry, index) => {
        const control = ui.node("button", `${index + 1}. ${entry.preview || localized("(Whitespace-only text)")}`, {
          class: "history-row", type: "button", "aria-pressed": "false",
        });
        control.dataset.identity = entry.identity;
        control.onclick = () => select(entry);
        if (entry.copied_at) control.append(ui.node("span", age(entry.copied_at), { class: "age" }));
        return control;
      });
      ui.replace($("history-items"), controls.length ? controls : [
        ui.node("p", localized("CopyQ returned no eligible text history items."), { class: "list-message" }),
      ]);
      $("history-state").textContent = localized("{count} text previews · up to 20, 180 characters each", { count: controls.length });
    }
    async function load(control) {
      if (loading) return;
      loading = true;
      hide(localized("Reading CopyQ history…"));
      $("history-hide").disabled = true;
      $("history-clear").disabled = true;
      $("history-load").disabled = true;
      try {
        const value = await ui.run(control, () => {
          const tool = YuOsApp.tool(app, "history.list");
          if (!tool) throw new Error(localized("This identity does not declare history.list."));
          return YuOsApp.call(tool.name, {});
        }, show, $("notice"));
        if (value === undefined) {
          hide(localized("History could not be loaded. The service error is shown above."));
          $("history-state").textContent = localized("History unavailable or invalid.");
        }
      } finally {
        loading = false;
        $("history-hide").disabled = false;
        $("history-clear").disabled = false;
        $("history-load").disabled = false;
        $("history-refresh").disabled = false;
        select(selected);
      }
    }
    function review(command) {
      if (loading || command !== "history.clear" && !selected) return;
      const identity = selected && selected.identity;
      try {
        ui.command(app, command, command === "history.clear" ? {} : { identity }, (value) => {
          hide(localized("History changed or may now be stale. Load it explicitly before another item action."));
          $("history-state").textContent = localized("Action response received; no automatic retry or refresh.");
          ui.output($("history-result"), value);
          $("notice").textContent = localized("Inspect history again before another change. No undo is promised.");
        }, {
          title: command === "history.clear" ? localized("Clear CopyQ history?") :
            command === "history.restore" ? localized("Restore selected history item?") : localized("Delete selected history item?"),
          description: command === "history.restore" ?
            localized("This replaces the live clipboard. The OS separately requires clipboard.write:selection as well as history read/write. It does not read the current selection.") :
            command === "history.clear" ?
              localized("This permanently removes every item from CopyQ's configured clipboard history tab. Custom tabs and the live selection are not changed.") :
              localized("This deletes only the selected unchanged history item. If it changed or disappeared, refresh instead of guessing its position."),
          submitLabel: command === "history.clear" ? localized("Clear history") :
            command === "history.restore" ? localized("Restore to clipboard") : localized("Delete history item"),
          fields: {
            identity: { label: localized("Selected item identity"), readOnly: true },
            confirm: { label: localized("I confirm clearing this existing clipboard history.") },
          },
        });
        const dialog = document.querySelector?.("dialog[open]");
        if (dialog) {
          dialog.toggleAttribute("data-destructive", command !== "history.restore");
          dialog.querySelector(".toolbar button[type=button]").textContent = localized("Cancel");
        }
      } catch (error) { $("notice").textContent = error.message; }
    }
    $("history-load").onclick = (event) => { void load(event.currentTarget); };
    $("history-refresh").onclick = (event) => { void load(event.currentTarget); };
    $("history-hide").onclick = () => { hide(); $("history-state").textContent = localized("Only local previews were hidden. System history and selection are unchanged."); };
    $("history-restore").onclick = () => review("history.restore");
    $("history-remove").onclick = () => review("history.remove");
    $("history-clear").onclick = () => review("history.clear");
  }

  function detail(value) {
    if (value === null || value === undefined) return ui.node("p", localized("Not reported"), { class: "muted" });
    if (typeof value !== "object") return ui.node("p", String(value), { class: "prose" });
    const box = ui.node("div", null, { class: "stack" });
    if (Array.isArray(value)) {
      if (!value.length) box.append(ui.node("p", localized("No records returned."), { class: "muted" }));
      for (const item of value) box.append(detail(item));
    } else {
      const grid = ui.node("dl", null, { class: "detail-grid" });
      for (const [key, item] of Object.entries(value)) {
        grid.append(ui.node("dt", key.replaceAll("_", " ")));
        const cell = ui.node("dd"); cell.append(detail(item)); grid.append(cell);
      }
      box.append(grid.children.length ? grid : ui.node("p", localized("No additional fields returned."), { class: "muted" }));
    }
    return box;
  }
  function selection(withMime = false) {
    const args = { primary: $("selection-primary").checked };
    const mime = $("mime").value.trim();
    if (withMime && mime) {
      if (mime.length > 255 || !mime.includes("/") || mime.startsWith("-") || /[\s\u0000-\u001f]/.test(mime)) throw new Error(localized("Enter a MIME type without whitespace or controls, or leave it blank for the OS default."));
      args.mime = mime;
    }
    return args;
  }
  function selectionName(args) { return args.primary ? localized("Primary selection") : localized("Clipboard selection"); }
  function evidence(title, value) {
    $("result-title").textContent = title;
    ui.replace($("result"), [detail(value)]);
  }
  async function request(control, command, args, done, status = $("notice"), guardSelection = true) {
    if (busy) return;
    busy = true;
    const version = selectionVersion;
    try {
      await ui.run(control, () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
        return YuOsApp.call(tool.name, args);
      }, (value) => { if (!guardSelection || version === selectionVersion) done(value); }, status);
    } finally { busy = false; }
  }
  function clearPreview() {
    $("content").textContent = localized("No selection content is displayed.");
    $("content-label").textContent = previewLabel;
  }
  function reset() {
    selectionVersion++;
    clearPreview();
    ui.replace($("types"), [ui.node("p", localized("Formats have not been loaded for this selection."), { class: "muted" })]);
    evidence(localized("Clipboard evidence"), localized("Selection or MIME changed. Read again explicitly; no clipboard access occurred."));
  }
  function changeSelection() {
    const { primary } = selection();
    $("title").textContent = selectionName({ primary });
    $(primary ? "nav-primary" : "nav-clipboard").setAttribute("aria-current", "true");
    $(primary ? "nav-clipboard" : "nav-primary").removeAttribute("aria-current");
    reset();
  }
  function review(command, args) {
    if (busy || reviewing) return;
    reviewing = true;
    const dialog = ui.node("dialog"); const form = ui.node("form");
    const check = ui.node("input", null, { type: "checkbox", required: "" });
    const label = ui.node("label", localized(command === "clear" ? "I confirm clearing the {selection}." : "I confirm replacing the {selection}.", { selection: selectionName(args).toLowerCase() })); label.append(check);
    const status = ui.node("p", "", { class: "notice", role: "status", "aria-live": "polite" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const execute = ui.node("button", command === "clear" ? localized("Clear selection") : localized("Write source file"), { type: "submit", class: "danger" });
    const actions = ui.node("div", null, { class: "toolbar" }); actions.append(cancel, execute);
    form.append(ui.node("p", command === "clear" ?
      localized("This clears only the selected Wayland selection, not CopyQ history. No undo is promised.") :
      localized("This replaces the selected Wayland selection from the exact authorized source file. It does not import history or use the browser clipboard.")),
      detail({ [localized("selection")]: selectionName(args), [localized("source")]: args.source || localized("Not applicable"), MIME: args.mime || localized("OS default (argument omitted)") }), label, status, actions);
    form.onsubmit = async (event) => {
      event.preventDefault();
      if (!check.checked || busy) return;
      cancel.disabled = true;
      await request(execute, command, command === "clear" ? { ...args, confirm: true } : args, (value) => {
        clearPreview();
        evidence(`${command === "clear" ? localized("Clear response") : localized("Write response")}: ${selectionName(args)}`, value);
        $("notice").textContent = localized("Response received. Read or inspect the selection explicitly before another change; no automatic retry.");
        dialog.close();
      }, status, false);
      cancel.disabled = false; check.checked = false;
      if (dialog.open) status.append(ui.node("span", " " + localized("The effect may be unknown. Inspect the selection before retrying.")));
    };
    cancel.onclick = () => dialog.close();
    dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
    dialog.addEventListener("close", () => { reviewing = false; dialog.remove(); });
    dialog.append(ui.node("h2", command === "clear" ? localized("Clear selection?") : localized("Review clipboard write")), form);
    document.body.append(dialog); dialog.showModal();
  }
  $("selection-clipboard").onchange = changeSelection;
  $("selection-primary").onchange = changeSelection;
  $("nav-clipboard").onclick = () => $("selection-clipboard").click();
  $("nav-primary").onclick = () => $("selection-primary").click();
  $("mime").oninput = reset;
  $("hide-content").onclick = clearPreview;
  $("read").onclick = (event) => {
    try {
      const args = selection(true);
      void request(event.currentTarget, "read", args, (value) => {
        $("content-label").textContent = localized("{selection} content (explicit read; may now be stale)", { selection: selectionName(args) });
        const empty = localized("(Empty text returned.)");
        if (value && typeof value.text === "string") $("content").textContent = value.text || empty;
        else if (typeof value === "string") $("content").textContent = value || empty;
        else {
          $("content").textContent = localized("The service did not return a text field. Binary or unavailable content is not decoded or rendered here.");
          evidence(localized("Read response metadata"), value);
        }
      });
    } catch (error) { $("notice").textContent = error.message; }
  };
  $("status").onclick = (event) => {
    const args = selection();
    void request(event.currentTarget, "status", args, (value) => evidence(localized("{selection} status", { selection: selectionName(args) }), value));
  };
  $("load-types").onclick = (event) => {
    const args = selection();
    void request(event.currentTarget, "types", args, (value) => {
      const types = value && Array.isArray(value.types) ? value.types : null;
      if (!types) { evidence(localized("Format response"), value); return; }
      const buttons = [];
      for (const mime of types) {
        if (typeof mime !== "string") continue;
        const control = ui.node("button", mime, { type: "button", "aria-pressed": String($("mime").value === mime) });
        control.onclick = () => {
          $("mime").value = mime;
          clearPreview();
          selectionVersion++;
          for (const button of buttons) button.setAttribute("aria-pressed", String(button === control));
        };
        buttons.push(control);
      }
      ui.replace($("types"), buttons.length ? buttons : [ui.node("p", localized("No MIME formats returned for this selection."), { class: "muted" })]);
    });
  };
  $("write-form").onsubmit = (event) => {
    event.preventDefault();
    try {
      const source = $("source").value.trim();
      if (!source.startsWith("/") || source.length > 4096 || /[\u0000-\u001f]/.test(source)) throw new Error(localized("Choose an absolute canonical non-symlink source path on the OS filesystem."));
      review("write", { ...selection(true), source });
    } catch (error) { $("notice").textContent = error.message; }
  };
  $("clear").onclick = () => review("clear", selection());
}).catch((error) => {
  document.getElementById("notice").textContent = YuOsApp.localized("Clipboard UI unavailable: {error}", { error: error.message });
});
