YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const root = document.getElementById("workspace");
  const notice = document.getElementById("notice");
  const selectionContext = ui.node("section", null, { class: "card stack", hidden: "" });
  const names = {
    "accessibility-manager": localized("Accessibility"), "audio-manager": localized("Audio"), "bluetooth-manager": localized("Bluetooth"),
    "camera-manager": localized("Camera"), "display-manager": localized("Displays"), "desktop-manager": localized("Desktop Windows"),
    "location-manager": localized("Location"), "network-manager": localized("Network"), "power-manager": localized("Power"),
    "printer-manager": localized("Printers"), "user-manager": localized("Users and Groups"), "yuos-settings": localized("Settings and App Permissions"),
  };
  let busy = false;
  let reviewing = false;
  ui.showApp(app);
  document.getElementById("title").textContent = names[app.id] || localized("Settings");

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
  function showSelection(title, value) {
    evidence(title, value);
    selectionContext.hidden = false;
    const record = ui.node("details");
    record.append(ui.node("summary", localized("Inventory record")), detail(value));
    const summary = Object.entries(value).filter(([, item]) => item !== null && typeof item !== "object")
      .map(([key, item]) => `${key.replaceAll("_", " ")}: ${item}`).join(" | ");
    ui.replace(selectionContext, [ui.node("h2", title), ui.node("p", summary, { class: "prose" }), record]);
  }
  function section(title, text, parent = root) {
    const card = ui.node("section", null, { class: "card stack" });
    card.append(ui.node("h2", title), ui.node("p", text)); parent.append(card); return card;
  }
  function advanced(title) {
    const box = ui.node("details", null, { class: "card stack" });
    box.append(ui.node("summary", title)); root.append(box); return box;
  }
  function field(parent, label, attributes = {}, tag = "input") {
    const row = ui.node("label", label); const input = ui.node(tag, null, attributes);
    row.append(input); parent.append(row); return input;
  }
  function choose(parent, label, choices, initial = "") {
    const select = field(parent, label, {}, "select");
    for (const entry of choices) {
      const [value, text] = Array.isArray(entry) ? entry : [entry, entry];
      select.append(ui.node("option", text, { value }));
    }
    select.value = initial;
    return select;
  }
  function button(parent, label, action, className = "") {
    const control = ui.node("button", label, { type: "button", class: className });
    control.disabled = false;
    control.onclick = () => { try { action(control); } catch (error) { notice.textContent = error.message; } };
    parent.append(control); return control;
  }
  function text(input, label, maximum = 4096) {
    const value = input.value.trim();
    if (!value || value.length > maximum || /[\u0000-\u001f\u007f-\u009f]/.test(value)) throw new Error(localized("Enter a valid {label}, without control characters.", { label }));
    return value;
  }
  function integer(input, label, min, max) {
    const value = Number(input.value);
    if (input.value === "" || !Number.isSafeInteger(value) || value < min || value > max) throw new Error(localized("{label} must be an integer from {min} to {max}.", { label, min, max }));
    return value;
  }
  function number(input, label, min, max) {
    const value = Number(input.value);
    if (input.value === "" || !Number.isFinite(value) || value < min || value > max) throw new Error(localized("{label} must be {min}-{max}.", { label, min, max }));
    return value;
  }
  function path(input, label) {
    const value = text(input, label);
    if (!value.startsWith("/")) throw new Error(localized("{label} must be an absolute canonical Linux path. The OS rejects symlinks and stale resources.", { label }));
    return value;
  }
  function token(input, label = localized("Backup token")) {
    const value = text(input, label, 32);
    if (!/^[0-9a-fA-F]{32}$/.test(value)) throw new Error(localized("{label} must be exactly 32 hexadecimal characters.", { label }));
    return value;
  }
  function desired(select) {
    if (!select.value) throw new Error(localized("Choose an explicit desired state. The control is not a readout of current state."));
    return select.value;
  }
  function toggle(parent, label) {
    return choose(parent, label, [["", localized("Choose desired state")], ["on", localized("On")], ["off", localized("Off")]]);
  }
  function list(parent, value, keys, columns, select) {
    const items = keys.map((key) => value && value[key]).find(Array.isArray);
    if (!items) {
      ui.replace(parent, [ui.node("p", localized("No structured list supplied for this view. Inspect the returned evidence; enter an exact known identifier if needed."), { class: "muted" })]);
      return;
    }
    if (items.some((item) => !item || typeof item !== "object" || Array.isArray(item))) {
      ui.replace(parent, [ui.node("p", localized("The service returned unrecognized list records. No selection or action was inferred."), { class: "muted" }), detail(items)]);
      return;
    }
    const selection = ui.node("p", localized("No record selected."), { class: "notice", "aria-live": "polite" });
    ui.table(parent, items, columns, { label: localized("Select"), run: (item) => {
      selection.textContent = localized("Selected: {columns}", { columns: columns.map((column) => {
        const value = column.value ? column.value(item) : item[column.key];
        return `${column.label}: ${value ?? localized("Not reported")}`;
      }).join(" | ") });
      select(item);
    } });
    parent.append(selection);
  }
  async function request(control, command, args, done, status = notice) {
    if (busy) return;
    busy = true;
    try {
      await ui.run(control, async () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("The loaded {id} entry does not declare {command}.", { id: app.id, command }));
        const value = await YuOsApp.call(tool.name, args);
        if (value && value.ok === false) throw new Error(value.error || localized("The OS did not accept the request."));
        return value;
      }, done, status);
    } finally { busy = false; }
  }
  function review(command, args, title, explanation, confirm = false, done = null, summary = args) {
    if (busy || reviewing) return;
    if (!YuOsApp.tool(app, command)) { notice.textContent = localized("This entry does not declare {command}.", { command }); return; }
    reviewing = true;
    const dialog = ui.node("dialog"); const form = ui.node("form");
    const check = ui.node("input", null, { type: "checkbox", required: "" });
    const acknowledgment = ui.node("label", localized("I understand the effect and confirm this exact request.")); acknowledgment.append(check);
    const status = ui.node("p", "", { class: "notice", role: "status", "aria-live": "polite" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const execute = ui.node("button", title, { type: "submit", class: "primary" });
    const actions = ui.node("div", null, { class: "toolbar" }); actions.append(cancel, execute);
    form.append(ui.node("p", explanation), detail(summary), acknowledgment, status, actions);
    form.onsubmit = async (event) => {
      event.preventDefault();
      if (!check.checked || busy) return;
      cancel.disabled = true;
      await request(execute, command, confirm ? { ...args, confirm: true } : args, (value) => {
        evidence(title, value);
        notice.textContent = localized("Response received. Inspect current state before another request. No automatic retry.");
        if (done) done(value);
        dialog.close();
      }, status);
      cancel.disabled = false; check.checked = false;
      if (dialog.open) status.append(ui.node("span", localized(" The effect may be unknown. Inspect current state before retrying.")));
    };
    cancel.onclick = () => dialog.close();
    dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
    dialog.addEventListener("close", () => { reviewing = false; dialog.remove(); });
    dialog.append(ui.node("h2", title), form); document.body.append(dialog); dialog.showModal();
  }
  function statusCard(title, description, command = "status", onResult = null) {
    const card = section(title, description);
    card.dataset.observation = "true";
    const state = ui.node("div", localized("State has not been loaded."), { class: "stack muted" });
    button(card, localized("Inspect {title}", { title: title.toLowerCase() }), (control) => void request(control, command, {}, (value) => {
      const summary = Object.fromEntries(Object.entries(value).filter(([, item]) => item === null || typeof item !== "object"));
      const raw = ui.node("details");
      raw.append(ui.node("summary", localized("Full status evidence")), detail(value));
      ui.replace(state, [Object.keys(summary).length ? detail(summary) : ui.node("p", localized("Observation returned. Device records are shown in the applicable task below.")), raw]);
      if (onResult) onResult(value);
    }), "primary");
    card.append(state); return card;
  }

  function accessibility() {
    statusCard(localized("Accessibility state"), localized("Status uses sys.observe:accessibility; changes independently require ui.accessibility:control."));
    for (const [command, label, description] of [
      ["screen-reader", localized("Screen reader"), localized("Change the OS screen-reader state for the authorized desktop session.")],
      ["magnifier", localized("Magnifier"), localized("Change the OS magnifier state. Selection alone does not affect the desktop.")],
      ["invert", localized("Invert colors"), localized("Change color inversion for the desktop session.")],
    ]) {
      const card = section(label, description);
      const state = toggle(card, localized("Desired state (not current state)"));
      button(card, localized("Review {label}...", { label: label.toLowerCase() }), () => review(command, { state: desired(state) }, localized("Set {label}", { label: label.toLowerCase() }), description));
    }
    const card = section(localized("Color-vision filter"), localized("Choose a closed, supported filter. Current state comes only from inspection."));
    const filter = choose(card, localized("Desired filter"), [["", localized("Choose filter")], ["off", localized("Off")], ["greyscale", localized("Greyscale")], ["protanopia", localized("Protanopia")], ["deuteranopia", localized("Deuteranopia")], ["tritanopia", localized("Tritanopia")]]);
    button(card, localized("Review color filter..."), () => review("filter", { filter: desired(filter) }, localized("Set color filter"), localized("Apply the selected accessibility filter to the authorized desktop session.")));
  }

  function audio() {
    let updateLists = () => {};
    statusCard(localized("Audio devices and levels"), localized("Output controls use device.audio:output; microphone controls use device.microphone:input. Defaults, routes and profiles separately use device.media-route:pipewire."), "status", (value) => updateLists(value));
    const outputs = section(localized("Output"), localized("Values below are desired changes, not live levels. Output can be amplified up to 150%; high volume can be uncomfortable."));
    const outputList = ui.node("div", null, { class: "scroll" }); outputs.append(outputList);
    const outputNode = field(outputs, localized("Exact output node ID"), { type: "number", min: "1", max: "4096", step: "1" });
    const outputVolume = field(outputs, localized("Desired output volume (%)"), { type: "number", min: "0", max: "150", step: "1", placeholder: "0-150" });
    const outputMute = toggle(outputs, localized("Desired output mute state (On means muted)"));
    button(outputs, localized("Review output volume..."), () => review("output-volume", { percent: integer(outputVolume, localized("Output percent"), 0, 150) }, localized("Set output volume"), localized("Change the current default output's volume; selecting a node does not redirect this volume command.")));
    button(outputs, localized("Review output mute..."), () => review("output-mute", { state: desired(outputMute) }, localized("Set output mute"), localized("Change mute for the current default output.")));
    button(outputs, localized("Use selected output as default..."), () => review("output-default", { node_id: integer(outputNode, localized("Output node ID"), 1, 4096) }, localized("Set default output"), localized("Change the PipeWire default output. This can move subsequent audio to a different device.")));
    const inputs = section(localized("Microphone"), localized("Input gain and mute affect the current default microphone, not an arbitrary node. No recording is started here."));
    const inputList = ui.node("div", null, { class: "scroll" }); inputs.append(inputList);
    const inputNode = field(inputs, localized("Exact input node ID"), { type: "number", min: "1", max: "4096", step: "1" });
    const inputVolume = field(inputs, localized("Desired input gain (%)"), { type: "number", min: "0", max: "100", step: "1", placeholder: "0-100" });
    const inputMute = toggle(inputs, localized("Desired microphone mute state (On means muted)"));
    button(inputs, localized("Review microphone gain..."), () => review("input-volume", { percent: integer(inputVolume, localized("Input percent"), 0, 100) }, localized("Set microphone gain"), localized("Change the current default microphone's gain.")));
    button(inputs, localized("Review microphone mute..."), () => review("input-mute", { state: desired(inputMute) }, localized("Set microphone mute"), localized("Unmuting can make the microphone available to already-authorized consumers.")));
    button(inputs, localized("Use selected input as default..."), () => review("input-default", { node_id: integer(inputNode, localized("Input node ID"), 1, 4096) }, localized("Set default input"), localized("Change the PipeWire default input device.")));
    updateLists = (value) => {
      for (const [target, key, input] of [[outputList, "outputs", outputNode], [inputList, "inputs", inputNode]]) list(target, value, [key], [
        { label: localized("Node"), value: (item) => item.node_id ?? item.id ?? localized("Not reported") },
        { label: localized("Device"), value: (item) => item.description || item.name || localized("Not reported") },
        { label: localized("Volume"), value: (item) => item.volume ?? localized("Not reported") },
        { label: localized("Muted"), value: (item) => item.muted ?? localized("Not reported") },
      ], (item) => { input.value = item.node_id ?? item.id ?? ""; showSelection(localized("Selected audio inventory record"), item); });
    };
    const routes = advanced(localized("Advanced audio routes and device profiles"));
    const outputRoute = field(routes, localized("Output route index"), { type: "number", min: "0", max: "4096", step: "1" });
    button(routes, localized("Review output route..."), () => review("output-route", { node_id: integer(outputNode, localized("Output node ID"), 1, 4096), route_index: integer(outputRoute, localized("Output route index"), 0, 4096) }, localized("Set output route"), localized("Use an exact route index from the inspected device evidence.")));
    const inputRoute = field(routes, localized("Input route index"), { type: "number", min: "0", max: "4096", step: "1" });
    button(routes, localized("Review input route..."), () => review("input-route", { node_id: integer(inputNode, localized("Input node ID"), 1, 4096), route_index: integer(inputRoute, localized("Input route index"), 0, 4096) }, localized("Set input route"), localized("Use an exact route index from the inspected device evidence.")));
    const device = field(routes, localized("Device ID"), { type: "number", min: "1", max: "4096", step: "1" });
    const profile = field(routes, localized("Profile index"), { type: "number", min: "0", max: "4096", step: "1" });
    button(routes, localized("Review device profile..."), () => review("profile", { device_id: integer(device, localized("Device ID"), 1, 4096), profile_index: integer(profile, localized("Profile index"), 0, 4096) }, localized("Set audio profile"), localized("Changing a device profile may remove or reroute its audio nodes.")));
  }

  function bluetooth() {
    let update = () => {};
    statusCard(localized("Bluetooth inventory"), localized("Status requires observation; scans, pairing and device changes separately require device.bluetooth:control. Nothing starts scanning on page load."), "status", (value) => update(value));
    const adapterCard = section(localized("Adapter"), localized("Choose an exact adapter MAC address, not an hci index. Editing fields is inert."));
    const adapters = ui.node("div", null, { class: "scroll" }); adapterCard.append(adapters);
    const adapter = field(adapterCard, localized("Adapter MAC address"), { placeholder: "AA:BB:CC:DD:EE:FF", autocomplete: "off" });
    const state = toggle(adapterCard, localized("Desired adapter power"));
    const seconds = field(adapterCard, localized("Explicit scan duration (seconds)"), { type: "number", min: "1", max: "60", step: "1", value: "10" });
    function address(input, label) {
      const value = text(input, label);
      if (!/^(?:[0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}$/.test(value)) throw new Error(localized("{label} must be a Bluetooth MAC address.", { label }));
      return value;
    }
    button(adapterCard, localized("Review adapter power..."), () => review("power", { adapter: address(adapter, localized("Adapter")), state: desired(state) }, localized("Set Bluetooth power"), localized("Turning an adapter off disconnects its devices.")));
    const deviceCard = section(localized("Device"), localized("Select an observed device or enter its exact MAC address. Pairing, connecting and trusting are separate operations."));
    const devices = ui.node("div", null, { class: "scroll" }); deviceCard.append(devices);
    const device = field(deviceCard, localized("Device MAC address"), { placeholder: "11:22:33:44:55:66", autocomplete: "off" });
    const renderDevices = (value) => list(devices, value, ["devices"], [
      { label: localized("Device"), value: (item) => item.address || item.device || localized("Not reported") },
      { label: localized("Name"), value: (item) => item.name || item.alias || localized("Not reported") },
      { label: localized("Connected"), value: (item) => item.connected === undefined ? localized("Not reported") : String(item.connected) },
      { label: localized("Paired / trusted"), value: (item) => `${item.paired ?? localized("Not reported")} / ${item.trusted ?? localized("Not reported")}` },
    ], (item) => { device.value = item.address || item.device || ""; showSelection(localized("Selected Bluetooth record"), item); });
    update = (value) => {
      list(adapters, value, ["adapters"], [
        { label: localized("Address"), value: (item) => item.address || item.adapter || localized("Not reported") },
        { label: localized("Name"), value: (item) => item.name || localized("Not reported") },
        { label: localized("Powered"), value: (item) => item.powered ?? localized("Not reported") },
      ], (item) => { adapter.value = item.address || item.adapter || ""; showSelection(localized("Selected Bluetooth adapter"), item); });
      renderDevices(value);
    };
    button(adapterCard, localized("Review device scan..."), () => review("scan", { adapter: address(adapter, localized("Adapter")), seconds: integer(seconds, localized("Scan duration"), 1, 60) }, localized("Scan Bluetooth devices"), localized("This explicitly activates bounded device discovery on the selected adapter."), false, renderDevices));
    const pairing = section(localized("Pairing session"), localized("Pairing is owner-bound in the OS. Request status explicitly; no polling or automatic response is sent."));
    const pairingId = field(pairing, localized("Pairing ID"), { placeholder: localized("32 hexadecimal characters from pairing evidence"), autocomplete: "off" });
    button(deviceCard, localized("Begin pairing..."), () => review("pair", { adapter: address(adapter, localized("Adapter")), device: address(device, localized("Device")) }, localized("Begin Bluetooth pairing"), localized("Start one pairing session for these exact devices."), false, (value) => { if (value && /^[0-9a-fA-F]{32}$/.test(value.pairing_id)) pairingId.value = value.pairing_id; }));
    for (const [command, label, message] of [
      ["connect", localized("Connect device"), localized("Connect this device through the selected adapter.")],
      ["disconnect", localized("Disconnect device"), localized("Disconnect this device; input or audio may be interrupted.")],
      ["trust", localized("Trust device"), localized("Change the OS device trust state; pairing alone does not imply trust.")],
      ["untrust", localized("Remove trust"), localized("Remove this device's trusted state.")],
      ["forget", localized("Forget device"), localized("Forget the saved device pairing. Re-pairing may be needed.")],
    ]) button(deviceCard, `${label}...`, () => review(command, { adapter: address(adapter, localized("Adapter")), device: address(device, localized("Device")) }, label, message));
    button(pairing, localized("Inspect pairing status"), (control) => { const args = { pairing_id: token(pairingId, localized("Pairing ID")) }; void request(control, "pair-status", args, (value) => evidence(localized("Pairing status"), value)); });
    const response = field(pairing, localized("Pairing response (only when prompted by the OS)"), { type: "password", maxlength: "32", autocomplete: "off" });
    button(pairing, localized("Review pairing response..."), () => {
      const args = { pairing_id: token(pairingId, localized("Pairing ID")), response: text(response, localized("pairing response"), 32) };
      review("pair-respond", args, localized("Respond to pairing challenge"), localized("Supply the response for this pairing session only. The client passes it through the service's stdin-only response path, not broker argv."), false, () => { response.value = ""; }, { pairing_id: args.pairing_id, response: localized("Hidden pairing response") });
    });
    button(pairing, localized("Cancel pairing..."), () => review("pair-cancel", { pairing_id: token(pairingId, localized("Pairing ID")) }, localized("Cancel pairing session"), localized("Ask the OS to cancel this exact pairing session.")));
  }

  function camera() {
    let update = () => {};
    statusCard(localized("Camera inventory"), localized("Discovery uses sys.observe:camera. Capture separately activates a camera and writes one new image under exact destination authority."), "status", (value) => update(value));
    const capture = section(localized("Still-image capture"), localized("There is no live preview or automatic camera activation. The OS revalidates the selected node serial and never overwrites an existing destination."));
    const cameras = ui.node("div", null, { class: "scroll" }); capture.append(cameras);
    const node = field(capture, localized("Node ID"), { type: "number", min: "1", max: "4294967295", step: "1" });
    const serial = field(capture, localized("Expected node serial"), { type: "number", min: "1", step: "1", placeholder: localized("Exact serial from current inventory") });
    update = (value) => list(cameras, value, ["cameras"], [
      { label: localized("Camera"), value: (item) => item.name || item.description || localized("Not reported") },
      { label: localized("Node"), key: "node_id" }, { label: localized("Serial"), value: (item) => item.serial ?? item.expected_serial ?? localized("Not reported") },
    ], (item) => { node.value = item.node_id ?? ""; serial.value = item.serial ?? item.expected_serial ?? ""; showSelection(localized("Selected camera inventory record"), item); });
    const destination = field(capture, localized("New canonical destination path"), { placeholder: "/home/user/Pictures/capture.png", autocomplete: "off" });
    const format = choose(capture, localized("Image format"), [["png", "PNG"], ["jpeg", "JPEG"]], "png");
    const width = field(capture, localized("Width"), { type: "number", min: "16", max: "7680", step: "1", value: "1280" });
    const height = field(capture, localized("Height"), { type: "number", min: "16", max: "4320", step: "1", value: "720" });
    button(capture, localized("Review camera capture..."), () => review("capture", {
      node_id: integer(node, localized("Camera node ID"), 1, 4294967295), expected_serial: integer(serial, localized("Expected serial"), 1, Number.MAX_SAFE_INTEGER),
      destination: path(destination, localized("Destination")), format: format.value, width: integer(width, localized("Width"), 16, 7680), height: integer(height, localized("Height"), 16, 4320),
    }, localized("Capture one image"), localized("This activates the exact camera and writes an image to the destination.")), "primary");
  }

  function displays() {
    let update = () => {};
    statusCard(localized("Display inventory"), localized("Inspection uses sys.observe:display. Every change separately requires device.display:manage. No mode or brightness changes occur on selection."), "status", (value) => update(value));
    const mode = section(localized("Output and mode"), localized("Desired values are not current configuration. Screen changes can make the display unavailable; no automatic recovery timer is promised."));
    const outputs = ui.node("div", null, { class: "scroll" }); mode.append(outputs);
    const output = field(mode, localized("Exact output name"), { placeholder: "HDMI-A-1", maxlength: "64", autocomplete: "off" });
    function outputName(input = output, maximum = 64) {
      const value = text(input, localized("output name"), maximum);
      if (!/^[A-Za-z0-9][A-Za-z0-9_.:-]*$/.test(value)) throw new Error(localized("Use an exact output or backlight name from inspection."));
      return value;
    }
    update = (value) => list(outputs, value, ["outputs"], [
      { label: localized("Output"), value: (item) => item.output || item.name || localized("Not reported") },
      { label: localized("Enabled"), value: (item) => item.enabled === undefined ? localized("Not reported") : String(item.enabled) },
      { label: localized("Mode"), value: (item) => typeof item.mode === "object" ? JSON.stringify(item.mode) : item.mode || localized("Not reported") },
      { label: localized("Scale"), value: (item) => item.scale ?? localized("Not reported") },
    ], (item) => { output.value = item.output || item.name || ""; showSelection(localized("Selected output record"), item); });
    const width = field(mode, localized("Desired width"), { type: "number", min: "1", max: "16384", step: "1" });
    const height = field(mode, localized("Desired height"), { type: "number", min: "1", max: "16384", step: "1" });
    const refresh = field(mode, localized("Desired refresh rate in Hz (optional)"), { type: "number", min: "1", max: "1000", step: "any" });
    const scale = field(mode, localized("Desired scale (optional for mode)"), { type: "number", min: "0.5", max: "4", step: "any", placeholder: "0.5-4" });
    const transform = choose(mode, localized("Transform (optional)"), [["", localized("Leave unspecified")], ["normal", localized("Normal")], ["rotate90", localized("Rotated 90°")], ["rotate180", localized("Rotated 180°")], ["rotate270", localized("Rotated 270°")], ["flipped", localized("Flipped")], ["flipped90", localized("Flipped and rotated 90°")], ["flipped180", localized("Flipped and rotated 180°")], ["flipped270", localized("Flipped and rotated 270°")]]);
    const adaptive = choose(mode, localized("Adaptive sync (optional)"), [["", localized("Leave unspecified")], ["true", localized("Enabled")], ["automatic", localized("Automatic")], ["false", localized("Disabled")]]);
    button(mode, localized("Review display mode..."), () => {
      const args = { output: outputName(), width: integer(width, localized("Width"), 1, 16384), height: integer(height, localized("Height"), 1, 16384) };
      if (refresh.value !== "") args.refresh = number(refresh, localized("Refresh rate"), 1, 1000);
      if (scale.value !== "") args.scale = number(scale, localized("Scale"), 0.5, 4);
      if (transform.value) args.transform = transform.value;
      if (adaptive.value) args.adaptive_sync = adaptive.value;
      review("mode", args, localized("Set display mode"), localized("Apply only the supplied mode values. The OS validates device and mode availability; unsupported modes can be refused."));
    }, "primary");
    button(mode, localized("Review scale only..."), () => review("scale", { output: outputName(), scale: number(scale, localized("Scale"), 0.5, 4) }, localized("Set output scale"), localized("Change only this output's scale.")));
    for (const [command, label] of [["enable", localized("Enable output")], ["disable", localized("Disable output")]]) button(mode, `${label}...`, () => review(command, { output: outputName() }, label, localized("This can change which screens are usable. The OS retains its display safety checks.")));
    const layout = advanced(localized("Position, mirroring, backlight and recorded layouts"));
    const x = field(layout, localized("Desired X position"), { type: "number", min: "-32768", max: "32768", step: "1" });
    const y = field(layout, localized("Desired Y position"), { type: "number", min: "-32768", max: "32768", step: "1" });
    button(layout, localized("Review output position..."), () => review("position", { output: outputName(), x: integer(x, "X", -32768, 32768), y: integer(y, "Y", -32768, 32768) }, localized("Position output"), localized("Move the selected output in desktop coordinates.")));
    const mirror = field(layout, localized("Mirror source output"), { placeholder: localized("Exact source output"), maxlength: "64" });
    button(layout, localized("Review mirroring..."), () => review("mirror", { output: outputName(), source_output: outputName(mirror) }, localized("Mirror output"), localized("Mirror the selected source onto the target output.")));
    const backlight = field(layout, localized("Exact backlight name"), { maxlength: "128", placeholder: localized("Name from inspected evidence") });
    const brightness = field(layout, localized("Desired brightness (%)"), { type: "number", min: "1", max: "100", step: "1" });
    button(layout, localized("Review brightness..."), () => review("brightness", { backlight: outputName(backlight, 128), percent: integer(brightness, localized("Brightness"), 1, 100) }, localized("Set backlight brightness"), localized("Change the selected kernel backlight only.")));
    const source = field(layout, localized("Canonical layout source file"), { placeholder: "/home/user/layout.json", autocomplete: "off" });
    button(layout, localized("Review saved layout..."), () => review("apply-layout", { source: path(source, localized("Layout source")) }, localized("Apply saved layout"), localized("Apply the saved layout file. The whole layout may change."), true));
    const backup = field(layout, localized("Owner-bound backup token"), { placeholder: localized("32 hexadecimal characters"), autocomplete: "off" });
    button(layout, localized("Review layout restore..."), () => review("restore", { backup_token: token(backup) }, localized("Restore display layout"), localized("Restore only if the OS accepts this owner-bound backup token."), true));
  }

  function desktop() {
    let update = () => {};
    statusCard(localized("Desktop windows"), localized("Window control and restart are OS window operations, not calls to another App."), "list", (value) => update(value));
    const controls = section(localized("Selected window"), localized("Selection does not focus or close a window. Unsaved work may be lost by close or restart."));
    const windows = ui.node("div", null, { class: "scroll" }); controls.append(windows);
    const identifier = field(controls, localized("Exact window identifier returned by list"), { maxlength: "512", autocomplete: "off" });
    const appId = field(controls, localized("Exact desktop AppID (restart only)"), { placeholder: localized("AppID returned by list"), maxlength: "255", autocomplete: "off" });
    update = (value) => list(windows, value, ["windows"], [
      { label: localized("Title"), value: (item) => item.title || localized("Not reported") }, { label: localized("Window"), key: "identifier" }, { label: "AppID", key: "app_id" },
    ], (item) => { identifier.value = item.identifier || ""; appId.value = item.app_id || ""; showSelection(localized("Selected window record"), item); });
    function windowId() {
      const value = text(identifier, localized("window identifier"), 512);
      if (value.startsWith("-")) throw new Error(localized("Use an identifier returned by the window list."));
      return value;
    }
    button(controls, localized("Focus window..."), () => review("focus", { identifier: windowId() }, localized("Focus window"), localized("Request focus for this exact compositor window.")));
    button(controls, localized("Close window..."), () => review("close", { identifier: windowId() }, localized("Close window"), localized("Request closure of this exact window. Save work first; closing is not guaranteed to be reversible.")));
    button(controls, localized("Restart application..."), () => {
      const value = text(appId, localized("desktop AppID"), 255);
      if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,254}$/.test(value)) throw new Error(localized("Use the exact desktop AppID returned by list."));
      review("restart", { identifier: windowId(), app_id: value }, localized("Restart application"), localized("The OS closes the identified window and relaunches the exact matching AppID. This is not a generic launch route."));
    });
  }

  function location() {
    const card = section(localized("Explicit location request"), localized("Both operations use this identity's device.location grant. No location request runs on page load. GeoClue access and consent remain with the OS."));
    const state = ui.node("p", localized("Current fix: not requested. Returned fixes are not live tracking."), { class: "muted" });
    card.append(state);
    const accuracy = choose(card, localized("Requested accuracy (not a current fix)"), [["country", localized("Country")], ["city", localized("City")], ["neighborhood", localized("Neighborhood")], ["street", localized("Street")], ["exact", localized("Exact")]], "city");
    button(card, localized("Review location request..."), () => review("locate", { accuracy: accuracy.value }, localized("Request location"), localized("This requests a location fix at the selected accuracy and may disclose sensitive location data."), false,
      () => { state.textContent = localized("Location response received. Inspect request evidence below; this is not live tracking."); }));
    button(card, localized("Review timezone suggestion..."), () => review("timezone", { accuracy: accuracy.value }, localized("Suggest timezone"), localized("The OS may obtain location to produce an offline timezone suggestion. It does not change the system timezone."), false,
      () => { state.textContent = localized("Timezone suggestion response received. System timezone was not changed by this request."); }));
  }

  function network() {
    statusCard(localized("Network state"), localized("Observation is separate from net.manage:wifi, net.manage:vpn and net.manage:airplane. Credentials are stored references; this page never accepts a Wi-Fi password."));
    const wifi = section(localized("Wi-Fi networks"), localized("Loading networks is an explicit scan/read. Selecting a network does not connect to it."));
    const networks = ui.node("div", null, { class: "scroll" }); wifi.append(networks);
    const ssid = field(wifi, localized("Exact SSID"), { autocomplete: "off", placeholder: localized("Network name") });
    const credential = field(wifi, localized("Stored credential reference (optional for open networks)"), { autocomplete: "off", placeholder: localized("Exact OS credential name, not a password") });
    button(wifi, localized("Load nearby Wi-Fi networks"), (control) => void request(control, "wifi-list", {}, (value) => {
      evidence(localized("Nearby Wi-Fi evidence"), value);
      list(networks, value, ["networks", "wifi"], [
        { label: "SSID", key: "ssid" }, { label: localized("Signal"), value: (item) => item.signal ?? localized("Not reported") },
        { label: localized("Security"), value: (item) => item.security || localized("Not reported") },
      ], (item) => { ssid.value = item.ssid || ""; showSelection(localized("Selected Wi-Fi record"), item); });
    }), "primary");
    button(wifi, localized("Review Wi-Fi connection..."), () => {
      const args = { ssid: text(ssid, "SSID") };
      if (credential.value.trim()) args.credential = text(credential, localized("stored credential reference"));
      review("wifi-connect", args, localized("Connect to Wi-Fi"), localized("The OS loads the optional referenced secret under exact secret.read authority. This may replace the active connection; no plaintext password is sent."));
    });
    const saved = section(localized("Saved connections and disconnect"), localized("Forgetting a profile and disconnecting a device are different operations with different targets."));
    const connections = ui.node("div", null, { class: "scroll" }); saved.append(connections);
    const connection = field(saved, localized("Exact saved connection ID or name"), { autocomplete: "off" });
    const device = field(saved, localized("Exact Wi-Fi device to disconnect"), { placeholder: "wlan0", autocomplete: "off" });
    button(saved, localized("Load saved connections"), (control) => void request(control, "connection-list", {}, (value) => {
      evidence(localized("Saved network connections"), value);
      list(connections, value, ["connections"], [
        { label: localized("Name"), value: (item) => item.name || item.id || localized("Not reported") }, { label: "UUID", key: "uuid" }, { label: localized("Type"), key: "type" },
      ], (item) => { connection.value = item.uuid || item.id || item.name || ""; showSelection(localized("Selected connection record"), item); });
    }));
    button(saved, localized("Disconnect Wi-Fi device..."), () => review("wifi-disconnect", { device: text(device, localized("Wi-Fi device")) }, localized("Disconnect Wi-Fi"), localized("This can interrupt the network session. The target is a device, not an SSID.")));
    button(saved, localized("Forget saved Wi-Fi profile..."), () => review("wifi-forget", { connection: text(connection, localized("saved connection")) }, localized("Forget Wi-Fi profile"), localized("Delete this exact saved connection profile. Credentials or settings may need to be supplied again.")));
    const vpn = section(localized("VPN profiles"), localized("VPN lifecycle uses net.manage:vpn, not Wi-Fi authority. This UI cannot create or edit profiles."));
    const profiles = ui.node("div", null, { class: "scroll" }); vpn.append(profiles);
    const profile = field(vpn, localized("Exact VPN profile ID or name"), { autocomplete: "off" });
    button(vpn, localized("Load VPN profiles"), (control) => void request(control, "vpn-list", {}, (value) => {
      evidence(localized("VPN profiles"), value);
      list(profiles, value, ["profiles", "vpns", "connections"], [
        { label: localized("Profile"), value: (item) => item.name || item.id || localized("Not reported") }, { label: "UUID", key: "uuid" }, { label: localized("State"), key: "state" },
      ], (item) => { profile.value = item.uuid || item.id || item.name || ""; showSelection(localized("Selected VPN profile"), item); });
    }));
    button(vpn, localized("Activate VPN..."), () => review("vpn-up", { profile: text(profile, localized("VPN profile")) }, localized("Activate VPN"), localized("Activate only this saved VPN/WireGuard profile through the OS.")));
    button(vpn, localized("Deactivate VPN..."), () => review("vpn-down", { profile: text(profile, localized("VPN profile")) }, localized("Deactivate VPN"), localized("This can remove protected routes and interrupt active connections.")));
    const radios = advanced(localized("Global Wi-Fi and airplane radio controls"));
    const wifiState = toggle(radios, localized("Desired Wi-Fi radio state"));
    button(radios, localized("Review Wi-Fi radio..."), () => review("wifi-toggle", { state: desired(wifiState) }, localized("Set Wi-Fi radio"), localized("Change the global Wi-Fi radio state; this can disconnect networks.")));
    const airplane = toggle(radios, localized("Desired airplane mode"));
    button(radios, localized("Review airplane mode..."), () => review("airplane", { state: desired(airplane) }, localized("Set airplane mode"), localized("Change all NetworkManager radio state under separate airplane authority.")));
  }

  function power() {
    statusCard(localized("Power status"), localized("UPower/logind observation is separate from critical machine-wide sys.power authority. No sleep or power action is sent at startup."));
    const sleep = section(localized("Sleep and hibernation"), localized("Save work before requesting a system-wide transition. The OS checks support and authorization; a lost connection is not proof of completion."));
    for (const [command, label] of [["suspend", localized("Suspend")], ["hibernate", localized("Hibernate")]]) button(sleep, `${label}...`, () => review(command, {}, label, localized("This affects the whole machine and may disconnect this UI. Do not retry an uncertain request automatically."), true));
    const critical = section(localized("Restart or shut down"), localized("These actions interrupt every App and session. Explicit confirmation is required for each request."));
    for (const [command, label] of [["reboot", localized("Reboot system")], ["poweroff", localized("Power off system")]]) button(critical, `${label}...`, () => review(command, {}, label, localized("Save all work. This is a machine-wide critical action, not an App lifecycle operation."), true), "danger");
    const other = advanced(localized("Advanced sleep transitions"));
    for (const [command, label] of [["hybrid-sleep", localized("Hybrid sleep")], ["suspend-then-hibernate", localized("Suspend then hibernate")]]) button(other, `${label}...`, () => review(command, {}, label, localized("Request this logind transition only if the OS supports it. Every request needs fresh explicit confirmation."), true));
  }

  function printers() {
    let update = () => {};
    statusCard(localized("Printer discovery"), localized("Discovery uses sys.observe:printing. Queue reads, printing and job cancellation have separate device.printer scopes."), "status", (value) => update(value));
    const target = section(localized("Printer and queue"), localized("Selecting a printer does not inspect its capabilities, load its queue or submit a document."));
    const inventory = ui.node("div", null, { class: "scroll" }); target.append(inventory);
    const printer = field(target, localized("Exact printer name"), { placeholder: "office", autocomplete: "off", maxlength: "127" });
    function printerName(required = true) {
      if (!required && !printer.value.trim()) return null;
      const value = text(printer, localized("printer name"), 127);
      if (!/^[A-Za-z0-9][A-Za-z0-9_.-]{0,126}$/.test(value)) throw new Error(localized("Use an exact printer name returned by discovery."));
      return value;
    }
    update = (value) => list(inventory, value, ["printers"], [
      { label: localized("Printer"), value: (item) => item.name || item.printer || localized("Not reported") }, { label: localized("State"), key: "state" },
    ], (item) => { printer.value = item.name || item.printer || ""; showSelection(localized("Selected printer record"), item); });
    button(target, localized("Inspect printer capabilities"), (control) => { const args = { printer: printerName() }; void request(control, "capabilities", args, (value) => evidence(localized("Printer capabilities: {printer}", { printer: args.printer }), value)); });
    const jobs = ui.node("div", null, { class: "scroll" }); target.append(jobs);
    const job = field(target, localized("Exact job ID to cancel"), { placeholder: "office-123", autocomplete: "off" });
    button(target, localized("Load queue (blank printer means all)"), (control) => {
      const name = printerName(false); const args = name ? { printer: name } : {};
      void request(control, "jobs", args, (value) => {
        evidence(localized("Print queue evidence"), value);
        list(jobs, value, ["jobs"], [
          { label: localized("Job"), value: (item) => item.job_id || item.id || localized("Not reported") }, { label: localized("Title"), key: "title" }, { label: localized("State"), key: "state" },
        ], (item) => { job.value = item.job_id || item.id || ""; showSelection(localized("Selected print job"), item); });
      });
    });
    button(target, localized("Cancel exact job..."), () => {
      const id = text(job, localized("print job ID"));
      if (!/^[A-Za-z0-9][A-Za-z0-9_.-]{0,126}-[0-9]+$/.test(id)) throw new Error(localized("Use the complete printer-number job ID."));
      review("cancel", { job_id: id }, localized("Cancel print job"), localized("The OS validates job ownership. Cancellation does not undo pages already printed."), true);
    });
    const print = section(localized("Print a document"), localized("Source bytes remain in the exact OS file. Printing requires device.printer:print and fs.read for that source, not a browser upload."));
    const source = field(print, localized("Canonical source file"), { placeholder: "/home/user/Documents/report.pdf", autocomplete: "off" });
    const copies = field(print, localized("Copies"), { type: "number", min: "1", max: "100", step: "1", value: "1" });
    const sides = choose(print, localized("Sides"), [["", localized("Printer default")], ["one-sided", localized("One-sided")], ["two-sided-long-edge", localized("Two-sided, long edge")], ["two-sided-short-edge", localized("Two-sided, short edge")]]);
    const title = field(print, localized("Job title (optional)"), { maxlength: "128" });
    const media = field(print, localized("Media option (optional)"), { placeholder: localized("Exact supported media name"), maxlength: "128" });
    button(print, localized("Review print submission..."), () => {
      const args = { printer: printerName(), source: path(source, localized("Print source")), copies: integer(copies, localized("Copies"), 1, 100) };
      if (sides.value) args.sides = sides.value;
      if (title.value.trim()) args.title = text(title, localized("print title"), 128);
      if (media.value.trim()) {
        args.media = text(media, localized("media option"), 128);
        if (!/^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/.test(args.media)) throw new Error(localized("Media must be an exact supported option name."));
      }
      review("print", args, localized("Submit print job"), localized("This sends a real document to the selected printer. A returned job ID is queue evidence, not proof that every page printed."));
    }, "primary");
  }

  function users() {
    let update = () => {};
    statusCard(localized("Local identities"), localized("Inspection uses sys.observe:identities. Changes use critical sys.identity:manage. Password changes load an exact credential reference only; no plaintext password is accepted."), "status", (value) => update(value));
    const selected = section(localized("Selected account"), localized("Account and group selections are inert. Deleting a user retains its home directory under the existing service contract."));
    const accounts = ui.node("div", null, { class: "scroll" }); selected.append(accounts);
    const user = field(selected, localized("Exact user name"), { maxlength: "32", autocomplete: "off" });
    function name(input, label) {
      const value = text(input, label, 32);
      if (!/^[a-z_][a-z0-9_-]{0,31}$/.test(value)) throw new Error(localized("{label} must be a valid lowercase local identity name.", { label }));
      return value;
    }
    update = (value) => list(accounts, value, ["users"], [
      { label: localized("User"), value: (item) => item.user || item.name || localized("Not reported") },
      { label: localized("Full name"), value: (item) => item.full_name || localized("Not reported") }, { label: "Shell", key: "shell" },
      { label: localized("Locked"), value: (item) => item.locked ?? localized("Not reported") },
    ], (item) => { user.value = item.user || item.name || ""; showSelection(localized("Selected local account record"), item); });
    for (const [command, label, message, confirm] of [
      ["lock-user", localized("Lock account"), localized("Lock this local account. This may prevent future authentication; it is not a promise to end existing sessions."), false],
      ["unlock-user", localized("Unlock account"), localized("Unlock this exact local account through the OS."), false],
      ["delete-user", localized("Delete account"), localized("Delete this exact account but retain its home directory. No data migration or rollback is promised."), true],
    ]) button(selected, `${label}...`, () => review(command, { user: name(user, localized("User name")) }, label, message, confirm));
    const password = field(selected, localized("Password credential reference (namespace/name)"), { placeholder: "users/alex-password", autocomplete: "off" });
    button(selected, localized("Review password reference..."), () => {
      const credential = text(password, localized("password credential reference"), 511);
      if (!/^(?!-)[A-Za-z0-9_.:-]{1,255}\/(?!-)[A-Za-z0-9_.:-]{1,255}$/.test(credential)) throw new Error(localized("Use a stored namespace/name credential reference, never a plaintext password."));
      review("set-password", { user: name(user, localized("User name")), credential }, localized("Change account password"), localized("The OS loads this referenced credential under exact secret.read authority. The App never receives or displays its plaintext."));
    });
    const shell = field(selected, localized("Desired canonical shell path"), { placeholder: "/bin/bash", autocomplete: "off", maxlength: "255" });
    button(selected, localized("Review account shell..."), () => review("set-shell", { user: name(user, localized("User name")), shell: path(shell, localized("Shell path")) }, localized("Set account shell"), localized("The OS validates the canonical shell against its allowlist.")));
    const create = section(localized("Create a local account"), localized("New-account values are explicit and are not copied from the selected account. Defaults and admission remain with the OS."));
    const newUser = field(create, localized("New user name"), { maxlength: "32", autocomplete: "off" });
    const fullName = field(create, localized("Full name (optional)"), { maxlength: "128" });
    const groups = field(create, localized("Initial groups (optional, comma-separated)"), { placeholder: localized("Exact existing group names") });
    const newShell = field(create, localized("Canonical shell path (optional)"), { maxlength: "255", placeholder: "/bin/bash" });
    button(create, localized("Review account creation..."), () => {
      const args = { user: name(newUser, localized("New user name")) };
      if (fullName.value.trim()) {
        args.full_name = text(fullName, localized("full name"), 128);
        if (args.full_name.includes(":")) throw new Error(localized("Full name cannot contain a colon."));
      }
      if (groups.value.trim()) {
        const values = groups.value.split(",").map((value) => value.trim());
        if (values.length > 64 || new Set(values).size !== values.length || values.some((value) => !/^[a-z_][a-z0-9_-]{0,31}$/.test(value))) throw new Error(localized("Use 1-64 distinct, non-empty local group names."));
        args.groups = values.join(",");
      }
      if (newShell.value.trim()) args.shell = path(newShell, localized("Shell path"));
      review("create-user", args, localized("Create local account"), localized("Create this exact account. This does not set a password or grant App permissions."));
    }, "primary");
    const groupCard = advanced(localized("Group membership, group creation and recorded identity restore"));
    const group = field(groupCard, localized("Exact group name"), { maxlength: "32", autocomplete: "off" });
    for (const [command, label, includeUser, confirm] of [
      ["create-group", localized("Create group"), false, false], ["delete-group", localized("Delete group"), false, true],
      ["add-to-group", localized("Add selected account to group"), true, false], ["remove-from-group", localized("Remove selected account from group"), true, false],
    ]) button(groupCard, `${label}...`, () => {
      const args = { group: name(group, localized("Group name")) }; if (includeUser) args.user = name(user, localized("User name"));
      review(command, args, label, localized("This changes local identity/group state and can change future access. The OS retains identity safety checks."), confirm);
    });
    const backup = field(groupCard, localized("Owner-bound identity backup token"), { placeholder: localized("32 hexadecimal characters"), autocomplete: "off" });
    button(groupCard, localized("Review identity restore..."), () => review("restore", { backup_token: token(backup) }, localized("Restore identity change"), localized("Restore only the recorded owner-bound mutation accepted by the OS. No general account-state rollback is implied."), true));
  }

  function nativeSettings() {
    const pagesTask = ui.node("div", null, { class: "stack", "data-task": localized("Settings directory") });
    const permissionsTask = ui.node("div", null, { class: "stack", "data-task": localized("App permissions") });
    root.append(pagesTask, permissionsTask);
    const pages = section(localized("Native settings pages"), localized("This identity discovers and opens the fixed native Settings target. It does not inherit the eleven management Apps' device or account grants."), pagesTask);
    const pageList = ui.node("div", null, { class: "scroll" }); pages.append(pageList);
    ui.replace(pageList, [ui.node("p", localized("Page catalog has not been loaded."), { class: "empty" })]);
    let selectedPage = null;
    const pageSelection = ui.node("p", localized("No page selected."), { class: "muted" }); pages.append(pageSelection);
    function renderPages(value, key) {
      selectedPage = null; pageSelection.textContent = localized("No page selected.");
      if (!value || !Array.isArray(value[key])) throw new Error(localized("The native service did not return the expected page catalog."));
      ui.table(pageList, value[key], [
        { label: localized("Page"), key: "label" }, { label: localized("Description"), key: "hint" },
      ], { label: localized("Select"), run: (item) => { selectedPage = item.id; pageSelection.textContent = `${item.label} (${item.id}): ${item.hint}`; } });
    }
    button(pages, localized("Load native page catalog"), (control) => void request(control, "list_pages", {}, (value) => renderPages(value, "pages")), "primary");
    const query = field(pages, localized("Search page names and descriptions"), { placeholder: localized("network, appearance, applications...") });
    const limit = field(pages, localized("Maximum search matches"), { type: "number", min: "1", max: "20", step: "1", value: "5" });
    button(pages, localized("Search pages"), (control) => void request(control, "search", { query: text(query, localized("page query")), limit: integer(limit, localized("Search limit"), 1, 20) }, (value) => renderPages(value, "hits")));
    button(pages, localized("Open selected native page..."), () => {
      if (typeof selectedPage !== "string" || !selectedPage) throw new Error(localized("Select a page returned by the native catalog first."));
      review("open", { page: selectedPage }, localized("Open native Settings page"), localized("Activate only the fixed OS Settings target. Native page and launch admission can still fail; no device operation is performed by selection."));
    });
    button(pages, localized("Open native Settings..."), () => review("open", {}, localized("Open native Settings"), localized("Explicitly launch the fixed native Settings target under proc.spawn:yuos-settings.")));

    const catalog = section(localized("Verified installed Apps"), localized("Permission management uses sys.permissions:manage only. Inspecting another App's declarations never invokes that App or borrows its grants."), permissionsTask);
    const catalogEvidence = ui.node("div", null, { class: "stack" }); catalog.append(catalogEvidence);
    const selected = choose(catalog, localized("Verified App to inspect"), [["", localized("Load and select a verified App")]]);
    let verified = new Set();
    let detailsEpoch = 0;
    let currentDetails = null;
    const permissions = section(localized("Declared and effective permission state"), localized("Only a fresh OS query can establish enablement or live daemon grants. Restoration requests remain pending for human OS review; an acknowledgement never means enabled."), permissionsTask);
    const permissionList = ui.node("div", localized("No App permission state loaded."), { class: "stack" }); permissions.append(permissionList);
    const reason = field(permissions, localized("Reason for a restoration request (not an approval)"), { rows: "3", placeholder: localized("Why this declared permission is needed") }, "textarea");
    function invalidate() {
      detailsEpoch++; currentDetails = null;
      ui.replace(permissionList, [ui.node("p", localized("Inspect the selected App again before making permission changes."), { class: "muted" })]);
    }
    selected.onchange = invalidate;
    button(catalog, localized("Load verified App catalog"), (control) => void request(control, "permissions_list", {}, (value) => {
      if (!value || !Array.isArray(value.apps) || !Array.isArray(value.quarantined)) throw new Error(localized("Invalid verified App catalog. Update the OS permission service and refresh."));
      verified = new Set(value.apps.map((item) => item.app_id).filter((id) => typeof id === "string"));
      ui.replace(selected, [ui.node("option", localized("Select a verified App"), { value: "" }), ...Array.from(verified).map((id) => ui.node("option", id, { value: id }))]);
      invalidate();
      ui.replace(catalogEvidence, [ui.node("p", localized("{size} verified Apps returned.{value}", { size: verified.size, value: value.truncated ? localized(" The catalog is truncated.") : "" })),
        ui.node("h3", localized("Quarantine and verification errors")), detail(value.quarantined)]);
    }), "primary");
    button(catalog, localized("Inspect selected App permissions"), (control) => {
      const id = selected.value;
      if (!verified.has(id)) throw new Error(localized("Select an App from the verified catalog."));
      const epoch = detailsEpoch;
      void request(control, "permissions_show", { app_id: id }, (value) => {
        if (epoch !== detailsEpoch || selected.value !== id) return;
        if (!value || value.app_id !== id || !Array.isArray(value.permissions)) throw new Error(localized("Permission response does not match the selected App. Refresh; no policy state is assumed."));
        currentDetails = value;
        renderPermissions(value);
      });
    });
    function renderPermissions(value) {
      const cards = [ui.node("h3", `${value.app_id} (${value.trust || localized("trust not reported")})`, { class: "prose" }), ui.node("p", value.semantics || localized("State is supplied by the OS permission service."))];
      for (const permission of value.permissions) {
        const card = ui.node("section", null, { class: "card stack" });
        card.append(ui.node("h3", permission.permission_id || localized("Unidentified declaration"), { class: "prose" }), detail(permission.capability || permission.declared));
        const enabled = typeof permission.enabled === "boolean" ? permission.enabled ? localized("Yes") : localized("No") : localized("Unknown");
        const granted = typeof permission.live_granted === "boolean" ? permission.live_granted ? localized("Yes") : localized("No") : localized("Unknown");
        card.append(ui.node("p", localized("Owner/App policy enabled: {enabled}. Current daemon grant: {granted}.", { enabled, granted }), { class: "prose" }));
        const declaration = ui.node("details"); declaration.append(ui.node("summary", localized("Verified declaration")), detail(permission.declared)); card.append(declaration);
        if (permission.manageable === true && typeof permission.enabled === "boolean" && typeof permission.permission_id === "string") {
          button(card, permission.enabled ? localized("Revoke permission...") : localized("Request restoration..."), () => {
            if (currentDetails !== value || selected.value !== value.app_id) throw new Error(localized("Permission state is stale. Inspect this App again."));
            const args = { app_id: value.app_id, permission_id: permission.permission_id };
            const command = permission.enabled ? "permissions_revoke" : "permissions_request";
            if (!permission.enabled) args.reason = text(reason, localized("restoration reason"));
            review(command, args, permission.enabled ? localized("Revoke declared permission") : localized("Request permission restoration"),
              permission.enabled ? localized("Disable this one brokered permission and invalidate this owner's target App grants. Restart/retry the affected App afterward. Already-authorized effects are not rolled back.") :
                localized("This creates a pending request, not approval or a live grant. A human must review it in the OS approval gate or yu review. This UI cannot approve, choose a grant duration or expand manifest ceilings."),
              false, () => {
                invalidate();
                notice.textContent = permission.enabled ? localized("Revocation request returned. Inspect this App again to see actual policy state; restart/retry the affected App.") : localized("Restoration request returned pending. Complete human OS review, then inspect this App again. No enabled state has been assumed.");
              });
          });
        } else card.append(ui.node("p", permission.limitation || localized("This declaration is not changeable here. Direct resources, argument-bound scopes and unknown state remain read-only."), { class: "muted" }));
        cards.push(card);
      }
      if (!value.permissions.length) cards.push(ui.node("p", localized("This verified App returned no permission declarations."), { class: "empty" }));
      cards.push(ui.node("h3", localized("Pending OS reviews")), detail(value.pending), ui.node("h3", localized("Recent decisions (read-only; not enablement proof)")), detail(value.recent));
      ui.replace(permissionList, cards);
    }
  }

  switch (app.id) {
    case "accessibility-manager": accessibility(); break;
    case "audio-manager": audio(); break;
    case "bluetooth-manager": bluetooth(); break;
    case "camera-manager": camera(); break;
    case "display-manager": displays(); break;
    case "desktop-manager": desktop(); break;
    case "location-manager": location(); break;
    case "network-manager": network(); break;
    case "power-manager": power(); break;
    case "printer-manager": printers(); break;
    case "user-manager": users(); break;
    case "yuos-settings": nativeSettings(); break;
    default: root.append(ui.node("p", localized("This identity has no supported Settings interface. No other entry's tools are exposed."), { class: "empty" }));
  }
  const tasks = Array.from(root.children).filter((item) => !item.dataset.observation);
  if (tasks.length) root.insertBefore(selectionContext, tasks[0]);
  if (tasks.length > 1) {
    const navigation = ui.node("section", null, { class: "card" });
    const task = choose(navigation, localized("Current task"), tasks.map((item, index) => [
      String(index), item.dataset.task || item.querySelector("h2, summary")?.textContent || localized("Settings"),
    ]), "0");
    const show = () => tasks.forEach((item, index) => { item.hidden = index !== Number(task.value); });
    task.onchange = show;
    root.insertBefore(navigation, tasks[0]);
    show();
  }
}).catch((error) => {
  document.getElementById("notice").textContent = localized("Settings UI unavailable: {message}", { message: error.message });
});
