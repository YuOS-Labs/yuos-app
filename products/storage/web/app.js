YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const $ = (id) => document.getElementById(id);
  ui.showApp(app);
  let busy = false;
  let reviewing = false;
  let selected = null;

  function updateActions() {
    const target = $("device").value.trim();
    const ready = /^\/dev\/[A-Za-z0-9._/+:-]+$/.test(target);
    const record = selected?.path === target ? selected.item : null;
    const mounts = record && (Array.isArray(record.mountpoints) ? record.mountpoints.filter(Boolean) :
      typeof record.mountpoint === "string" ? record.mountpoint ? [record.mountpoint] : [] : null);
    for (const command of ["health", "check", "mount", "unmount", "eject"]) {
      $(command).disabled = busy || !ready || command === "mount" && Boolean(mounts?.length) ||
        command === "unmount" && mounts !== null && mounts.length === 0;
    }
    $("selected").textContent = !target ? localized("No device selected.") :
      localized("{target} | {value} | Selection performs no operation.", { target, value: record ? mounts === null ? localized("Mount state not reported") : mounts.length ? localized("Mounted at {mounts}", { mounts: mounts.join(", ") }) : localized("Not mounted in inventory") :
        localized("Current state not checked") });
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
        const cell = ui.node("dd");
        cell.append(detail(item));
        grid.append(cell);
      }
      if (!grid.children.length) box.append(ui.node("p", localized("No additional fields returned."), { class: "muted" }));
      box.append(grid);
    }
    return box;
  }
  function device() {
    const value = $("device").value.trim();
    if (!/^\/dev\/[A-Za-z0-9._/+:-]+$/.test(value) || value.split("/").slice(2).some((part) => !part || part === "." || part === "..")) {
      throw new Error(localized("Enter an exact canonical Linux block-device path, such as /dev/sdb1."));
    }
    return value;
  }
  async function request(button, command, args, done, notice = $("notice")) {
    if (busy) return;
    busy = true;
    updateActions();
    try {
      await ui.run(button, () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("This App does not declare {command}.", { command }));
        return YuOsApp.call(tool.name, args);
      }, done, notice);
    } finally { busy = false; updateActions(); }
  }
  function evidence(title, value) {
    $("result-title").textContent = title;
    ui.replace($("result"), [detail(value)]);
  }
  function review(command, title, description) {
    if (reviewing || busy) return;
    let target;
    try { target = device(); } catch (error) { $("notice").textContent = error.message; return; }
    reviewing = true;
    const dialog = ui.node("dialog");
    const form = ui.node("form");
    const check = ui.node("input", null, { type: "checkbox", required: "", name: "acknowledge" });
    const label = ui.node("label", localized("I confirm \"{title}\" for {target}.", { title, target }));
    label.append(check);
    const notice = ui.node("p", "", { class: "notice", role: "status", "aria-live": "polite" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const execute = ui.node("button", title, { type: "submit", class: "primary" });
    const actions = ui.node("div", null, { class: "toolbar" });
    actions.append(cancel, execute);
    form.append(ui.node("p", description), ui.node("p", target, { class: "code" }), label, notice, actions);
    form.onsubmit = async (event) => {
      event.preventDefault();
      if (!check.checked || busy) return;
      cancel.disabled = true;
      await request(execute, command, { device: target }, (value) => {
        evidence(`${title}: ${target}`, value);
        selected = null;
        ui.replace($("devices"), [ui.node("p", localized("Reload devices after this request."), { class: "empty" })]);
        $("notice").textContent = localized("Response received. Refresh devices before another change; no automatic retry was made.");
        dialog.close();
      }, notice);
      cancel.disabled = false;
      check.checked = false;
      if (dialog.open) notice.append(ui.node("span", localized(" The outcome may be unknown. Inspect device state before retrying.")));
    };
    cancel.onclick = () => dialog.close();
    dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
    dialog.addEventListener("close", () => { reviewing = false; dialog.remove(); });
    dialog.append(ui.node("h2", title), form);
    document.body.append(dialog);
    dialog.showModal();
  }
  function inventory(value) {
    $("device").value = "";
    selected = null;
    updateActions();
    const devices = value && (Array.isArray(value.devices) ? value.devices : Array.isArray(value.blockdevices) ? value.blockdevices : null);
    if (!devices) {
      ui.replace($("devices"), [ui.node("p", localized("The service did not supply a structured device list. You can enter a known canonical device path below."), { class: "muted" }), detail(value)]);
      return;
    }
    const flat = [];
    function collect(items, parent = "") {
      for (const item of items) {
        if (!item || typeof item !== "object" || Array.isArray(item)) throw new Error(localized("The storage service returned an unrecognized device record. No device action was taken."));
        flat.push({ item, parent });
        if (Array.isArray(item.children)) collect(item.children, item.device || item.path || item.name || localized("Unidentified device"));
      }
    }
    collect(devices);
    if (!flat.length) {
      ui.replace($("devices"), [ui.node("p", localized("No devices were returned by the storage service."), { class: "empty" })]);
      return;
    }
    ui.table($("devices"), flat, [
      { label: localized("Device / volume"), value: ({ item }) => item.device || item.path || item.name || localized("Not reported") },
      { label: localized("Parent device"), value: ({ parent, item }) => parent || item.pkname || localized("Not reported") },
      { label: localized("Type / filesystem"), value: ({ item }) => [item.type, item.fstype].filter(Boolean).join(" / ") || localized("Not reported") },
      { label: localized("Model"), value: ({ item }) => item.model || localized("Not reported") },
      { label: localized("Size"), value: ({ item }) => item.size ?? localized("Not reported") },
      { label: localized("Mount point"), value: ({ item }) => Array.isArray(item.mountpoints) ? item.mountpoints.filter(Boolean).join(", ") || localized("Not mounted") : item.mountpoint ?? localized("Not reported") },
    ], { label: localized("Select"), run: ({ item }) => {
      const path = item.device || item.path || (typeof item.name === "string" && item.name.startsWith("/dev/") ? item.name : "");
      $("device").value = path;
      selected = { path, item };
      updateActions();
      evidence(localized("Selected device record (inventory snapshot)"), item);
    } });
  }
  $("refresh").onclick = (event) => void request(event.currentTarget, "status", {}, inventory);
  $("device").oninput = () => { selected = null; updateActions(); };
  $("health").onclick = (event) => {
    try {
      const target = device();
      void request(event.currentTarget, "health", { device: target }, (value) => evidence(localized("Health: {target}", { target }), value));
    } catch (error) { $("notice").textContent = error.message; }
  };
  $("check").onclick = () => review("check", localized("Run read-only filesystem check"), localized("The OS only checks supported offline filesystems. It never repairs or formats them. A mounted or unsupported device may be refused."));
  $("mount").onclick = () => review("mount", localized("Mount device"), localized("Request a mount for this exact device through the OS service. This does not grant file access to other Apps."));
  $("unmount").onclick = () => review("unmount", localized("Unmount device"), localized("Files on this device may become unavailable. Close users of the mount first."));
  $("eject").onclick = () => review("eject", localized("Eject device"), localized("The OS may unmount and power off the selected device. Do not remove it until the returned evidence confirms the outcome."));
  updateActions();
  if (app.id !== "storage-manager") {
    ui.replace($("workspace"), [ui.node("p", localized("This interface is only available to the Storage Manager entry."), { class: "empty" })]);
  }
}).catch((error) => {
  document.getElementById("notice").textContent = localized("Storage UI unavailable: {message}", { message: error.message });
});
