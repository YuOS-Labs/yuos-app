function calendarView(ui) {
  "use strict";
  const { localized, language: locale } = YuOsApp;
  const $ = (id) => document.getElementById(id);
  const key = (date) => `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
  const icon = (name) => {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
    use.setAttribute("href", `#i-${name}`);
    svg.append(use);
    return svg;
  };
  const when = (value) => {
    if (!value) return localized("Not specified");
    const date = new Date(value);
    if (!Number.isFinite(date.getTime())) return value;
    return /T|:/.test(value) ? date.toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" })
      : date.toLocaleDateString(locale, { dateStyle: "medium" });
  };
  const time = (value) => {
    const date = new Date(value);
    return Number.isFinite(date.getTime()) ? date.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", hour12: false }) : "";
  };
  function weekdays(target, format, className) {
    ui.replace(target, Array.from({ length: 7 }, (_, index) => ui.node("span",
      new Date(2026, 10, 1 + index).toLocaleDateString(locale, { weekday: format }), className ? { class: className } : undefined)));
  }
  function monthStart(month) {
    const start = new Date(month.getFullYear(), month.getMonth(), 1);
    start.setDate(1 - start.getDay());
    return start;
  }
  function agendaRow(event, selected, onclick) {
    const button = ui.node("button", null, { type: "button", class: selected ? "selected" : "",
      "aria-pressed": selected, "data-focus-key": `agenda:${event.id}` });
    const text = ui.node("span");
    text.append(ui.node("strong", event.title || localized("(Untitled event)")));
    if (event.location) text.append(ui.node("span", event.location, { class: "sub" }));
    const times = ui.node("span", null, { class: "time" });
    if (event.start && !/T|:/.test(event.start)) times.append(localized("All day"));
    else times.append(time(event.start), ui.node("br"), event.end ? time(event.end) : "");
    button.append(ui.node("span", null, { class: "stripe" }), text, times);
    button.onclick = onclick;
    return button;
  }
  function detailGrid(event) {
    const grid = ui.node("dl", null, { class: "detail-grid" });
    for (const [label, value] of [[localized("Starts"), when(event.start)], [localized("Ends"), when(event.end)],
      [localized("Location"), event.location || localized("Not specified")]]) grid.append(ui.node("dt", label), ui.node("dd", value));
    return grid;
  }
  function hint(target, text) {
    ui.replace(target, [ui.node("p", text, { class: "muted" })]);
  }
  return { $, key, icon, when, time, weekdays, monthStart, agendaRow, detailGrid, hint };
}

