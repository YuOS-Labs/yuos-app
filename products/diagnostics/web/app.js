YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const root = document.getElementById("workspace");
  const notice = document.getElementById("notice");
  let busy = false;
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
  function section(title, text) {
    const card = ui.node("section", null, { class: "card stack" });
    card.append(ui.node("h2", title), ui.node("p", text)); root.append(card); return card;
  }
  function field(parent, label, attributes) {
    const row = ui.node("label", label); const input = ui.node("input", null, attributes);
    row.append(input); parent.append(row); return input;
  }
  function button(parent, label, action, className = "") {
    const control = ui.node("button", label, { type: "button", class: className });
    control.onclick = () => { try { action(control); } catch (error) { notice.textContent = error.message; } };
    parent.append(control); return control;
  }
  function evidence(title, value, expanded = true) {
    document.getElementById("result-title").textContent = title;
    ui.replace(document.getElementById("result"), [detail(value)]);
    document.getElementById("result").parentElement.open = expanded;
  }
  async function request(control, command, args, done) {
    if (busy) return;
    busy = true;
    try {
      const result = await ui.run(control, () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
        return YuOsApp.call(tool.name, args);
      }, done, notice);
      if (result === undefined) evidence(localized("Diagnostic request unavailable"), {
        command, state: localized("Unavailable; no healthy or empty result inferred"), error: notice.textContent,
      });
      return result;
    } finally { busy = false; }
  }
  function integer(input, label, min, max) {
    const value = Number(input.value);
    if (input.value === "" || !Number.isInteger(value) || value < min || value > max) throw new Error(localized("{label} must be {min}-{max}.", { label, min, max }));
    return value;
  }

  if (app.id === "hardware-center") {
    const summary = section(localized("Hardware inventory"), localized("Read-only OS collectors provide bounded evidence. No hardware query runs on page load, and missing collectors are not reported as healthy devices."));
    const overview = ui.node("div", localized("Hardware has not been checked."), { class: "stack" });
    button(summary, localized("Load hardware summary"), (control) => {
      if (busy) return;
      overview.textContent = localized("Hardware summary pending...");
      void request(control, "summary", {}, (value) => {
        ui.replace(overview, [detail(value)]);
        evidence(localized("Hardware summary source evidence"), value, false);
      }).then((result) => {
        if (result === undefined) overview.textContent = localized("Hardware summary unavailable. No healthy state is inferred; inspect the request error.");
      });
    }, "primary");
    summary.append(overview);
    const categories = ui.node("details", null, { class: "card stack" });
    categories.append(ui.node("summary", localized("Individual hardware collectors")));
    root.append(categories);
    for (const [command, label, description] of [
      ["cpu", localized("Processor"), localized("Processor inventory and capabilities.")],
      ["gpu", localized("Graphics"), localized("Graphics adapters reported by the provider.")],
      ["memory", localized("Memory"), localized("Physical memory inventory, not a live monitoring subscription.")],
      ["storage", localized("Storage hardware"), localized("Inventory only; no mount, repair or formatting controls.")],
      ["thermal", localized("Thermal"), localized("Available sensor readings; unsupported sensors stay unavailable.")],
      ["drivers", localized("Drivers"), localized("Loaded or available driver evidence; no installation.")],
      ["pci", localized("PCI devices"), localized("Bus inventory from the OS collector.")],
      ["usb", localized("USB inventory"), localized("Read-only inventory; no USB authorization controls.")],
    ]) {
      const card = ui.node("section", null, { class: "card stack" });
      card.append(ui.node("h2", label), ui.node("p", description));
      button(card, localized("Inspect {label}", { label: label.toLowerCase() }), (control) => void request(control, command, {}, (value) => evidence(label, value)));
      categories.append(card);
    }
  } else if (app.id === "crash-doctor") {
    const query = section(localized("Find recent crashes"), localized("Crash evidence is sensitive and requires sys.crash:system, independently of hardware observation."));
    const minutes = field(query, localized("Look back in minutes (up to 7 days)"), { type: "number", min: "1", max: "10080", step: "1", value: "60" });
    const limit = field(query, localized("Maximum records"), { type: "number", min: "1", max: "100", step: "1", value: "20" });
    const records = ui.node("div", null, { class: "scroll" });
    const history = section(localized("Crash records"), localized("Select a record locally, then explicitly request its backtrace. Selection does not run a debugger."));
    history.append(records); ui.replace(records, [ui.node("p", localized("No crash query has been made."), { class: "empty" })]);
    const selected = field(history, localized("Exact coredump ID"), { placeholder: "<32-hex-boot-id>:<pid>:<timestamp-us>", autocomplete: "off" });
    function queryArgs() { return { since_minutes: integer(minutes, localized("Lookback"), 1, 10080), limit: integer(limit, localized("Record limit"), 1, 100) }; }
    function crashes(value) {
      evidence(localized("Recent crash evidence"), value, false);
      const items = value && (Array.isArray(value.crashes) ? value.crashes : Array.isArray(value.coredumps) ? value.coredumps : null);
      if (!items) { ui.replace(records, [ui.node("p", localized("No structured crash list supplied. Read the returned evidence or enter a known exact coredump ID."), { class: "muted" })]); return; }
      if (items.some((item) => !item || typeof item !== "object" || Array.isArray(item))) throw new Error(localized("The crash service returned an unrecognized coredump record. No debugger request was made."));
      ui.table(records, items, [
        { label: localized("Coredump"), value: (item) => item.id || item.coredump_id || localized("Not reported") },
        { label: localized("Program"), value: (item) => item.executable || item.comm || localized("Not reported") },
        { label: localized("Time"), value: (item) => item.timestamp || item.time || localized("Not reported") },
        { label: localized("Signal"), value: (item) => item.signal ?? localized("Not reported") },
      ], { label: localized("Select"), run: (item) => { selected.value = item.id || item.coredump_id || ""; evidence(localized("Selected crash record"), item); } });
    }
    button(query, localized("Find crashes"), (control) => void request(control, "recent", queryArgs(), crashes), "primary");
    button(query, localized("Correlate crash evidence"), (control) => void request(control, "diagnose", queryArgs(), (value) => evidence(localized("Crash correlation report"), value)));
    button(history, localized("Load backtrace"), (control) => {
      const id = selected.value.trim();
      if (!/^[0-9A-Fa-f]{32}:[1-9][0-9]{0,9}:[1-9][0-9]{0,19}$/.test(id)) throw new Error(localized("Use the full boot-id:pid:timestamp-us coredump selector returned by the OS."));
      void request(control, "backtrace", { id }, (value) => evidence(localized("Backtrace: {id}", { id }), value));
    });
  } else if (app.id === "netdiag") {
    const local = ui.node("details", null, { class: "card stack" });
    local.append(ui.node("summary", localized("Local interfaces and routes")), ui.node("p", localized("Interface and route observation is separate from DNS resolution and exact-host probing. No sockets or probes are opened on page load.")));
    button(local, localized("Load interfaces"), (control) => void request(control, "interfaces", {}, (value) => evidence(localized("Network interfaces"), value)), "primary");
    button(local, localized("Load routes"), (control) => void request(control, "routes", {}, (value) => evidence(localized("Network routes"), value)));
    const probe = section(localized("Diagnose an explicit target"), localized("DNS contacts the resolver. TCP and diagnosis contact the exact host and port through the OS's DNS-pinned probe service; no network configuration is changed."));
    const target = field(probe, localized("Host or host:port"), { placeholder: localized("example.org:443 or [2001:db8::1]:443"), autocomplete: "off" });
    const attempts = field(probe, localized("TCP attempts (1-5)"), { type: "number", min: "1", max: "5", step: "1", value: "3" });
    const timeout = field(probe, localized("Timeout per attempt in seconds"), { type: "number", min: "0.1", max: "30", step: "0.1", value: "5" });
    function targetValue(requirePort) {
      const value = target.value.trim();
      if (!value || value.startsWith("-") || /[\s/\\@#?]/.test(value) || value.includes("://")) throw new Error(localized("Enter a host or host:port, not a URL, path or credentials."));
      if (requirePort) {
        const match = value.match(/^(?:\[[^\]]+\]|[^:]+):([0-9]+)$/);
        if (!match || Number(match[1]) < 1 || Number(match[1]) > 65535) throw new Error(localized("TCP and diagnosis require an explicit port from 1 to 65535. Bracket IPv6 addresses."));
      }
      return value;
    }
    button(probe, localized("Resolve DNS"), (control) => {
      const value = targetValue(false);
      void request(control, "dns", { target: value }, (result) => evidence(localized("DNS: {value}", { value }), result));
    });
    button(probe, localized("Test TCP connection"), (control) => {
      const count = integer(attempts, localized("Attempts"), 1, 5);
      const seconds = Number(timeout.value);
      if (!Number.isFinite(seconds) || seconds < 0.1 || seconds > 30 || count * Math.round(seconds * 1000) > 20000) throw new Error(localized("Timeout must be 0.1-30 seconds, with attempts x timeout no greater than 20 seconds."));
      const value = targetValue(true);
      void request(control, "tcp", { target: value, attempts: count, timeout: seconds }, (result) => evidence(localized("TCP probe: {value}", { value }), result));
    }, "primary");
    button(probe, localized("Run combined diagnosis"), (control) => {
      const value = targetValue(true);
      void request(control, "diagnose", { target: value }, (result) => evidence(localized("Network diagnosis: {value}", { value }), result));
    });
    probe.append(ui.node("p", localized("Combined diagnosis uses the service's bounded defaults; the attempts and timeout fields apply only to Test TCP connection."), { class: "muted small" }));
    root.append(local);
  } else root.append(ui.node("p", localized("This identity has no supported diagnostic workflow."), { class: "empty" }));
}).catch((error) => {
  document.getElementById("notice").textContent = localized("Diagnostics UI unavailable: {message}", { message: error.message });
});
