YuOsApp.ready.then((app) => {
  "use strict";
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  const has = (command) => Boolean(YuOsApp.tool(app, command));
  const native = app.id === "yuos-launcher";
  const { localized, language: locale } = YuOsApp;
  const CATEGORY_LABELS = {
    AudioVideo: localized("Audio & Video"), Audio: localized("Audio"), Video: localized("Video"),
    Development: localized("Development"), Education: localized("Education"), Game: localized("Games"),
    Graphics: localized("Graphics"), Network: localized("Network"), Office: localized("Office"),
    Science: localized("Science"), Settings: localized("Settings"), System: localized("System"),
    Utility: localized("Utilities"),
  };
  const MAIN_CATEGORIES = Object.keys(CATEGORY_LABELS);
  const state = {
    mode: "list", explicit: false, entries: [], total: null, recentRow: [], filter: "", focus: 0, pinned: null,
    info: false, launching: null, raw: false, menu: false, hidden: false, noDisplay: false, loading: false,
    error: false, notice: null, outcome: null, running: null, checking: false, submitting: false,
  };
  let generation = 0;
  let selection = 0;
  let searchTimer = 0;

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
  function errorText(error) {
    return error && error.message ? error.message : String(error);
  }
  function lines(value) {
    return value.split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
  }
  function when(value) {
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? String(value) :
      date.toLocaleString(locale, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
  }
  function svg(name) {
    const ns = "http://www.w3.org/2000/svg";
    const element = document.createElementNS(ns, "svg");
    element.setAttribute("class", "i");
    const use = document.createElementNS(ns, "use");
    use.setAttribute("href", `#i-${name}`);
    element.append(use);
    return element;
  }
  function glyph(entry, size) {
    const label = String(entry.name || entry.app_id || "?").trim();
    let hue = 0;
    for (const character of String(entry.app_id || label)) hue = (hue * 31 + character.codePointAt(0)) % 360;
    const element = ui.node("span", (Array.from(label)[0] || "?").toUpperCase(), { class: `glyph s${size}`, "aria-hidden": "true" });
    element.style.setProperty("--h", String(hue));
    return element;
  }
  function kb(key, label) {
    const element = ui.node("span");
    element.append(ui.node("kbd", key), document.createTextNode(label));
    return element;
  }
  function note(target, message, kind) {
    target.replaceChildren();
    target.classList.toggle("error", kind === "error");
    if (!message) return;
    if (kind === "ok") target.append(ui.node("span", null, { class: "dot" }));
    target.append(document.createTextNode(message));
  }
  function setChecked(element, on) {
    element.setAttribute("aria-checked", String(on));
    element.querySelector(".ck").textContent = on ? "✓" : "";
  }
  function empty(iconName, message) {
    const element = ui.node("div", null, { class: "empty" });
    element.append(svg(iconName), ui.node("p", message));
    return element;
  }
  function limit() {
    const value = Number($("#limit").value);
    return Number.isInteger(value) && value >= 1 && value <= 50 ? value : 10;
  }
  function categoryOf(entry) {
    const tokens = String(entry.categories || "").split(";");
    return MAIN_CATEGORIES.find((name) => tokens.includes(name)) || "";
  }
  function categoryLabel(key) {
    return CATEGORY_LABELS[key] || localized("Other");
  }
  function isSplit() {
    return state.mode !== "list" || state.info;
  }
  function groups() {
    const entries = state.filter ? state.entries.filter((entry) => categoryOf(entry) === state.filter) : state.entries;
    if (state.mode === "recent") return [{ title: localized("Recent Launches"), entries }];
    if (!isSplit()) return [{ title: localized("All Applications"), entries }];
    const grouped = new Map();
    for (const entry of entries) {
      const key = categoryOf(entry);
      if (!grouped.has(key)) grouped.set(key, []);
      grouped.get(key).push(entry);
    }
    return Array.from(grouped, ([key, list]) => ({ title: categoryLabel(key), entries: list }));
  }
  function visible() {
    return groups().flatMap((group) => group.entries);
  }
  function selected() {
    return state.pinned || visible()[state.focus] || null;
  }

  function row(entry, position) {
    const button = ui.node("button", null, { type: "button", class: "row", role: "option", "data-index": position });
    const text = ui.node("div", null, { class: "t" });
    const sub = ui.node("div", null, { class: "sub" });
    sub.append(ui.node("span", entry.app_id, { class: "mono" }));
    const category = categoryOf(entry);
    for (const part of [category ? categoryLabel(category) : "", entry.terminal ? localized("Terminal entry") : ""]) {
      if (part) sub.append(document.createTextNode(` · ${part}`));
    }
    text.append(ui.node("div", entry.name || entry.app_id, { class: "nm" }), sub);
    button.append(glyph(entry, 30), text);
    if (state.mode === "recent") {
      const right = ui.node("div", null, { class: "rt" });
      right.append(ui.node("div", entry.last_launched_at ? when(entry.last_launched_at) : ""),
        ui.node("div", entry.count === undefined ? "" : localized("{n}×", { n: entry.count })));
      button.append(right);
    }
    button.onclick = () => focusAt(position);
    button.ondblclick = () => openLaunch(entry);
    return button;
  }
  function tile(entry, attributes, onSelect) {
    const button = ui.node("button", null, { type: "button", class: "tile", role: "option", title: entry.name || entry.app_id, ...attributes });
    button.append(glyph(entry, 64), ui.node("span", entry.name || entry.app_id, { class: "label" }));
    button.onclick = onSelect;
    button.ondblclick = () => openLaunch(entry);
    return button;
  }
  function renderResults() {
    const target = $("#results");
    const split = isSplit();
    if (state.loading && !state.entries.length) return ui.replace(target, [empty("search", localized("Loading applications…"))]);
    if (state.error) return ui.replace(target, [empty("warn", localized("Could not load applications. See the service error below; no empty catalog is inferred."))]);
    const nodes = [];
    if (!split && state.recentRow.length && !state.filter) {
      nodes.push(ui.node("div", localized("Recently used"), { class: "sec" }));
      const recentGrid = ui.node("div", null, { class: "grid" });
      for (const record of state.recentRow) recentGrid.append(tile(record, { "data-pin": record.app_id }, () => pin(record)));
      nodes.push(recentGrid);
    }
    let position = 0;
    for (const group of groups()) {
      if (!group.entries.length) continue;
      nodes.push(ui.node("div", `${group.title} · ${localized("{n}", { n: group.entries.length })}`, { class: "sec" }));
      const container = ui.node("div", null, split ? {} : { class: "grid", id: "main-grid" });
      for (const entry of group.entries) {
        const index = position++;
        container.append(split ? row(entry, index) : tile(entry, { "data-index": index }, () => focusAt(index)));
      }
      nodes.push(container);
    }
    if (!position) nodes.push(empty("search", state.mode === "recent" ? localized("No recent launches in this entry's own journal.") : localized("No applications match this request.")));
    ui.replace(target, nodes);
    markSelection();
  }
  function markSelection() {
    for (const element of $("#results").querySelectorAll("[data-index], [data-pin]")) {
      const on = element.dataset.pin !== undefined ? Boolean(state.pinned) && state.pinned.app_id === element.dataset.pin :
        !state.pinned && Number(element.dataset.index) === state.focus;
      element.classList.toggle("sel", on);
      element.setAttribute("aria-selected", String(on));
    }
    const current = $("#results .sel");
    if (current) current.scrollIntoView({ block: "nearest" });
  }
  function renderPreview() {
    const split = isSplit();
    $("#preview").hidden = !split;
    if (!split) return;
    const entry = selected();
    const recent = Boolean(entry) && !("categories" in entry);
    $("#preview-icon").replaceChildren(...(entry ? [glyph(entry, 56)] : []));
    $("#selected-name").textContent = entry ? entry.name || entry.app_id : localized("Select an application");
    $("#selected-id").textContent = entry ? entry.app_id : "";
    $("#description").textContent = entry ? entry.comment || (recent ? localized("Recent launch record. The backend verifies that the AppID is still installed when launching.") : localized("No description provided.")) : "";
    const metadata = [];
    if (entry) {
      for (const [label, value] of [
        [localized("Generic name"), entry.generic_name], [localized("Categories"), entry.categories], [localized("Keywords"), entry.keywords],
        [localized("Visibility"), entry.hidden ? localized("Hidden") : entry.no_display ? "NoDisplay" : recent ? localized("Not reported by recent history") : localized("Visible")],
        [localized("Terminal entry"), entry.terminal === undefined ? "" : entry.terminal ? localized("Yes") : localized("No")],
        [localized("Last launch"), entry.last_launched_at ? when(entry.last_launched_at) : ""], [localized("Recent count"), entry.count],
      ]) {
        if (value === undefined || value === null || value === "") continue;
        metadata.push(ui.node("dt", label), ui.node("dd", value));
      }
    }
    ui.replace($("#metadata"), metadata);
    $("#launch").hidden = !entry;
    $("#launch").disabled = !has("open");
    $("#running").hidden = !entry || !has("is-running");
    $("#running").disabled = state.checking;
    note($("#running-state"), state.running && state.running.text, state.running && state.running.ok ? "ok" : "");
    if (state.running && !state.running.ok) $("#running-state").prepend(ui.node("span", null, { class: "dot idle" }));
  }
  function renderFooter() {
    const launch = state.launching;
    $("#status").textContent = launch ? "" : localized("{chosen} of {count} selected", { count: visible().length, chosen: selected() ? 1 : 0 });
    note($("#notice"), state.notice && state.notice.text, state.notice && state.notice.error ? "error" : "");
    note($("#outcome"), state.outcome && state.outcome.text, state.outcome ? state.outcome.ok ? "ok" : "error" : "");
    const keys = launch ? [] : [kb("↑↓", localized("Select")), kb("↩", localized("Launch…")), kb("esc", localized("Clear"))];
    if (!launch && state.mode === "list") keys.push(kb("Ctrl I", localized("Info")));
    ui.replace($("#keys"), keys);
    $("#raw-panel").hidden = !state.raw;
    $("#raw-toggle").setAttribute("aria-pressed", String(state.raw));
  }
  function renderHead() {
    const launch = state.launching;
    const query = $("#query").value;
    const token = !launch && !query && state.explicit ? state.mode === "recent" ? localized("Recent Launches") : localized("All Applications") : "";
    $("#qwrap").dataset.value = query;
    $("#query-field").classList.toggle("blank", !query);
    $("#query-field").hidden = Boolean(launch);
    $("#query").placeholder = token ? "" : localized("Search apps: name, category or keyword");
    $("#mode-token").hidden = !token;
    $("#mode-token").textContent = token;
    $("#search-mode").replaceChildren(launch ? glyph(launch, 26) :
      svg(token ? state.mode === "recent" ? "clock" : "grid" : "search"));
    const top = state.mode === "find" && query.trim() ? visible()[0] : null;
    $("#completion").textContent = top ? `— ${top.name || top.app_id}` : "";
    $("#clear").hidden = !query || Boolean(launch);
    $("#more").hidden = Boolean(launch);
    $("#more").setAttribute("aria-expanded", String(state.menu && !launch));
    const head = $("#launch-head");
    head.hidden = !launch;
    head.replaceChildren(...(launch ? [
      ui.node("span", localized("Launch")), ui.node("span", launch.name || launch.app_id, { class: "token blue" }),
      ui.node("span", localized("with")), ui.node("span", localized("optional targets"), { class: "token ghost" }),
      ui.node("span", `— ${localized("Run")}`, { class: "run-lbl" }),
    ] : []));
  }
  function renderChips() {
    $("#chips").hidden = Boolean(state.launching);
    $("#all").classList.toggle("on", state.mode === "list");
    $("#recent").classList.toggle("on", state.mode === "recent");
    $("#all").disabled = !has("list");
    $("#recent").disabled = !has("recent");
    $("#all-count").textContent = state.total === null ? "" : String(state.total);
    $("#limit-hint").textContent = state.mode === "find" ? localized(limit() === 1 ? "Up to {n} result" : "Up to {n} results", { n: limit() }) : "";
    const counts = new Map();
    for (const entry of state.entries) {
      const key = categoryOf(entry);
      if (key) counts.set(key, (counts.get(key) || 0) + 1);
    }
    const keys = Array.from(counts.keys()).sort((a, b) => counts.get(b) - counts.get(a)).slice(0, 5);
    const nodes = [];
    if (keys.length > 1) {
      nodes.push(ui.node("span", null, { class: "chip-sep" }));
      for (const key of keys) {
        const chip = ui.node("button", null, { type: "button", class: `chip${state.filter === key ? " on" : ""}`, "aria-pressed": String(state.filter === key) });
        chip.append(ui.node("span", categoryLabel(key)), ui.node("span", String(counts.get(key)), { class: "n" }));
        chip.onclick = () => {
          state.filter = state.filter === key ? "" : key;
          state.focus = 0;
          state.pinned = null;
          changedSelection();
          render();
        };
        nodes.push(chip);
      }
    }
    ui.replace($("#categories"), nodes);
  }
  function render() {
    const launch = state.launching;
    renderHead();
    renderChips();
    $("#body").hidden = Boolean(launch);
    $("#body").classList.toggle("split", isSplit());
    $("#launch-form").hidden = !launch;
    $("#launch-submit").disabled = state.submitting;
    $("#menu").hidden = !state.menu || Boolean(launch);
    setChecked($("#hidden"), state.hidden);
    setChecked($("#no-display"), state.noDisplay);
    setChecked($("#raw-option"), state.raw);
    $("#no-display").hidden = native;
    renderResults();
    renderPreview();
    renderFooter();
  }

  function changedSelection() {
    selection++;
    state.running = null;
  }
  function focusAt(index) {
    state.pinned = null;
    state.focus = index;
    changedSelection();
    markSelection();
    renderPreview();
    renderFooter();
  }
  function pin(record) {
    const match = state.entries.find((entry) => entry.app_id === record.app_id);
    const index = match ? visible().indexOf(match) : -1;
    if (index >= 0) return focusAt(index);
    state.pinned = record;
    changedSelection();
    markSelection();
    renderPreview();
    renderFooter();
  }
  function move(delta) {
    const count = visible().length;
    if (!count) return;
    focusAt(Math.max(0, Math.min(count - 1, (state.pinned ? 0 : state.focus) + delta)));
  }
  function columns() {
    const grid = $("#main-grid");
    return grid ? getComputedStyle(grid).gridTemplateColumns.split(" ").filter(Boolean).length || 1 : 1;
  }

  async function load(mode, explicit) {
    const version = ++generation;
    if (mode !== "find" || state.mode !== "find") state.entries = [];
    Object.assign(state, { mode, explicit: Boolean(explicit), filter: "", focus: 0, pinned: null, loading: true, error: false,
      notice: { text: localized("Loading applications…") } });
    changedSelection();
    render();
    const args = {};
    if (mode === "find") Object.assign(args, { query: $("#query").value, limit: limit() });
    if (mode === "recent") args.limit = 20;
    if (mode === "list") {
      args.include_hidden = state.hidden;
      if (!native) args.include_no_display = state.noDisplay;
    }
    try {
      const value = checked(await call(mode, args));
      if (version !== generation) return;
      const entries = mode === "recent" ? value.recent : mode === "find" ? value.matches : value.apps;
      if (!Array.isArray(entries)) throw new Error(localized("The backend returned no application list."));
      state.entries = entries;
      if (mode === "list") state.total = entries.length;
      const count = entries.length;
      state.notice = { text: mode === "recent" ? localized(count === 1 ? "{n} recent launch by this entry." : "{n} recent launches by this entry.", { n: count }) : mode === "find" ? localized(count === 1 ? "{n} search match." : "{n} search matches.", { n: count }) : localized(count === 1 ? "Listed {n} installed application." : "Listed {n} installed applications.", { n: count }) };
    } catch (error) {
      if (version !== generation) return;
      state.entries = [];
      state.error = true;
      state.notice = { text: errorText(error), error: true };
    }
    state.loading = false;
    render();
  }
  function loadRecentRow() {
    if (!has("recent")) return;
    call("recent", { limit: 7 }).then((value) => {
      state.recentRow = value && Array.isArray(value.recent) ? value.recent : [];
      render();
    }, () => {});
  }
  function browse(mode) {
    clearTimeout(searchTimer);
    $("#query").value = "";
    void load(mode, true);
    $("#query").focus();
  }

  function openLaunch(entry) {
    if (!entry || !has("open") || state.submitting) return;
    state.launching = entry;
    state.menu = false;
    $("#launch-app-id").value = entry.app_id;
    for (const id of ["#launch-uri", "#launch-path", "#launch-extras"]) $(id).value = "";
    $("#uri-field").hidden = native;
    $("#path-field").hidden = native;
    $("#extras-field").hidden = !native;
    note($("#launch-notice"), "");
    render();
    (native ? $("#launch-extras") : $("#launch-uri")).focus();
  }
  function closeLaunch() {
    if (state.submitting) return;
    state.launching = null;
    render();
    $("#query").focus();
  }
  $("#launch-form").onsubmit = (event) => {
    event.preventDefault();
    const target = state.launching;
    if (!target || state.submitting) return;
    const args = { app_id: target.app_id };
    // Empty target lists are omitted: a present `path` argument requests file grants.
    for (const [name, field] of native ? [["extras", "#launch-extras"]] : [["uri", "#launch-uri"], ["path", "#launch-path"]]) {
      const values = lines($(field).value);
      if (values.length) args[name] = values;
    }
    state.submitting = true;
    $("#launch-submit").disabled = true;
    note($("#launch-notice"), localized("Working…"));
    call("open", args).then(checked).then((value) => {
      state.submitting = false;
      state.outcome = value.launched === true && value.app_id === target.app_id ?
        { ok: true, text: localized(value.launched_at ? "OS reported launch of {name} at {at}." : "OS reported launch of {name}.", { name: value.name || target.name || target.app_id, at: when(value.launched_at) }) } :
        { ok: false, text: localized("The launch outcome was not confirmed. Check recent history or running state before trying again.") };
      state.launching = null;
      render();
      loadRecentRow();
      $("#query").focus();
    }).catch((error) => {
      state.submitting = false;
      $("#launch-submit").disabled = false;
      note($("#launch-notice"), errorText(error), "error");
    });
  };
  $("#launch-cancel").onclick = closeLaunch;
  $("#launch").onclick = () => openLaunch(selected());
  $("#running").onclick = () => {
    const entry = selected();
    if (!entry || state.checking) return;
    const version = selection;
    const id = entry.app_id;
    state.checking = true;
    $("#running").disabled = true;
    call("is-running", { app_id: id }).then(checked).then((value) => {
      if (version !== selection || value.app_id !== id) return;
      if (!Array.isArray(value.pids)) throw new Error(localized("No process observation was returned."));
      state.running = value.running ? { ok: true, text: localized("Observed matching PIDs: {pids}. Process-name observation is not an application lifetime guarantee.", { pids: value.pids.join(", ") }) } : { ok: false, text: localized("No matching process was observed.") };
    }).catch((error) => {
      if (version === selection) state.notice = { text: errorText(error), error: true };
    }).finally(() => {
      state.checking = false;
      renderPreview();
      renderFooter();
    });
  };

  $("#query").addEventListener("input", () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      if ($("#query").value.trim()) {
        if (has("find")) void load("find");
      } else if (state.mode === "find") void load("list");
    }, 160);
    renderHead();
  });
  $("#all").onclick = () => browse("list");
  $("#recent").onclick = () => browse("recent");
  $("#clear").onclick = () => browse("list");
  $("#more").onclick = () => {
    state.menu = !state.menu;
    render();
  };
  document.addEventListener("click", (event) => {
    if (state.menu && !event.target.closest("#menu, #more")) {
      state.menu = false;
      render();
    }
  });
  function toggleVisibility(key) {
    state[key] = !state[key];
    if (state.mode === "list") void load("list", state.explicit);
    else render();
  }
  $("#hidden").onclick = () => toggleVisibility("hidden");
  $("#no-display").onclick = () => toggleVisibility("noDisplay");
  $("#raw-option").onclick = $("#raw-toggle").onclick = () => {
    state.raw = !state.raw;
    render();
  };
  function setLimit(value) {
    $("#limit").value = String(Math.min(50, Math.max(1, value)));
    if (state.mode === "find") void load("find");
    else render();
  }
  $("#limit-down").onclick = () => setLimit(limit() - 1);
  $("#limit-up").onclick = () => setLimit(limit() + 1);
  $("#limit").onchange = () => setLimit(limit());

  document.addEventListener("keydown", (event) => {
    const ctrl = event.ctrlKey || event.metaKey;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (key === "Escape") {
      event.preventDefault();
      if (state.menu) {
        state.menu = false;
        render();
      } else if (state.launching) closeLaunch();
      else if ($("#query").value) browse("list");
      return;
    }
    if (state.launching) {
      if (ctrl && key === "Enter") {
        event.preventDefault();
        $("#launch-form").dispatchEvent(new Event("submit", { cancelable: true }));
      }
      return;
    }
    if (ctrl && key === "1" && has("list")) return event.preventDefault(), browse("list");
    if (ctrl && key === "2" && has("recent")) return event.preventDefault(), browse("recent");
    if (ctrl && key === "i" && state.mode === "list") {
      event.preventDefault();
      state.info = !state.info;
      render();
      return;
    }
    if (ctrl && key === "p") {
      event.preventDefault();
      if (isSplit() && !$("#running").hidden) $("#running").click();
      return;
    }
    if (event.target !== $("#query") && /^(INPUT|TEXTAREA)$/.test(event.target.tagName)) return;
    const grid = !isSplit();
    const delta = key === "ArrowDown" ? grid ? columns() : 1 : key === "ArrowUp" ? grid ? -columns() : -1 :
      grid && key === "ArrowRight" ? 1 : grid && key === "ArrowLeft" ? -1 : 0;
    if (delta) {
      event.preventDefault();
      move(delta);
    } else if (key === "Enter" && (event.target === $("#query") || event.target.closest("#results"))) {
      event.preventDefault();
      openLaunch(selected());
    }
  });

  render();
  $("#query").focus();
  if (has("list")) void load("list");
  loadRecentRow();
});
