YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  const has = (command) => Boolean(YuOsApp.tool(app, command));
  const pkg = app.id === "pkg";
  let busy = false;
  let entries = [];
  let selected = null;
  let generation = 0;
  let inventory = false;
  ui.showApp(app);

  function call(command, args = {}) {
    const tool = YuOsApp.tool(app, command);
    if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
    return YuOsApp.call(tool.name, args);
  }
  function checked(value) {
    ui.output($("#raw"), value);
    if (value && value.error) throw new Error(String(value.error));
    return value;
  }
  function update() {
    $("#installed").disabled = busy || !has(pkg ? "list" : "installed");
    $("#availability").disabled = busy || !selected?.ready || !has("has");
    $("#desktop").disabled = busy || !selected?.ready || !has("open");
    for (const button of $("#actions").querySelectorAll("button")) button.disabled = busy || !selected?.ready;
    for (const button of $("#maintenance").querySelectorAll("button")) button.disabled = busy;
  }
  async function perform(action, render, failed) {
    if (busy) return;
    busy = true;
    const controls = Array.from(document.querySelectorAll("button, input")).filter((control) => !control.disabled);
    controls.forEach((control) => { control.disabled = true; });
    const result = await ui.run(null, async () => checked(await action()), render, $("#notice"));
    if (result === undefined && failed) failed();
    busy = false;
    controls.forEach((control) => { control.disabled = false; });
    update();
  }
  function clearSelection() {
    generation++;
    selected = null;
    $("#catalog").hidden = false;
    $("#detail").hidden = true;
    $("#back").hidden = true;
    $("#package-name").textContent = localized("Select a package");
    $("#summary").textContent = "";
    $("#description").textContent = "";
    $("#availability-state").textContent = "";
    $("#package-state").textContent = localized("Installation state not checked.");
    $("#metadata").replaceChildren();
    update();
  }
  function renderEntries() {
    const filter = $("#filter").value.trim().toLowerCase();
    const visible = entries.filter((entry) => `${entry.name} ${entry.summary || ""}`.toLowerCase().includes(filter));
    $("#count").textContent = localized("{visible} / {entries} loaded", { visible: visible.length, entries: entries.length });
    const version = generation;
    ui.replace($("#packages"), visible.map((entry) => {
      const row = ui.node("div", null, { class: "app-row" });
      const button = ui.node("button", null, {
        type: "button", class: "app-link", "data-package": entry.name,
      });
      const icon = ui.node("span", entry.name.charAt(0).toUpperCase(), { class: "app-icon", "aria-hidden": "true" });
      const meta = ui.node("span", null, { class: "app-meta" });
      meta.append(ui.node("strong", entry.name), ui.node("small", entry.summary || entry.version || ""));
      button.append(icon, meta);
      button.onclick = () => { if (!busy && version === generation) select(entry.name); };
      const details = ui.node("button", localized("View"), { type: "button", class: "details-button", "aria-label": localized("View {name}", { name: entry.name }) });
      details.onclick = button.onclick;
      row.append(button, details);
      return row;
    }));
    if (!visible.length) ui.replace($("#packages"), [ui.node("p",
      entries.length ? localized("No loaded results match this filter.") : localized("No packages returned. Search the catalog or load inventory."), { class: "empty" })]);
  }
  function browse(loadInventory) {
    if (busy) return;
    clearSelection();
    entries = [];
    inventory = loadInventory;
    $("#hero").hidden = inventory;
    $("#page-title").textContent = inventory ? localized("Installed") : localized("Discover");
    for (const id of ["discover", "installed"]) {
      const active = (id === "installed") === inventory;
      $(`#${id}`).classList.toggle("active", active);
      if (active) $(`#${id}`).setAttribute("aria-current", "page");
      else $(`#${id}`).removeAttribute("aria-current");
    }
    $("#filter").value = "";
    $("#list-title").textContent = inventory ? localized("Installed / package inventory") : localized("Catalog matches");
    $("#inventory-help").textContent = inventory ?
      localized("Read-only installed-state snapshot from the OS. Catalog versions and pending transactions are separate.") : "";
    $("#packages").replaceChildren(ui.node("p", localized("Loading packages..."), { class: "empty" }));
    const command = inventory ? pkg ? "list" : "installed" : "search";
    const args = inventory ? {} : { query: pkg ? [$("#query").value] : $("#query").value, limit: Number($("#limit").value) };
    void perform(() => call(command, args), (value) => {
      const rows = inventory ? value.packages : value.results;
      if (!Array.isArray(rows)) throw new Error(localized("The backend returned no package list."));
      entries = rows.map((row) => typeof row === "string" ? { name: row } : row).filter((row) => typeof row.name === "string");
      renderEntries();
      $("#outcome").textContent = value.truncated ? value.hint || localized("The backend bounded these search results; refine the query or increase the limit.") :
        localized("{entries} package names returned. Select one to read its metadata.", { entries: entries.length });
    }, () => {
      $("#packages").replaceChildren(ui.node("p", localized("Package data is unavailable. See the error above; no empty catalog or inventory is inferred."), { class: "empty" }));
      $("#count").textContent = "";
    });
  }
  function select(name) {
    if (busy) return;
    selected = { name };
    $("#catalog").hidden = true;
    $("#detail").hidden = false;
    $("#back").hidden = false;
    $("#detail-icon").textContent = name.charAt(0).toUpperCase();
    window.scrollTo(0, 0);
    const installed = inventory ? entries.find((entry) => entry.name === name) : null;
    $("#package-state").textContent = installed ?
      localized("Installed in loaded inventory | Installed version: {version}", { version: installed.version || localized("Not reported") }) :
      localized("Installation state unknown. Catalog presence is not installation evidence.");
    $("#package-name").textContent = name;
    $("#summary").textContent = localized("Loading package metadata...");
    $("#description").textContent = "";
    $("#metadata").replaceChildren();
    $("#availability-state").textContent = "";
    const version = generation;
    for (const button of $("#packages").querySelectorAll("button")) button.classList.toggle("selected", button.dataset.package === name);
    void perform(() => call("show", { name }), (value) => {
      if (version !== generation || selected?.name !== name) return;
      if (value.found !== true) { selected = null; throw new Error(localized("Package metadata was not found. No transaction is enabled.")); }
      selected = { ...value, name, ready: true };
      $("#summary").textContent = value.summary || localized("No summary provided.");
      $("#description").textContent = value.description || "";
      const fields = [];
      for (const [label, text] of [
        [localized("Version in catalog"), value.version], [localized("Section"), value.section], [localized("Dependencies"), value.depends],
        [localized("Installed size (KiB)"), value.installed_size], [localized("Homepage (metadata only)"), value.homepage], [localized("Maintainer"), value.maintainer],
      ]) {
        if (text) fields.push(ui.node("dt", label), ui.node("dd", text));
      }
      ui.replace($("#metadata"), fields);
    }, () => {
      selected = null;
      $("#summary").textContent = localized("Package metadata could not be loaded. No transaction target is enabled.");
    });
  }
  const transactions = [
    ["need", localized("Install if missing"), localized("Requests installation only if the backend does not consider the selected package present.")],
    ["upgrade", localized("Upgrade package"), localized("Requests an upgrade of this exact package and any dependencies selected by the system package resolver.")],
    ["install-version", localized("Install exact version"), localized("Requests the exact package version below; this may upgrade or downgrade it.")],
    ["remove", localized("Remove package"), localized("Removes the selected system package. Dependencies and running programs may be affected.")],
    ["purge", localized("Purge package and configuration"), localized("Removes the selected package and its system configuration. This is more destructive than Remove.")],
    ["hold", localized("Hold package version"), localized("Requests a package hold, which affects future system upgrades.")],
    ["unhold", localized("Release package hold"), localized("Releases this package's version hold.")],
    ["update", localized("Refresh package indexes"), localized("Refreshes system-wide package indexes. This is not a catalog-only read.")],
    ["upgrade-all", localized("Upgrade the entire system"), localized("Requests upgrades across the whole system, including packages not selected on this page.")],
  ];
  function renderTransaction(value, command, name) {
    $("#activity").hidden = false;
    const items = [ui.node("h3", `${transactions.find((item) => item[0] === command)[1]} - ${name || localized("system-wide")}`, { class: "prose" })];
    if (value.status === "accepted" || value.accepted === true || value.preflight === "retained") {
      items.push(ui.node("p", localized("Pending OS transaction. Accepted is not installed, upgraded or removed."), { class: "notice" }));
      const receipts = Array.isArray(value.transactions) ? value.transactions : [value];
      for (const receipt of receipts) {
        items.push(ui.node("p", localized("Request: {request_id} | Status: {status}", { request_id: receipt.request_id || localized("Not reported"), status: receipt.status || localized("Not reported") }), { class: "code" }));
      }
      if (Array.isArray(value.failed) && value.failed.length) items.push(ui.node("p", localized("Failed targets: {failed}", { failed: value.failed.join(", ") }), { class: "danger" }));
      $("#outcome").textContent = localized("Handed off to the OS; final outcome is not known here. Inspect with yu package-transactions outside this App. Do not resubmit.");
    } else if (command === "need" && Array.isArray(value.installed) && Array.isArray(value.already_present) && Array.isArray(value.failed)) {
      items.push(ui.node("p", localized("{installed} installed; {already_present} already present; {failed} failed.", { installed: value.installed.length, already_present: value.already_present.length, failed: value.failed.length })));
      for (const [label, packages] of [[localized("Installed by backend"), value.installed], [localized("Already present"), value.already_present], [localized("Failed"), value.failed]]) {
        for (const packageName of packages) items.push(ui.node("p",
          `${label}: ${packageName}${value.errors?.[packageName] ? ` - ${value.errors[packageName]}` : ""}`, { class: packages === value.failed ? "danger" : "prose" }));
      }
      $("#outcome").textContent = value.failed.length ? localized("Installation request has failures; do not treat this as complete success.") :
        value.installed.includes(name) || value.already_present.includes(name) ?
          localized("Backend reported package installation/presence. Reload inventory or check availability for a fresh observation.") :
          localized("No final installation/presence result was reported for the selected package. Inspect state before another request.");
    } else {
      const failed = value.ok === false || ["failed", "denied", "cancelled"].includes(value.status);
      items.push(ui.node("p", failed ? localized("The OS reported failure or refusal. System state still requires inspection.") :
        value.ok === true ? localized("The broker returned ok. This is not independent verification of the resulting system state.") :
          localized("Unknown final outcome. No success is inferred from an unclassified response."), { class: failed ? "danger" : "notice" }));
      const fields = [];
      for (const [label, text] of [
        [localized("Reported status"), value.status], [localized("Request ID"), value.request_id], [localized("Transaction ID"), value.transaction_id], [localized("Mutation ID"), value.mutation_id],
        [localized("Reported action"), value.action], [localized("Exit code"), value.exit_code],
        [localized("Installed after"), value.after?.installed], [localized("Version after"), value.after?.version],
        [localized("Held after"), value.after?.held], [localized("Installed before"), value.before?.installed], [localized("Version before"), value.before?.version],
      ]) {
        if (text !== undefined && text !== null) fields.push(ui.node("dt", label), ui.node("dd", text));
      }
      const details = ui.node("dl", null, { class: "detail-grid" });
      details.append(...fields);
      items.push(details);
      if (value.stderr_tail) items.push(ui.node("pre", value.stderr_tail, { class: "danger" }));
      if (value.stdout_tail) items.push(ui.node("pre", value.stdout_tail));
      $("#outcome").textContent = failed ? localized("Transaction failed or was refused. Inspect authoritative state before another request.") :
        localized("Transaction response received. Review its reported status; no automatic retry or rollback is performed.");
    }
    ui.replace($("#result"), items);
  }
  function transaction(command) {
    if (busy || !has(command)) return;
    const systemWide = command === "update" || command === "upgrade-all";
    const target = selected;
    if (!systemWide && !target?.ready) return;
    const version = generation;
    const [, title, description] = transactions.find((item) => item[0] === command);
    const dialog = ui.node("dialog");
    dialog.append(ui.node("h2", title), ui.node("p", localized("{description} Requires the owning App's live Critical package authority; this confirmation grants nothing.", { description })));
    const form = ui.node("form");
    form.append(ui.node("p", localized("Exact target: {value}", { value: systemWide ? localized("the system package manager") : target.name }), { class: "code" }));
    let versionInput;
    if (command === "install-version") {
      const label = ui.node("label", localized("Exact Debian version"));
      versionInput = ui.node("input", null, { required: "", pattern: "[A-Za-z0-9][A-Za-z0-9.:+~\\-]{0,254}" });
      versionInput.value = target.version || "";
      label.append(versionInput);
      form.append(label);
    }
    const label = ui.node("label", localized("I reviewed this {value} transaction and want to request it once.", { value: systemWide ? localized("system-wide") : localized("exact-package") }));
    const confirm = ui.node("input", null, { type: "checkbox", required: "" });
    label.append(confirm);
    const actions = ui.node("div", null, { class: "toolbar" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const submit = ui.node("button", title, { type: "submit", class: ["remove", "purge", "upgrade-all"].includes(command) ? "danger" : "primary" });
    cancel.onclick = () => dialog.close();
    actions.append(cancel, submit);
    form.append(label, actions);
    form.onsubmit = (event) => {
      event.preventDefault();
      if (busy || !form.reportValidity() || version !== generation || !systemWide && selected !== target) return;
      const name = target?.name;
      const args = systemWide ? {} : command === "need" ? { packages: [name] } : { package: name };
      if (versionInput) args.version = versionInput.value;
      clearSelection();
      entries = [];
      $("#packages").replaceChildren(ui.node("p", localized("Refresh catalog or inventory before selecting another transaction target."), { class: "empty" }));
      $("#count").textContent = "";
      $("#result").replaceChildren(ui.node("p", localized("Transaction requested once. Until confirmed, its outcome is unknown."), { class: "notice" }));
      $("#activity").hidden = false;
      $("#outcome").textContent = localized("System transaction pending. A timeout does not mean that no changes occurred.");
      void perform(() => call(command, args), (value) => renderTransaction(value, command, systemWide ? "" : name), () => {
        $("#result").replaceChildren(ui.node("p", localized("Transaction failed or has an unknown outcome. See the error above and inspect authoritative state before requesting it again."), { class: "danger" }));
        $("#outcome").textContent = localized("No final transaction result confirmed; no automatic retry or rollback.");
      })
        .finally(() => dialog.close());
    };
    dialog.append(form);
    dialog.addEventListener("close", () => dialog.remove());
    document.body.append(dialog);
    dialog.showModal();
  }

  $("#search").onsubmit = (event) => { event.preventDefault(); if ($("#search").reportValidity()) browse(false); };
  $("#installed").onclick = () => browse(true);
  $("#discover").onclick = () => {
    if (busy) return;
    clearSelection();
    if (inventory) {
      inventory = false;
      entries = [];
      $("#filter").value = "";
      $("#list-title").textContent = localized("Explore apps");
      $("#inventory-help").textContent = "";
      $("#outcome").textContent = "";
    }
    renderEntries();
    $("#hero").hidden = false;
    $("#page-title").textContent = localized("Discover");
    $("#discover").classList.add("active");
    $("#discover").setAttribute("aria-current", "page");
    $("#installed").classList.remove("active");
    $("#installed").removeAttribute("aria-current");
  };
  $("#back").onclick = () => {
    if (busy) return;
    clearSelection();
    renderEntries();
  };
  $("#hero-search").onclick = () => $("#query").focus();
  $("#filter").oninput = () => { if (!busy) renderEntries(); };
  $("#availability").hidden = !has("has");
  $("#availability").onclick = () => {
    if (!selected) return;
    const name = selected.name;
    const version = generation;
    void perform(() => call("has", { name }), (value) => {
      if (version !== generation || selected?.name !== name) return;
      $("#availability-state").textContent = value.available === true ?
        value.type === "system" ? localized("Backend reports installed via dpkg: {name}.", { name }) :
          localized("Command availability only, not package installation: {details}", { details: value.details || name }) :
        localized("Backend reports unavailable: {details}", { details: value.details || name });
      $("#package-state").textContent = value.available === true && value.type === "system" ?
        localized("Installed according to the OS availability check | Installed version: {version}", { version: value.version || localized("Not reported") }) :
        localized("Package installation not established by this check.");
    });
  };
  $("#desktop").hidden = !has("open");
  $("#desktop").onclick = () => {
    if (!selected || busy) return;
    const name = selected.name;
    ui.command(app, "open", { name }, (value) => {
      checked(value);
      $("#activity").hidden = false;
      ui.replace($("#result"), [ui.node("p", value.opened === true ? localized("Native Store activation reported for {name}. No installation requested.", { name }) :
        localized("Native activation was not confirmed."))]);
    }, { title: localized("Open the selected package in the native Store"), submitLabel: localized("Open native Store"),
      description: localized("Explicit desktop activation of this same product. This Web entry receives no native package transaction authority."),
      fields: { name: { readOnly: true } } });
  };
  const groups = new Map();
  for (const [command, label] of transactions) {
    if (!pkg || !has(command)) continue;
    const button = ui.node("button", label, { type: "button" });
    button.onclick = () => transaction(command);
    if (["update", "upgrade-all"].includes(command)) $("#maintenance").append(button);
    else {
      const group = ["remove", "purge"].includes(command) ? localized("Remove") :
        ["hold", "unhold"].includes(command) ? localized("Version policy") : localized("Install and update");
      if (!groups.has(group)) {
        const fieldset = ui.node("fieldset", null, { class: "toolbar" });
        fieldset.append(ui.node("legend", group));
        $("#actions").append(fieldset); groups.set(group, fieldset);
      }
      if (["remove", "purge"].includes(command)) button.classList.add("danger");
      groups.get(group).append(button);
    }
  }
  $("#system-actions").hidden = !$("#maintenance").children.length;
  $("#scope").textContent = pkg ?
    localized("This package-management entry can request separately authorized system transactions. Every mutation is explicitly reviewed; browsing never installs anything.") :
    localized("This Store entry exposes catalog, inventory, package details and native activation only. It cannot install, remove or borrow the pkg App's authority.");
  $("#transaction-help").textContent = pkg ?
    localized("Select and inspect a package first. Each action opens a separate confirmation; confirmations start unchecked and are not capability grants.") :
    localized("Unavailable in this entry: no install/remove/upgrade tools are declared. Native Store activation is separate and never runs automatically.");
  renderEntries();
  update();
});