YuOsApp.ready.then((app) => {
  "use strict";
  const { localized, language: locale } = YuOsApp;
  const ui = YuOsUi;
  const view = calendarView(ui);
  const { $, key, icon } = view;
  ui.showApp(app);
  let selectedDay = new Date();
  let month = new Date(selectedDay.getFullYear(), selectedDay.getMonth(), 1);
  let events = [];
  let selectedEvent = null;
  let loaded = false;
  let generation = 0;
  const notice = $("notice");
  const provider = $("provider");
  const providerNames = { local: localized("Local calendar"), google: localized("Google"), outlook: localized("Outlook") };
  const providerName = () => providerNames[provider.value];
  const dateTime = (value) => {
    const date = new Date(value);
    if (!Number.isFinite(date.getTime())) return "";
    const pad = (number) => String(number).padStart(2, "0");
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
  };
  const timestamp = (value) => {
    const date = new Date(value);
    if (!Number.isFinite(date.getTime())) throw new Error(localized("Choose a valid date and time."));
    return date.toISOString();
  };
  const labels = {
    provider: { label: localized("Calendar") }, id: { label: localized("Event") }, title: { label: localized("Title") },
    start: { label: localized("Starts") }, end: { label: localized("Ends") }, description: { label: localized("Description") },
    location: { label: localized("Location") }, attendees: { label: localized("Invite") }, response: { label: localized("Your response") },
    comment: { label: localized("Comment") }, from: { label: localized("From") }, to: { label: localized("To") },
    date: { label: localized("Date") }, confirm: { label: localized("I confirm this invitation or response will be sent to the provider.") },
  };
  labels.description.type = "textarea";
  const fields = (showProvider) => ({
    provider: showProvider ? { label: localized("Calendar"), choices: [provider.value] } : { label: localized("Calendar"), hidden: true },
    id: { label: localized("Event"), hidden: true },
    title: { label: localized("Title"), type: "text", placeholder: localized("Event title") },
    start: { label: localized("Starts"), type: "datetime-local", format: dateTime, parse: timestamp },
    end: { label: localized("Ends"), type: "datetime-local", format: dateTime, parse: timestamp },
    description: { label: localized("Description"), type: "textarea", rows: 3, includeEmpty: true, placeholder: localized("Add description") },
    location: { label: localized("Location"), type: "text", includeEmpty: true, placeholder: localized("Add location") },
    attendees: { label: localized("Invite"), type: "text", placeholder: localized("alice@example.com, bob@example.com") },
    response: { label: localized("Your response") },
    comment: { label: localized("Comment") },
    confirm: { label: localized("I confirm this invitation or response will be sent to the provider.") },
  });
  const choiceNames = { local: localized("Local calendar"), google: localized("Google"), outlook: localized("Outlook"), accepted: localized("Accepted"), tentative: localized("Maybe"), declined: localized("Declined") };
  function nameChoices() {
    const dialog = document.querySelector("dialog[open]");
    if (!dialog) return;
    for (const option of dialog.querySelectorAll("select option")) {
      if (choiceNames[option.value]) option.textContent = choiceNames[option.value];
    }
  }
  const defaults = () => {
    const start = new Date(selectedDay.getFullYear(), selectedDay.getMonth(), selectedDay.getDate(), 9);
    return { provider: provider.value, start: start.toISOString(), end: new Date(start.getTime() + 3600000).toISOString() };
  };
  function edit(command, title, values, submitLabel) {
    ui.command(app, command, values, async () => { await load(); }, { title, description: "", submitLabel, fields: fields(true) });
    nameChoices();
  }
  function dayEvents(date) {
    const start = new Date(date.getFullYear(), date.getMonth(), date.getDate());
    const end = new Date(date.getFullYear(), date.getMonth(), date.getDate() + 1);
    return events.filter((item) => {
      const begins = new Date(item.start);
      const finishes = item.end ? new Date(item.end) : begins;
      return begins < end && (finishes > start || begins >= start);
    });
  }
  function select(event, date) {
    selectedEvent = event.id;
    if (date) selectedDay = date;
    render();
  }
  function selectDay(date) {
    if (key(date) !== key(selectedDay)) {
      selectedEvent = null;
      view.hint($("details"), localized("Select an event to inspect it."));
    }
    selectedDay = date;
    render();
  }
  const responses = {
    accepted: localized("Accepted"), tentative: localized("Maybe"), declined: localized("Declined"),
    pending: localized("Pending"), organizer: localized("Organizer"),
  };
  function responseStatus(value) {
    const normalized = { tentativelyAccepted: "tentative", needsAction: "pending", notResponded: "pending", none: "pending" }[value] || value || "pending";
    return { text: responses[normalized] || value, icon: { accepted: "check", tentative: "maybe", declined: "declined" }[normalized] || "pending" };
  }
  function details() {
    const target = $("details");
    const actions = $("event-actions");
    const event = selectedEvent && events.find((item) => item.id === selectedEvent);
    if (!event) {
      actions.hidden = true;
      return;
    }
    const source = ui.node("div", null, { class: "source" });
    source.append(ui.node("i"), providerName());
    const content = [ui.node("h2", event.title || localized("(Untitled event)")), source, view.detailGrid(event),
      ui.node("p", event.description || localized("No description."), { class: "prose" })];
    if ((event.attendees || []).length) {
      const people = ui.node("div", null, { class: "people" });
      people.append(ui.node("div", localized("Attendees"), { class: "heading" }));
      for (const attendee of event.attendees) {
        const email = attendee.email || String(attendee);
        const status = responseStatus(attendee.response);
        const row = ui.node("div", null, { class: "person" });
        const badge = ui.node("span", null, { class: "status" });
        badge.append(icon(status.icon), status.text);
        row.append(ui.node("span", email.slice(0, 2), { class: "avatar" }), ui.node("span", email, { class: "email" }), badge);
        people.append(row);
      }
      content.push(people);
    }
    ui.replace(target, content);
    const values = { ...event, provider: provider.value };
    const buttons = [];
    const add = (command, label, symbol, run, className) => {
      if (!YuOsApp.tool(app, command)) return;
      const button = ui.node("button", null, { type: "button", class: className || "" });
      button.append(icon(symbol));
      if (className === "danger") { button.setAttribute("aria-label", label); button.title = label; } else button.append(label);
      button.onclick = run;
      buttons.push(button);
    };
    add("update", localized("Edit"), "pen", () => edit("update", localized("Edit Event"), values, localized("Save Changes")));
    if (provider.value !== "local") {
      add("respond", localized("Respond"), "reply", () => edit("respond", localized("Respond to Invitation"), values, localized("Send Response")));
    }
    add("delete", localized("Delete"), "trash", () => ui.command(app, "delete", values, async () => {
      selectedEvent = null;
      await load();
      view.hint(target, localized("Event deleted."));
    }, { title: localized("Delete event?"), description: localized("Delete \"{title}\" from {provider}.", { title: event.title || event.id, provider: providerName() }),
      submitLabel: localized("Delete"), fields: fields(false) }), "danger");
    ui.replace(actions, buttons);
    actions.hidden = !buttons.length;
  }
  function agenda() {
    $("day-title").textContent = selectedDay.toLocaleDateString(locale, { weekday: "long", month: "long", day: "numeric" });
    const values = dayEvents(selectedDay);
    $("day-count").textContent = values.length ? localized(values.length === 1 ? "{n} event" : "{n} events", { n: values.length }) : "";
    ui.replace($("agenda"), values.length ? values.map((event) => view.agendaRow(event, event.id === selectedEvent, () => select(event)))
      : [ui.node("p", localized("No events on this day."), { class: "empty-note" })]);
  }
  function mini() {
    $("mini-title").textContent = month.toLocaleDateString(locale, { year: "numeric", month: "long" });
    const start = view.monthStart(month);
    const cells = Array.from({ length: 7 }, (_, index) => ui.node("span",
      new Date(2026, 10, 1 + index).toLocaleDateString(locale, { weekday: "narrow" }), { class: "weekday" }));
    for (let index = 0; index < 42; index++) {
      const date = new Date(start); date.setDate(start.getDate() + index);
      const classes = [date.getMonth() !== month.getMonth() && "outside", key(date) === key(new Date()) && "today",
        key(date) === key(selectedDay) && "selected", dayEvents(date).length && "has"].filter(Boolean).join(" ");
      const button = ui.node("button", date.getDate(), { type: "button", class: classes, "aria-label": date.toLocaleDateString(locale),
        "aria-pressed": key(date) === key(selectedDay), "data-focus-key": `mini:${key(date)}` });
      button.onclick = () => selectDay(date);
      cells.push(button);
    }
    ui.replace($("mini"), cells);
  }
  function render() {
    const focusKey = document.activeElement?.dataset.focusKey;
    $("month").textContent = month.toLocaleDateString(locale, { year: "numeric", month: "long" });
    $("app").style.setProperty("--provider", `var(--c-${provider.value})`);
    for (const button of $("providers").children) {
      const checked = button.dataset.provider === provider.value;
      button.setAttribute("aria-checked", String(checked));
      button.tabIndex = checked ? 0 : -1;
    }
    const start = view.monthStart(month);
    const cells = [];
    for (let index = 0; index < 42; index++) {
      const date = new Date(start); date.setDate(start.getDate() + index);
      const cell = ui.node("div", null, { class: "day" });
      if (key(date) === key(new Date())) cell.classList.add("today");
      if (date.getMonth() !== month.getMonth()) cell.classList.add("outside");
      if (key(date) === key(selectedDay)) cell.classList.add("selected");
      if (index % 7 === 0 || index % 7 === 6) cell.classList.add("weekend");
      const list = dayEvents(date);
      const label = date.toLocaleDateString(locale);
      const day = ui.node("button", date.getDate(), { type: "button", class: list.length ? "day-number has" : "day-number",
        "aria-label": list.length ? `${label} · ${localized(list.length === 1 ? "{n} event" : "{n} events", { n: list.length })}` : label, "aria-pressed": key(date) === key(selectedDay),
        "data-focus-key": `month:${key(date)}` });
      day.onclick = () => selectDay(date);
      cell.append(day);
      for (const event of list.slice(0, list.length > 3 ? 2 : 3)) {
        const button = ui.node("button", null, { type: "button", class: `event${event.id === selectedEvent ? " selected" : ""}`,
          title: event.title || localized("(Untitled event)"), "aria-pressed": event.id === selectedEvent, "data-focus-key": `event:${key(date)}:${event.id}` });
        button.append(ui.node("span", null, { class: "dot" }), ui.node("span", event.title || localized("(Untitled event)"), { class: "label" }));
        button.onclick = () => select(event, date);
        cell.append(button);
      }
      if (list.length > 3) {
        const more = ui.node("button", localized("{n} more", { n: list.length - 2 }), { type: "button", class: "event more" });
        more.onclick = () => {
          selectDay(date);
          $("agenda").querySelector("button")?.focus();
        };
        cell.append(more);
      }
      cells.push(cell);
    }
    ui.replace($("calendar"), cells);
    mini();
    agenda();
    details();
    $("status").textContent = loaded ? localized(events.length === 1 ? "{provider} · {n} event this month" : "{provider} · {n} events this month", { provider: providerName(), n: events.length }) : providerName();
    if (focusKey) $("app").querySelector(`[data-focus-key="${CSS.escape(focusKey)}"]`)?.focus({ preventScroll: true });
  }
  function load() {
    const request = ++generation;
    events = [];
    loaded = false;
    render();
    if (!YuOsApp.tool(app, "list")) {
      notice.textContent = localized("This entry does not declare the Calendar event-list tool.");
      return;
    }
    return ui.run($("refresh"), () => YuOsApp.call("list", {
      provider: provider.value,
      from: new Date(month.getFullYear(), month.getMonth(), 1).toISOString(),
      to: new Date(month.getFullYear(), month.getMonth() + 1, 1).toISOString(),
    }), (result) => {
      if (request !== generation) return;
      events = ui.rows(result).sort((a, b) => new Date(a.start) - new Date(b.start));
      loaded = true;
      const kept = !selectedEvent || events.some((item) => item.id === selectedEvent);
      if (!kept) selectedEvent = null;
      render();
      if (!kept) view.hint($("details"), localized("This event is no longer in the selected range."));
    }, notice);
  }
  function move(offset) {
    month = new Date(month.getFullYear(), month.getMonth() + offset, 1);
    selectedDay = new Date(month);
    selectedEvent = null;
    view.hint($("details"), localized("Select an event to inspect it."));
    void load();
  }
  $("previous").onclick = () => move(-1);
  $("next").onclick = () => move(1);
  $("mini-previous").onclick = () => move(-1);
  $("mini-next").onclick = () => move(1);
  $("today").onclick = () => {
    selectedDay = new Date();
    month = new Date(selectedDay.getFullYear(), selectedDay.getMonth(), 1);
    selectedEvent = null;
    view.hint($("details"), localized("Select an event to inspect it."));
    void load();
  };
  $("refresh").onclick = load;
  const calendarsToggle = $("calendars-toggle");
  calendarsToggle.onclick = () => {
    calendarsToggle.setAttribute("aria-expanded", String(calendarsToggle.getAttribute("aria-expanded") !== "true"));
  };
  const providers = $("providers");
  for (const value of ["local", "google", "outlook"]) {
    const button = ui.node("button", null, { type: "button", role: "radio", "data-provider": value });
    button.append(ui.node("span", null, { class: "swatch" }), providerNames[value], icon(value === "local" ? "device" : "cloud"));
    button.firstChild.style.background = `var(--c-${value})`;
    button.onclick = () => {
      if (provider.value === value) return;
      provider.value = value;
      provider.dispatchEvent(new Event("change"));
    };
    providers.append(button);
  }
  providers.onkeydown = (event) => {
    const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
    if (!step || event.target.getAttribute("role") !== "radio") return;
    event.preventDefault();
    const buttons = Array.from(providers.children);
    const next = buttons[(buttons.indexOf(event.target) + step + buttons.length) % buttons.length];
    next.click();
    next.focus();
  };
  provider.onchange = () => {
    selectedEvent = null;
    view.hint($("details"), localized("Select an event to inspect it."));
    void load();
  };
  $("create").disabled = !YuOsApp.tool(app, "create");
  $("create").onclick = () => edit("create", localized("New Event"), defaults(), localized("Create Event"));
  if (YuOsApp.tool(app, "invite")) {
    $("invite").hidden = false;
    $("invite").onclick = () => {
      if (provider.value === "local") {
        notice.classList.remove("error");
        notice.textContent = localized("Choose Google or Outlook to send invitations. Local events do not send mail.");
        return;
      }
      edit("invite", localized("Schedule a Meeting"), defaults(), localized("Create and Send Invitations"));
    };
  }
  const menu = $("more");
  const moreButton = $("more-button");
  const groups = { invite: 0, respond: 0, local_event: 1, google_event: 1, outlook_event: 1 };
  const toolNames = {
    invite: localized("Invite people"), respond: localized("Respond to invitation"), local_event: localized("Open local event"), google_event: localized("Open Google event"),
    outlook_event: localized("Open Outlook event"), list: localized("List events"), create: localized("Create event"), update: localized("Update event"),
    delete: localized("Delete event"), today: localized("Today's events"),
  };
  const order = Object.keys(toolNames);
  const tools = [...app.tools].sort((a, b) => (order.indexOf(a.command) + 1 || 99) - (order.indexOf(b.command) + 1 || 99));
  const items = [ui.node("div", localized("Additional App tools"), { class: "heading", "aria-hidden": "true" })];
  const toolName = (command) => toolNames[command] || command;
  let group = null;
  for (const tool of tools) {
    const current = groups[tool.command] ?? 2;
    if (group !== null && current !== group) items.push(ui.node("hr", null, { role: "separator" }));
    group = current;
    const item = ui.node("button", toolName(tool.command), { type: "button", role: "menuitem", tabindex: -1 });
    item.onclick = () => {
      closeMenu(true);
      ui.command(app, tool.name, defaults(), (value) => {
        selectedEvent = null;
        $("event-actions").hidden = true;
        ui.output($("details"), value);
      }, { title: toolName(tool.command), submitLabel: localized("Run"), fields: labels });
      nameChoices();
    };
    items.push(item);
  }
  ui.replace(menu, items);
  moreButton.hidden = !app.tools.length;
  const menuItems = [...menu.querySelectorAll('[role="menuitem"]')];
  function openMenu(last = false) {
    menu.hidden = false;
    moreButton.setAttribute("aria-expanded", "true");
    menuItems.at(last ? -1 : 0)?.focus();
  }
  function closeMenu(restoreFocus) {
    menu.hidden = true;
    moreButton.setAttribute("aria-expanded", "false");
    if (restoreFocus) moreButton.focus();
  }
  moreButton.onclick = () => menu.hidden ? openMenu() : closeMenu(true);
  moreButton.onkeydown = (event) => {
    if (!["ArrowDown", "ArrowUp"].includes(event.key)) return;
    event.preventDefault();
    openMenu(event.key === "ArrowUp");
  };
  menu.onkeydown = (event) => {
    if (event.key === "Tab") {
      closeMenu(true);
      return;
    }
    const index = menuItems.indexOf(document.activeElement);
    const next = { ArrowDown: (index + 1) % menuItems.length, ArrowUp: (index - 1 + menuItems.length) % menuItems.length,
      Home: 0, End: menuItems.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    menuItems[next]?.focus();
  };
  document.addEventListener("click", (event) => {
    if (!menu.hidden && !menu.contains(event.target) && !moreButton.contains(event.target)) closeMenu(false);
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !menu.hidden) {
      event.preventDefault();
      closeMenu(true);
    }
  });
  view.weekdays($("weekdays"), "short");
  view.hint($("details"), localized("Select an event to inspect it."));
  void load();
});
