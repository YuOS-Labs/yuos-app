YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const root = document.getElementById("workspace");
  const notice = document.getElementById("notice");
  let busy = false;
  let reviewing = false;
  let invalidateSelection = () => {};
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
      box.append(grid.children.length ? grid : ui.node("p", localized("No additional evidence returned."), { class: "muted" }));
    }
    return box;
  }
  function evidence(title, value) {
    document.getElementById("result-title").textContent = title;
    ui.replace(document.getElementById("result"), [detail(value)]);
  }
  function section(title, text) {
    const card = ui.node("section", null, { class: "card stack" });
    card.append(ui.node("h2", title), ui.node("p", text)); root.append(card); return card;
  }
  function field(parent, label, attributes = {}) {
    const row = ui.node("label", label);
    const input = ui.node("input", null, attributes);
    row.append(input); parent.append(row); return input;
  }
  function choose(parent, label, choices) {
    const row = ui.node("label", label); const select = ui.node("select");
    for (const [value, text] of choices) select.append(ui.node("option", text, { value }));
    row.append(select); parent.append(row); return select;
  }
  function button(parent, label, action, className = "") {
    const control = ui.node("button", label, { type: "button", class: className });
    control.onclick = () => { try { action(control); } catch (error) { notice.textContent = error.message; } };
    parent.append(control); return control;
  }
  async function request(control, command, args, done, status = notice) {
    if (busy) return;
    busy = true;
    try {
      return await ui.run(control, () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
        return YuOsApp.call(tool.name, args);
      }, done, status);
    } finally { busy = false; }
  }
  function token(input, name) {
    const value = input.value.trim();
    if (!/^[0-9a-fA-F]{32}$/.test(value)) throw new Error(localized("{name} must be exactly 32 hexadecimal characters.", { name }));
    return value;
  }
  function review(command, args, title, explanation, confirm = false) {
    if (busy || reviewing) return;
    reviewing = true;
    const dialog = ui.node("dialog"); const form = ui.node("form");
    const check = ui.node("input", null, { type: "checkbox", required: "" });
    const label = ui.node("label", localized("I understand the impact and confirm this exact change.")); label.append(check);
    const status = ui.node("p", "", { class: "notice", role: "status", "aria-live": "polite" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const execute = ui.node("button", title, { type: "submit", class: "danger" });
    const actions = ui.node("div", null, { class: "toolbar" }); actions.append(cancel, execute);
    form.append(ui.node("p", explanation), detail(args), label, status, actions);
    form.onsubmit = async (event) => {
      event.preventDefault();
      if (!check.checked || busy) return;
      cancel.disabled = true;
      await request(execute, command, confirm ? { ...args, confirm: true } : args, (value) => {
        evidence(title, value);
        invalidateSelection();
        notice.textContent = localized("Response received. Reload policy state before another change. No automatic retry.");
        dialog.close();
      }, status);
      cancel.disabled = false;
      check.checked = false;
      if (dialog.open) status.append(ui.node("span", localized(" An interrupted operation may have completed. Inspect state before retrying.")));
    };
    cancel.onclick = () => dialog.close();
    dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
    dialog.addEventListener("close", () => { reviewing = false; dialog.remove(); });
    dialog.append(ui.node("h2", title), form); document.body.append(dialog); dialog.showModal();
  }

  if (app.id === "security-center") {
    const intro = section(localized("Security evidence"), localized("Sensitive, read-only inspection uses sys.security:audit. These reports do not configure the firewall, authorize USB devices or establish a security certification."));
    const overview = ui.node("div", localized("Security evidence has not been checked."), { class: "stack" });
    button(intro, localized("Load security summary"), (control) => {
      if (busy) return;
      overview.textContent = localized("Security summary pending...");
      void request(control, "summary", {}, (value) => {
        ui.replace(overview, [detail(value)]); evidence(localized("Security summary"), value);
      }).then((result) => {
        if (result === undefined) overview.textContent = localized("Security summary unavailable. No safe or healthy state is inferred.");
      });
    }, "primary");
    intro.append(overview);
    const categories = ui.node("details", null, { class: "card stack" });
    categories.append(ui.node("summary", localized("Inspect individual security areas"))); root.append(categories);
    for (const [command, label, description] of [
      ["auth", localized("Authentication"), localized("Authentication configuration and evidence.")],
      ["ssh", "SSH", localized("SSH exposure and service configuration evidence.")],
      ["sudo", localized("Privilege delegation"), localized("Inspect sudo-related policy without changing it.")],
      ["mac", localized("Mandatory access control"), localized("Inspect available confinement evidence.")],
      ["ports", localized("Listening ports"), localized("Inspect listening-service exposure.")],
      ["events", localized("Security events"), localized("Read the provider's security-event report.")],
    ]) {
      const card = ui.node("section", null, { class: "card stack" });
      card.append(ui.node("h2", label), ui.node("p", description));
      button(card, localized("Inspect {label}", { label: label.toLowerCase() }), (control) => void request(control, command, {}, (value) => evidence(label, value)));
      categories.append(card);
    }
  } else if (app.id === "firewall-manager") {
    const state = section(localized("Managed firewall rules"), localized("Observation is separate from net.firewall:manage. Only the OS-managed rule set is controlled here; no rule is applied on selection."));
    const rules = ui.node("div", null, { class: "scroll" }); state.append(rules);
    ui.replace(rules, [ui.node("p", localized("Firewall state has not been loaded."), { class: "empty" })]);
    const selected = field(state, localized("Exact rule ID"), { placeholder: localized("32 hexadecimal characters"), autocomplete: "off" });
    const selection = ui.node("div", localized("No rule selected."), { class: "stack" }); state.append(selection);
    button(state, localized("Load firewall state"), (control) => void request(control, "status", {}, (value) => {
      evidence(localized("Firewall status evidence"), value);
      const items = value && Array.isArray(value.rules) ? value.rules : null;
      if (!items) { ui.replace(rules, [ui.node("p", localized("No structured rule list supplied. See the status evidence below."), { class: "muted" })]); return; }
      if (items.some((item) => !item || typeof item !== "object" || Array.isArray(item))) throw new Error(localized("The firewall service returned an unrecognized rule record. No policy change was made."));
      ui.table(rules, items, [
        { label: localized("Rule"), value: (item) => item.rule_id || item.id || localized("Not reported") },
        { label: localized("Action"), key: "action" }, { label: localized("Direction"), key: "direction" },
        { label: localized("Protocol / port"), value: (item) => `${item.protocol || ""} ${item.port ?? ""}` },
        { label: localized("Remote"), value: (item) => item.remote || localized("Not restricted by this field") },
      ], { label: localized("Select"), run: (item) => {
        selected.value = item.rule_id || item.id || "";
        ui.replace(selection, [ui.node("h3", localized("Selected rule: {value}", { value: selected.value })), detail(item)]);
        remove.disabled = !/^[0-9a-fA-F]{32}$/.test(selected.value);
        evidence(localized("Selected firewall rule (status snapshot)"), item);
      } });
    }), "primary");
    const remove = button(state, localized("Delete selected rule..."), () => review("delete", { rule_id: token(selected, localized("Rule ID")) }, localized("Delete firewall rule"), localized("Removing a rule changes traffic policy immediately and may affect connectivity.")));
    remove.disabled = true;
    invalidateSelection = () => {
      selected.value = ""; remove.disabled = true;
      selection.textContent = localized("Rule selection cleared. Reload firewall state before selecting another rule.");
      ui.replace(rules, [ui.node("p", localized("Reload firewall state after this request."), { class: "empty" })]);
    };
    selected.oninput = () => {
      selection.textContent = selected.value ? localized("{value}: rule scope not inspected.", { value: selected.value }) : localized("No rule selected.");
      remove.disabled = !/^[0-9a-fA-F]{32}$/.test(selected.value.trim());
    };
    const create = section(localized("Add a scoped rule"), localized("Choose the rule's direction, protocol and exact port. An omitted remote or interface is not a restriction."));
    const action = choose(create, localized("Decision"), [["allow", localized("Allow")], ["deny", localized("Deny")]]);
    const direction = choose(create, localized("Direction"), [["input", localized("Incoming")], ["output", localized("Outgoing")]]);
    const protocol = choose(create, localized("Protocol"), [["tcp", "TCP"], ["udp", "UDP"]]);
    const port = field(create, localized("Port"), { type: "number", min: "1", max: "65535", step: "1", placeholder: "443" });
    const remote = field(create, localized("Remote CIDR (optional)"), { placeholder: localized("192.0.2.0/24 or 2001:db8::/32"), autocomplete: "off" });
    const iface = field(create, localized("Interface (optional)"), { placeholder: "eth0", maxlength: "15", autocomplete: "off" });
    button(create, localized("Review new rule..."), () => {
      const number = Number(port.value);
      if (!Number.isInteger(number) || number < 1 || number > 65535) throw new Error(localized("Port must be an integer from 1 to 65535."));
      const args = { action: action.value, direction: direction.value, protocol: protocol.value, port: number };
      if (remote.value.trim()) args.remote = remote.value.trim();
      if (iface.value.trim()) {
        if (!/^[A-Za-z0-9_.:-]{1,15}$/.test(iface.value.trim())) throw new Error(localized("Interface name is invalid."));
        args.interface = iface.value.trim();
      }
      review("add", args, localized("Add firewall rule"), localized("The OS validates and normalizes CIDR ranges. Review the full traffic scope; changes can interrupt this session."));
    }, "primary");
    const advanced = ui.node("details", null, { class: "card stack" }); advanced.append(ui.node("summary", localized("Clear rules or restore a recorded revision")));
    button(advanced, localized("Clear managed rules..."), () => review("clear", {}, localized("Clear managed firewall rules"), localized("Clear the dedicated App-managed rule set, not just the selected rule. This can change host exposure."), true), "danger");
    const backup = field(advanced, localized("Owner-bound backup token"), { placeholder: localized("32 hexadecimal characters"), autocomplete: "off" });
    button(advanced, localized("Restore recorded rules..."), () => review("restore", { backup_token: token(backup, localized("Backup token")) }, localized("Restore firewall rules"), localized("The OS checks ownership and rejects a backup superseded by newer revisions. Recovery is not guaranteed."), true));
    root.append(advanced);
  } else if (app.id === "usb-guard") {
    const state = section(localized("USB device policy"), localized("Device observation and device.usb:control are separate. Blocking, ejecting or deauthorizing a device can disconnect storage or input hardware."));
    const devices = ui.node("div", null, { class: "scroll" }); state.append(devices);
    ui.replace(devices, [ui.node("p", localized("USB devices have not been loaded."), { class: "empty" })]);
    const selected = field(state, localized("Exact USB sysfs ID"), { placeholder: localized("1-2 or 1-2.3"), autocomplete: "off" });
    const selection = ui.node("div", localized("No USB device selected."), { class: "stack" }); state.append(selection);
    function device() {
      const value = selected.value.trim();
      if (value.length < 3 || value.length > 64 || !/^[0-9]+-[0-9]+(?:\.[0-9]+)*$/.test(value)) throw new Error(localized("Use an exact USB sysfs device ID, such as 1-2 or 1-2.3."));
      return value;
    }
    button(state, localized("Load USB state"), (control) => void request(control, "status", {}, (value) => {
      evidence(localized("USB status evidence"), value);
      const items = value && Array.isArray(value.devices) ? value.devices : null;
      if (!items) { ui.replace(devices, [ui.node("p", localized("No structured device list supplied. See status evidence below."), { class: "muted" })]); return; }
      if (items.some((item) => !item || typeof item !== "object" || Array.isArray(item))) throw new Error(localized("The USB service returned an unrecognized device record. No control request was made."));
      ui.table(devices, items, [
        { label: localized("Device"), value: (item) => item.device || item.id || localized("Not reported") },
        { label: localized("Name"), value: (item) => item.product || item.name || localized("Not reported") },
        { label: localized("Authorized"), value: (item) => item.authorized === undefined ? localized("Not reported") : String(item.authorized) },
      ], { label: localized("Select"), run: (item) => {
        selected.value = item.device || item.id || "";
        ui.replace(selection, [ui.node("h3", localized("Selected USB device: {value}", { value: selected.value })), detail(item)]);
        updateDeviceActions();
        invalidateSelection = () => {
          selected.value = "";
          selection.textContent = localized("Device selection cleared. Reload USB state before another device change.");
          ui.replace(devices, [ui.node("p", localized("Reload USB state after this request."), { class: "empty" })]);
          updateDeviceActions();
        };
        evidence(localized("Selected USB device (status snapshot)"), item);
      } });
    }), "primary");
    const controls = section(localized("Selected device actions"), localized("Selection alone is inert. Authorization on deliberately omits the deauthorization confirmation flag."));
    button(controls, localized("Authorize device..."), () => review("authorize", { device: device(), state: "on" }, localized("Authorize USB device"), localized("Allow this exact device through the OS authorization service.")));
    button(controls, localized("Deauthorize device..."), () => review("authorize", { device: device(), state: "off" }, localized("Deauthorize USB device"), localized("This can disconnect the device. Protected mounts and OS safety checks may refuse the operation."), true), "danger");
    button(controls, localized("Block device..."), () => review("block", { device: device() }, localized("Block USB device"), localized("Create a durable OS-managed block for this device. Existing device access may be interrupted."), true), "danger");
    button(controls, localized("Eject device..."), () => review("eject", { device: device() }, localized("Eject USB device"), localized("The OS revalidates the device and protected storage before power-off. Wait for confirmed evidence before removal."), true), "danger");
    function updateDeviceActions() {
      const valid = /^[0-9]+-[0-9]+(?:\.[0-9]+)*$/.test(selected.value.trim());
      controls.querySelector("h2").textContent = selected.value.trim() ? localized("Actions for USB {value}", { value: selected.value.trim() }) : localized("Selected device actions");
      for (const control of controls.querySelectorAll("button")) control.disabled = !valid;
    }
    selected.oninput = () => {
      selection.textContent = selected.value ? localized("Typed device: authorization and policy state not inspected.") : localized("No USB device selected.");
      updateDeviceActions();
    };
    updateDeviceActions();
    const recovery = ui.node("details", null, { class: "card stack" }); recovery.append(ui.node("summary", localized("Unblock or restore recorded USB policy")));
    const rule = field(recovery, localized("Exact block rule ID"), { placeholder: localized("32 hexadecimal characters"), autocomplete: "off" });
    button(recovery, localized("Unblock rule..."), () => review("unblock", { rule_id: token(rule, localized("Rule ID")) }, localized("Unblock USB rule"), localized("Remove this exact durable blocking rule, not every rule for a device."), true));
    const backup = field(recovery, localized("Owner-bound backup token"), { placeholder: localized("32 hexadecimal characters"), autocomplete: "off" });
    button(recovery, localized("Restore USB policy..."), () => review("restore", { backup_token: token(backup, localized("Backup token")) }, localized("Restore USB policy"), localized("Restore only if the OS accepts this owner/revision-bound backup token."), true));
    root.append(recovery);
  } else root.append(ui.node("p", localized("This identity has no supported security workflow."), { class: "empty" }));
}).catch((error) => {
  document.getElementById("notice").textContent = localized("Security UI unavailable: {message}", { message: error.message });
});
