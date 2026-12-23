YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const root = document.getElementById("workspace");
  const notice = document.getElementById("notice");
  const list = ui.node("div", null, { class: "scroll" });
  const snapshotContext = ui.node("div", localized("No snapshot selected."), { class: "stack", "aria-live": "polite" });
  let busy = false;
  let reviewing = false;
  let repositoryVersion = 0;
  let invalidateSnapshots = () => {};
  ui.showApp(app);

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
  function evidence(title, value) {
    document.getElementById("result-title").textContent = title;
    ui.replace(document.getElementById("result"), [detail(value)]);
  }
  function section(title, text) {
    const card = ui.node("section", null, { class: "card stack" });
    card.append(ui.node("h2", title), ui.node("p", text));
    root.append(card);
    return card;
  }
  function field(parent, label, attributes = {}) {
    const row = ui.node("label", label);
    const input = ui.node("input", null, attributes);
    row.append(input); parent.append(row);
    return input;
  }
  function button(parent, label, action, className = "") {
    const element = ui.node("button", label, { type: "button", class: className });
    element.onclick = () => {
      try { action(element); } catch (error) { notice.textContent = error.message; }
    };
    parent.append(element);
    return element;
  }
  function absolute(value, label) {
    if (!value.startsWith("/") || value.includes("\0") || value.length > 4096) throw new Error(localized("{label} must be an absolute canonical Linux path.", { label }));
    return value;
  }
  async function request(control, command, args, done, status = notice) {
    if (busy) return;
    busy = true;
    try {
      await ui.run(control, () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
        return YuOsApp.call(tool.name, args);
      }, done, status);
    } finally { busy = false; }
  }
  function review(command, args, title, explanation) {
    if (busy || reviewing) return;
    reviewing = true;
    const dialog = ui.node("dialog");
    const form = ui.node("form");
    const check = ui.node("input", null, { type: "checkbox", required: "" });
    const acknowledgment = ui.node("label", localized("I understand the operation and confirm these exact targets."));
    acknowledgment.append(check);
    const status = ui.node("p", "", { class: "notice", role: "status", "aria-live": "polite" });
    const actions = ui.node("div", null, { class: "toolbar" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const execute = ui.node("button", title, { type: "submit", class: ["forget", "retention", "delete", "rollback"].includes(command) ? "danger" : "primary" });
    actions.append(cancel, execute);
    form.append(ui.node("p", explanation), detail(args), acknowledgment, status, actions);
    form.onsubmit = async (event) => {
      event.preventDefault();
      if (!check.checked || busy) return;
      cancel.disabled = true;
      const callArgs = { ...args };
      if (["restore", "forget", "retention", "rollback"].includes(command)) callArgs.confirm = true;
      await request(execute, command, callArgs, (value) => {
        evidence(title, value);
        invalidateSnapshots();
        notice.textContent = localized("Response received. Reload snapshots or inspect status before another operation. No automatic retry.");
        dialog.close();
      }, status);
      cancel.disabled = false;
      check.checked = false;
      if (dialog.open) status.append(ui.node("span", localized(" An interrupted request may have completed. Check state before retrying.")));
    };
    cancel.onclick = () => dialog.close();
    dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
    dialog.addEventListener("close", () => { reviewing = false; dialog.remove(); });
    dialog.append(ui.node("h2", title), form);
    document.body.append(dialog); dialog.showModal();
  }
  function renderSnapshots(value, selection) {
    selection.value = "";
    snapshotContext.textContent = localized("No snapshot selected from this result.");
    const items = value && (Array.isArray(value.snapshots) ? value.snapshots : Array.isArray(value.items) ? value.items : null);
    if (!items) {
      ui.replace(list, [ui.node("p", localized("The service did not supply a structured snapshot list. Inspect its evidence or enter a known exact ID."), { class: "muted" }), detail(value)]);
      return;
    }
    if (items.some((item) => !item || typeof item !== "object" || Array.isArray(item))) throw new Error(localized("The service returned an unrecognized snapshot record. No recovery action was taken."));
    if (!items.length) { ui.replace(list, [ui.node("p", localized("No snapshots returned for this source."), { class: "empty" })]); return; }
    ui.table(list, items, [
      { label: localized("Snapshot ID"), value: (item) => item.id || item.short_id || localized("Not reported") },
      { label: localized("Created"), value: (item) => item.time || item.created_at || localized("Not reported") },
      { label: localized("Source / scope"), value: (item) => Array.isArray(item.paths) ? item.paths.join(", ") : item.source || localized("Not reported") },
      { label: localized("Host / backend"), value: (item) => item.hostname || item.backend || localized("Not reported") },
      { label: localized("Description / tags"), value: (item) => item.description || (Array.isArray(item.tags) ? item.tags.join(", ") : item.tags) || localized("Not reported") },
    ], { label: localized("Select"), run: (item) => {
      selection.value = item.id || item.short_id || "";
      ui.replace(snapshotContext, [ui.node("h3", localized("Selected snapshot: {value}", { value: selection.value })), detail(item)]);
      evidence(localized("Selected snapshot record (not a restore preview)"), item);
    } });
  }

  if (app.id === "backup-center") {
    const repoCard = section(localized("Local backup repository"), localized("Choose a mounted, canonical local Restic repository and an OS credential reference. Passwords are never entered here."));
    const repo = field(repoCard, localized("Repository path"), { placeholder: "/mnt/backups/restic", autocomplete: "off" });
    const credential = field(repoCard, localized("Credential reference (namespace/name)"), { placeholder: "backups/restic", autocomplete: "off" });
    const repoActions = ui.node("div", null, { class: "toolbar" }); repoCard.append(repoActions);
    function repository() {
      if (!/^[A-Za-z0-9_.:-]+\/[A-Za-z0-9_.:-]+$/.test(credential.value.trim())) throw new Error(localized("Use a stored credential reference in namespace/name form, not a password."));
      return { repo: absolute(repo.value.trim(), localized("Repository")), credential: credential.value.trim() };
    }
    const history = section(localized("Repository snapshots"), localized("Loading snapshots does not create, restore or remove data."));
    history.append(list); ui.replace(list, [ui.node("p", localized("No repository has been loaded."), { class: "empty" })]);
    const selected = field(history, localized("Snapshot ID"), { placeholder: localized("Select an exact snapshot ID; latest is allowed only for restore"), autocomplete: "off" });
    history.append(snapshotContext);
    selected.oninput = () => {
      snapshotContext.textContent = selected.value.trim() === "latest" ?
        localized("Latest is resolved by the OS at execution time; date, source and exact ID are not established here.") :
        localized("Typed snapshot ID: date and source scope have not been inspected.");
    };
    function snapshot(allowLatest) {
      const value = selected.value.trim();
      if (!(allowLatest && value === "latest") && !/^[0-9a-fA-F]{8,64}$/.test(value)) throw new Error(localized("Select an exact 8-64 hexadecimal snapshot ID.") + (allowLatest ? localized(" Restore also accepts latest.") : ""));
      return value;
    }
    const invalidate = () => {
      repositoryVersion++;
      selected.value = "";
      snapshotContext.textContent = localized("No snapshot selected for this repository.");
      ui.replace(list, [ui.node("p", localized("Repository snapshot state requires a fresh query."), { class: "empty" })]);
    };
    repo.oninput = invalidate; credential.oninput = invalidate;
    invalidateSnapshots = invalidate;
    button(repoActions, localized("Load snapshots"), (control) => {
      const args = repository(); const version = repositoryVersion;
      void request(control, "snapshots", args, (value) => { if (version === repositoryVersion) renderSnapshots(value, selected); });
    }, "primary");
    button(repoActions, localized("Check repository integrity"), (control) => {
      const args = repository();
      void request(control, "check", args, (value) => evidence(localized("Repository check: {repo}", { repo: args.repo }), value));
    });
    const backupCard = ui.node("details", null, { class: "card stack" });
    backupCard.append(ui.node("summary", localized("Create a data backup")), ui.node("p", localized("The OS validates repository and source permissions. No schedule or background backup is created.")));
    const source = field(backupCard, localized("Source path"), { placeholder: "/home/user/Documents", autocomplete: "off" });
    const tag = field(backupCard, localized("Optional backup tag"), { placeholder: "documents", maxlength: "128" });
    button(backupCard, localized("Review backup..."), () => {
      const args = { ...repository(), source: absolute(source.value.trim(), localized("Source")) };
      if (tag.value.trim()) {
        if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(tag.value.trim())) throw new Error(localized("Tag must use letters, digits, dot, underscore or hyphen."));
        args.tag = tag.value.trim();
      }
      review("backup", args, localized("Create backup"), localized("Read the selected source into this repository using its stored credential. This can take time; do not retry an uncertain request."));
    }, "primary");
    const restoreCard = section(localized("Restore selected snapshot"), localized("Choose the destination explicitly. Restoring can write into existing data; a successful request is not a verified recovery exercise."));
    const destination = field(restoreCard, localized("Restore destination"), { placeholder: "/home/user/Restore", autocomplete: "off" });
    button(restoreCard, localized("Review restore..."), () => review("restore", {
      ...repository(), snapshot: snapshot(true), destination: absolute(destination.value.trim(), localized("Destination")),
    }, localized("Restore backup"), localized("Review the repository, snapshot and destination carefully. Exact destination backup authority is required. If latest was entered, the OS resolves it at execution; no exact dated snapshot has been previewed.")));
    root.append(backupCard);
    const advanced = ui.node("details", null, { class: "card stack" });
    advanced.append(ui.node("summary", localized("Repository setup and destructive retention")));
    button(advanced, localized("Initialize repository..."), () => review("init", repository(), localized("Initialize repository"), localized("Creates a repository at the chosen path. This does not discover or import another App's backups.")));
    button(advanced, localized("Forget selected snapshot..."), () => review("forget", {
      ...repository(), snapshot: snapshot(false),
    }, localized("Forget snapshot"), localized("This removes the exact snapshot from the repository. No undo is promised.")), "danger");
    const daily = field(advanced, localized("Daily snapshots to keep (0-365)"), { type: "number", min: "0", max: "365", step: "1", value: "7" });
    const weekly = field(advanced, localized("Weekly snapshots to keep (0-260)"), { type: "number", min: "0", max: "260", step: "1", value: "4" });
    const monthly = field(advanced, localized("Monthly snapshots to keep (0-120)"), { type: "number", min: "0", max: "120", step: "1", value: "12" });
    button(advanced, localized("Review retention..."), () => {
      const args = repository();
      for (const [name, label, input, max] of [["daily", localized("Daily snapshots to keep"), daily, 365], ["weekly", localized("Weekly snapshots to keep"), weekly, 260], ["monthly", localized("Monthly snapshots to keep"), monthly, 120]]) {
        const value = Number(input.value);
        if (input.value === "" || !Number.isInteger(value) || value < 0 || value > max) throw new Error(localized("{name} must be 0-{max}.", { name: label, max }));
        args[`keep_${name}`] = value;
      }
      review("retention", args, localized("Apply retention"), localized("Snapshots outside this retention policy may be removed. Zero does not preserve that time bucket. This is not a preview and there is no undo."));
    }, "danger");
    root.append(advanced);
  } else if (app.id === "system-snapshot") {
    const overview = section(localized("Whole-system recovery"), localized("These recovery points are separate from data backups. The OS owns snapshot backends, the index and rollback scheduling."));
    const actions = ui.node("div", null, { class: "toolbar" }); overview.append(actions);
    button(actions, localized("Inspect recovery backend"), (control) => void request(control, "status", {}, (value) => evidence(localized("System recovery status"), value)));
    const history = section(localized("System snapshots"), localized("No recovery point is created or activated on page load or selection."));
    history.append(list); ui.replace(list, [ui.node("p", localized("System snapshots have not been loaded."), { class: "empty" })]);
    const selected = field(history, localized("Exact system snapshot ID"), { placeholder: localized("snap_<32 lowercase hex digits>"), autocomplete: "off" });
    history.append(snapshotContext);
    selected.oninput = () => { snapshotContext.textContent = localized("Typed recovery point: date, backend and machine-wide scope have not been inspected."); };
    invalidateSnapshots = () => {
      selected.value = "";
      snapshotContext.textContent = localized("Recovery point selection cleared. Reload the snapshot list after this request.");
      ui.replace(list, [ui.node("p", localized("Recovery points require a fresh query."), { class: "empty" })]);
    };
    function systemId() {
      if (!/^snap_[0-9a-f]{32}$/.test(selected.value.trim())) throw new Error(localized("System snapshot IDs use snap_ followed by 32 lowercase hexadecimal digits."));
      return selected.value.trim();
    }
    button(actions, localized("Load recovery points"), (control) => void request(control, "list", {}, (value) => renderSnapshots(value, selected)), "primary");
    const create = ui.node("details", null, { class: "card stack" });
    create.append(ui.node("summary", localized("Create a recovery point")), ui.node("p", localized("A recovery point is machine-wide and needs system snapshot authority.")));
    const description = field(create, localized("Description (optional)"), { placeholder: localized("Before a planned system change") });
    button(create, localized("Review creation..."), () => review("create", description.value.trim() ? { description: description.value.trim() } : {}, localized("Create system snapshot"), localized("Create a whole-system recovery point using the available OS backend.")), "primary");
    const recovery = section(localized("Selected recovery point"), localized("Rollback is not an immediate verified restore and may be scheduled by the OS. Save work and inspect returned scheduling evidence."));
    button(recovery, localized("Review rollback..."), () => review("rollback", { id: systemId() }, localized("Request system rollback"), localized("This can replace machine-wide state. Read the OS response for scheduling and any further required steps.")), "danger");
    button(recovery, localized("Delete recovery point..."), () => review("delete", { id: systemId() }, localized("Delete system snapshot"), localized("This permanently removes the selected recovery point. It is not a rollback operation.")), "danger");
    root.append(create);
  } else {
    root.append(ui.node("p", localized("This identity has no supported backup or system-recovery interface."), { class: "empty" }));
  }
}).catch((error) => {
  document.getElementById("notice").textContent = localized("Recovery UI unavailable: {message}", { message: error.message });
});
