YuOsApp.ready.then((app) => {
  "use strict";
  const { node, rows, command } = YuOsUi;
  const { localized, language, call } = YuOsApp;
  const $ = (id) => document.getElementById(id);
  const has = (name) => Boolean(YuOsApp.tool(app, name));
  const takes = (name, argument) => YuOsApp.tool(app, name)?.args?.some((item) => item.name === argument);
  const EVERY = "*";
  const STARRED = "\u2605";
  const PAGE = 50;

  let accounts = [];
  let account = null;
  let folders = [];
  let folder = "INBOX";
  let messages = [];
  let current = null;
  let draft = null;
  let query = "";
  let unreadOnly = false;
  let limit = PAGE;
  let exhausted = false;
  let extending = false;
  let everywhere = false;
  let listing = 0;
  let reading = 0;
  let writing = null;
  let toastTimer = 0;
  let picked = new Set();
  let lastPicked = null;
  let keys = [];
  /* Seconds in which a letter can be taken back. */
  const REGRET = 10;

  /* Building blocks */

  function icon(name, cls) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
    use.setAttribute("href", `#i-${name}`);
    svg.setAttribute("aria-hidden", "true");
    if (cls) svg.setAttribute("class", cls);
    svg.append(use);
    return svg;
  }

  function button(cls, content, onclick) {
    const element = node("button", null, { type: "button", class: cls });
    element.append(...content);
    element.onclick = onclick;
    return element;
  }

  const TINTS = [
    ["#ffe4e6", "#be123c", "#fda4af"], ["#ffedd5", "#c2410c", "#fdba74"], ["#fef3c7", "#b45309", "#fcd34d"], ["#d1fae5", "#047857", "#6ee7b7"],
    ["#ccfbf1", "#0f766e", "#5eead4"], ["#e0f2fe", "#0369a1", "#7dd3fc"], ["#e0e7ff", "#4338ca", "#a5b4fc"], ["#ede9fe", "#6d28d9", "#c4b5fd"],
  ];

  function avatar(name, key, element = node("span", null, { class: "avatar" })) {
    let hash = 0x811c9dc5;
    for (const byte of new TextEncoder().encode(key.toLowerCase())) hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
    const [tint, ink, dark] = TINTS[((hash ^ (hash >>> 15)) >>> 0) % TINTS.length];
    element.setAttribute("aria-hidden", "true");
    element.textContent = (name.match(/[\p{L}\p{N}]/u)?.[0] || "?").toLocaleUpperCase();
    element.style.cssText = `--tint:${tint};--tint-ink:${ink};--tint-dark:${dark}33;--tint-ink-dark:${dark}`;
    return element;
  }

  function accountAvatar(item) {
    if (item.id !== EVERY) return avatar(item.name || item.email, item.email || item.id);
    const element = avatar("", "");
    element.replaceChildren(icon("inbox"));
    element.style.cssText = "--tint:#005cfe1f;--tint-ink:#005cfe;--tint-dark:#005cfe52;--tint-ink-dark:#5e9bff";
    return element;
  }

  function toast(text, undo, seconds = 6) {
    $("toast").firstElementChild.textContent = text;
    $("toast").hidden = !text;
    $("undo").hidden = !undo;
    $("undo").onclick = () => {
      $("toast").hidden = true;
      void undo();
    };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { $("toast").hidden = true; }, seconds * 1000);
  }

  function parsePerson(raw) {
    const text = (raw || "").trim();
    const match = text.match(/^(.*?)<([^>]+)>$/);
    if (match) return { name: match[1].trim().replace(/^"|"$/g, "") || match[2].trim(), address: match[2].trim() };
    return { name: text || localized("Unknown sender"), address: text.includes("@") ? text : "" };
  }

  const list = (value) => (Array.isArray(value) ? value : value ? [value] : []);
  const same = (a, b) => a.toLowerCase() === b.toLowerCase();
  const subjectOf = (message) => message.subject?.trim() || localized("(No subject)");
  const clock = (date) => date.toLocaleTimeString(language, { hour: "2-digit", minute: "2-digit", hour12: false });

  function daysAgo(date) {
    const midnight = (value) => new Date(value.getFullYear(), value.getMonth(), value.getDate());
    return Math.round((midnight(new Date()) - midnight(date)) / 86400000);
  }

  function shortDate(date) {
    return Math.abs(daysAgo(date)) < 300
      ? date.toLocaleDateString(language, { month: "short", day: "numeric" })
      : date.toLocaleDateString(language, { year: "numeric", month: "numeric", day: "numeric" });
  }

  function period(date) {
    const days = daysAgo(date);
    if (days <= 0) return localized("Today");
    if (days === 1) return localized("Yesterday");
    return days < 7 ? localized("Last 7 days") : localized("Earlier");
  }

  function pressed(group, chosen) {
    for (const item of $(group).children) item.setAttribute("aria-pressed", String(item === chosen));
  }

  /* Menus */

  const menus = [
    ["account", "account-menu"], ["ai", "ai-menu"], ["more", "more-menu"], ["folder-more", "folder-menu"], ["pick-move", "pick-move-menu"],
  ];
  function toggleMenu(opener) {
    for (const [trigger, menu] of menus) {
      const open = trigger === opener && $(menu).hidden;
      $(menu).hidden = !open;
      $(trigger).setAttribute("aria-expanded", String(open));
    }
  }
  document.addEventListener("click", (event) => {
    if (!event.target.closest(".anchor")) toggleMenu(null);
    if (!event.target.closest(".side, #drawer")) $("mail").classList.remove("folders-open");
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || document.querySelector("dialog[open]")) return;
    if (menus.some(([, menu]) => !$(menu).hidden)) toggleMenu(null);
    else if (picked.size) unpick();
    else closeReader();
  });

  /* Folders */

  function folderKind(item) {
    if (item.id === STARRED) return "star";
    const names = { inbox: "inbox", drafts: "drafts", sent: "sent", archives: "archive", archive: "archive", trash: "trash", junk: "junk", spam: "junk", outbox: "outbox", snoozed: "clock" };
    return names[(item.special_use || []).find((use) => names[use])] || names[item.id.toLowerCase()] || "folder";
  }

  function folderName(item) {
    const names = { inbox: "Inbox", drafts: "Drafts", sent: "Sent", archive: "Archive", trash: "Trash", junk: "Junk", outbox: "Outbox", clock: "Snoozed" };
    const kind = folderKind(item);
    return names[kind] ? localized(names[kind]) : item.name || item.id;
  }

  const activeFolder = () => folders.find((item) => item.id === folder);
  const ownMail = () => ["drafts", "sent", "outbox"].includes(folderKind(activeFolder() || { id: folder }));

  function renderFolders() {
    $("folders").replaceChildren(...folders.map((item) => {
      const element = button("", [icon(folderKind(item)), node("span", folderName(item))], () => openFolder(item.id));
      const count = item.id === "Outbox" ? item.total_count : item.unread_count;
      if (count > 0) element.append(node("span", count));
      element.setAttribute("aria-current", String(item.id === folder && !query));
      return element;
    }));
    if (account !== EVERY && has("folder_create")) {
      $("folders").append(button("ghost", [icon("plus"), node("span", localized("New folder"))], () => nameFolder(null)));
    }
    const active = activeFolder();
    $("title").textContent = query ? localized("Search") : active ? folderName(active) : "";
    $("count").textContent = !query && active?.unread_count > 0 ? active.unread_count : "";
    $("filter").hidden = Boolean(query) || folder === "Outbox";
    renderFolderActions();
  }

  /** What the owner can do with the folder in view. */
  function renderFolderActions() {
    const active = query ? null : activeFolder();
    const emptied = ["Trash", "Junk"].includes(active?.id) && messages.length && has("folder_empty");
    $("empty-folder").hidden = !emptied;
    $("empty-folder").textContent = localized("Empty");
    $("empty-folder").classList.remove("danger");
    const own = active && !active.special_use?.length && active.id !== STARRED && account !== EVERY;
    $("folder-more").hidden = !own || !has("folder_rename");
    const remove = button("", [icon("trash"), node("span", localized("Delete folder"))], async (event) => {
      event.stopPropagation();
      if (!remove.dataset.sure) {
        remove.dataset.sure = "yes";
        remove.lastElementChild.textContent = localized("Delete it with its mail");
        return;
      }
      toggleMenu(null);
      const gone = folder;
      try {
        await call("folder_remove", { account, folder: gone, confirm: true });
        await loadFolders();
        await openFolder("INBOX");
      } catch (error) {
        toast(error.message);
      }
    });
    $("folder-menu").replaceChildren(
      button("", [icon("compose"), node("span", localized("Rename folder"))], () => { toggleMenu(null); nameFolder(folder); }), remove,
    );
  }

  async function emptyFolder() {
    const element = $("empty-folder");
    if (!element.classList.contains("danger")) {
      element.classList.add("danger");
      element.textContent = localized("Delete everything forever");
      return;
    }
    element.hidden = true;
    closeReader();
    try {
      await Promise.all(chosenAccounts().map((item) => call("folder_empty", { account: item.id, folder, confirm: true })));
    } catch (error) {
      toast(error.message);
    }
    await reload();
  }

  function nameFolder(id) {
    $("folder-heading").textContent = localized(id ? "Rename folder" : "New folder");
    const place = id ? id.replace(/[^/.]*$/, "") : "";
    $("folder-name").value = id ? id.slice(place.length) : "";
    $("folder-error").textContent = "";
    $("folder-form").onsubmit = async (event) => {
      event.preventDefault();
      const name = $("folder-name").value.trim();
      try {
        if (id) await call("folder_rename", { account, folder: id, name });
        else await call("folder_create", { account, name });
        $("folder-dialog").close();
        await loadFolders();
        if (id) await openFolder(place + name);
      } catch (error) {
        $("folder-error").textContent = error.message;
      }
    };
    $("folder-dialog").showModal();
    $("folder-name").focus();
  }

  const chosenAccounts = () => accounts.filter((item) => item.id !== EVERY && (account === EVERY || item.id === account));

  async function loadFolders() {
    if (!has("folders")) return;
    const owner = account;
    const results = await Promise.all(chosenAccounts().map((item) => call("folders", { account: item.id })));
    if (owner !== account) return;
    const merged = new Map();
    for (const item of results.flatMap((result) => rows(result, ["folders"]))) {
      const known = merged.get(item.id);
      if (known) for (const count of ["unread_count", "total_count"]) known[count] += item[count];
      else merged.set(item.id, { ...item });
    }
    const order = ["INBOX", "Snoozed", "Drafts", "Outbox", "Sent", "Archive", "Junk", "Trash"];
    const place = (item) => (order.includes(item.id) ? order.indexOf(item.id) : order.length);
    folders = [...merged.values()].sort((a, b) => place(a) - place(b));
    if (takes("list", "starred")) {
      const after = folders.findLastIndex((item) => ["INBOX", "Snoozed"].includes(item.id)) + 1;
      folders.splice(after, 0, { id: STARRED, name: localized("Starred"), unread_count: 0 });
    }
    if (!activeFolder() && folders.length) folder = folders[0].id;
    const problem = results.map((result) => result.sync_error).filter(Boolean).join("\n");
    $("offline").hidden = !problem;
    $("offline").title = problem;
    renderFolders();
  }

  async function openFolder(id) {
    folder = id;
    query = "";
    $("query").value = "";
    $("mail").classList.remove("folders-open");
    closeReader();
    messages = [];
    renderFolders();
    await restartList();
  }

  /* Messages */

  const restartList = () => {
    unpick();
    limit = PAGE;
    exhausted = extending = everywhere = false;
    return loadMessages();
  };

  /** Waiting messages are in the order of their time. */
  const inOrder = () => !query && ["Outbox", "Snoozed"].includes(folder);
  const when = (message) => new Date(message.due > message.date ? message.due : message.date);
  const rowDate = (message) => {
    const date = when(message);
    if (message.due && (message.folder === "Outbox" || folder === "Snoozed")) return `${shortDate(date)} ${clock(date)}`;
    return daysAgo(date) <= 1 ? clock(date) : shortDate(date);
  };

  function listCall(owner) {
    const base = { account: owner, "max-results": limit };
    if (query) return ["search", { ...base, query, ...(everywhere && { remote: true }) }];
    return ["list", { ...base, ...(folder === STARRED ? { starred: true } : { folder }), ...(unreadOnly && { unread: true }) }];
  }

  async function loadMessages() {
    const request = ++listing;
    if (!has(query ? "search" : "list")) return;
    try {
      const results = await Promise.all(chosenAccounts().map((item) => call(...listCall(item.id)).catch((error) => {
        // One mailbox can lack a folder that another has.
        if (account === EVERY) return { messages: [] };
        throw error;
      })));
      if (request !== listing) return;
      messages = results.flatMap((result) => rows(result, ["messages"]))
        .sort((a, b) => (inOrder() ? new Date(a.due) - new Date(b.due) : when(b) - when(a))).slice(0, limit);
      renderMessages();
      const problem = results.map((result) => result.sync_error).find(Boolean);
      if (problem) toast(problem);
    } catch (error) {
      if (request === listing) toast(error.message);
    }
  }

  /** Show more once the list ends: first what is here, then older mail from the service. */
  async function extendList() {
    if (extending || exhausted || !messages.length) return;
    extending = true;
    const [shown, request] = [messages.length, listing];
    if (shown < limit) {
      if (query || [STARRED, "Outbox", "Snoozed"].includes(folder) || !takes("sync", "older")) exhausted = true;
      else await Promise.all(chosenAccounts().map((item) => call("sync", { account: item.id, folder, older: true }).catch(() => {})));
    }
    if (!exhausted && request === listing) {
      limit += PAGE;
      await loadMessages();
      exhausted = messages.length <= shown;
    }
    extending = false;
  }

  function renderMessages() {
    const children = [];
    let group = "";
    for (const message of messages) {
      const date = when(message);
      if (!inOrder() && period(date) !== group) children.push(node("h3", group = period(date)));
      const other = ownMail() && list(message.to).length ? parsePerson(list(message.to).join(", ")) : parsePerson(message.from);
      const row = button(message.unread ? "row unread" : "row", [
        node("span", null, { class: "dot" }),
        rowAvatar(message, other),
        node("span", other.name, { class: "name" }),
        node("span", subjectOf(message), { class: "title" }),
        node("span", message.snippet || "", { class: "snippet" }),
        marks(message),
        node("span", rowDate(message), { class: "date" }),
      ], (event) => pressRow(message, event));
      row.dataset.id = message.id;
      row.classList.toggle("picked", picked.has(message.id));
      row.setAttribute("aria-current", String(message.id === current?.id));
      children.push(row);
    }
    const elsewhere = query && !everywhere && takes("search", "remote")
      ? [button("soft everywhere", [icon("search"), node("span", localized("Search the mail server"))], searchEverywhere)] : [];
    $("messages").replaceChildren(...children, ...(messages.length ? elsewhere : []));
    $("empty").querySelector(".everywhere")?.remove();
    if (!messages.length) $("empty").append(...elsewhere);
    $("messages").hidden = !messages.length;
    $("empty").hidden = Boolean(messages.length);
    picked = new Set(messages.filter((message) => picked.has(message.id)).map((message) => message.id));
    renderPicked();
    renderFolderActions();
    $("empty").querySelector("span").textContent = query ? localized("No results") : localized("No messages");
  }

  /** The avatar picks its message. */
  function rowAvatar(message, person) {
    const element = avatar(person.name, person.address || person.name);
    if (!has("batch")) return element;
    element.append(icon("check"));
    element.onclick = (event) => {
      event.stopPropagation();
      togglePicked(message.id);
    };
    return element;
  }

  function pressRow(message, event) {
    if (has("batch") && event.shiftKey && lastPicked) {
      const [from, to] = [lastPicked, message.id].map((id) => messages.findIndex((item) => item.id === id)).sort((a, b) => a - b);
      for (const item of messages.slice(Math.max(from, 0), to + 1)) picked.add(item.id);
      renderPicked();
    } else if (has("batch") && (event.ctrlKey || event.metaKey || picked.size)) togglePicked(message.id);
    else void openMessage(message);
  }

  function togglePicked(id) {
    if (!picked.delete(id)) picked.add(id);
    lastPicked = id;
    renderPicked();
  }

  function unpick() {
    picked.clear();
    renderPicked();
  }

  const pickedMessages = () => messages.filter((message) => picked.has(message.id));

  function renderPicked() {
    for (const row of $("messages").querySelectorAll(".row")) row.classList.toggle("picked", picked.has(row.dataset.id));
    $("messages").classList.toggle("picking", picked.size > 0);
    $("picked-bar").hidden = !picked.size;
    $("list-bar").hidden = Boolean(picked.size);
    if (!picked.size) return;
    const chosen = pickedMessages();
    $("picked-count").textContent = localized("{count} selected", { count: picked.size });
    $("pick-all").hidden = picked.size >= messages.length;
    const waiting = chosen.every((message) => message.folder === "Outbox");
    const unread = chosen.some((message) => message.unread);
    $("pick-read").replaceChildren(icon(unread ? "read" : "unread"));
    $("pick-read").title = localized(unread ? "Mark as read" : "Mark as unread");
    $("pick-read").setAttribute("aria-label", $("pick-read").title);
    for (const id of ["pick-read", "pick-star", "pick-delete", "pick-move"]) $(id).hidden = waiting;
    $("pick-later").hidden = !has("snooze") || !chosen.every((message) => message.folder === "INBOX");
    $("pick-archive").hidden = waiting || chosen.every((message) => message.folder === "Archive");
    $("pick-move-menu").replaceChildren(...targets(chosen.every((message) => message.folder === chosen[0].folder) && chosen[0].folder).map((target) =>
      button("", [icon(folderKind(target)), node("span", folderName(target))], () => { toggleMenu(null); void relocate(chosen, target.id); })));
  }

  /** Run a tool for messages of several accounts, once per account. */
  async function forAccounts(chosen, tool, args) {
    const owners = [...new Set(chosen.map((message) => message.account))];
    return Promise.all(owners.map((owner) => {
      const own = chosen.filter((message) => message.account === owner);
      return call(tool, { account: owner, ids: own.map((message) => message.id), ...args }).then((result) => [own, result]);
    }));
  }

  /** Folders that take messages from another one. */
  const targets = (from) => folders.filter((target) => ![STARRED, "Drafts", "Sent", "Outbox", "Snoozed", from].includes(target.id));

  function takeAway(chosen) {
    const gone = new Set(chosen.map((message) => message.id));
    if (gone.has(current?.id)) closeReader();
    messages = messages.filter((message) => !gone.has(message.id));
    picked.clear();
    renderMessages();
  }

  async function relocate(chosen, target) {
    const moving = chosen.filter((message) => message.folder !== target);
    if (!moving.length) return;
    takeAway(moving);
    try {
      const results = await forAccounts(moving, "batch", { action: "move", folder: target });
      const moved = results.flatMap(([own, result]) => own.map((message, at) => ({ account: message.account, id: result.ids[at], from: message.folder })));
      toast(moved.length > 1 ? localized("{count} messages moved.", { count: moved.length }) : localized("Message moved."), async () => {
        for (const from of new Set(moved.map((message) => message.from))) {
          await forAccounts(moved.filter((message) => message.from === from), "batch", { action: "move", folder: from }).catch((error) => toast(error.message));
        }
        await reload();
      });
    } catch (error) {
      toast(error.message);
    }
    await reload();
  }

  async function discardAll(chosen) {
    const last = chosen.filter((message) => ["Trash", "Junk", "Drafts"].includes(message.folder));
    if (last.length) {
      takeAway(last);
      await forAccounts(last, "batch_delete", { confirm: true }).catch((error) => toast(error.message));
      await reload();
    }
    await relocate(chosen.filter((message) => !last.includes(message)), "Trash");
  }

  async function markAll(state) {
    const chosen = pickedMessages();
    unpick();
    await forAccounts(chosen, "batch", { action: state }).catch((error) => toast(error.message));
    await reload();
  }

  /* Later */

  const wallClock = (date) => new Date(date - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);

  /** Ask for a time and hand it over. */
  function chooseTime(label, done) {
    const now = new Date();
    const at = (days, hour) => new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour);
    const weekday = (now.getDay() + 6) % 7;
    const choices = [
      ...(now.getHours() < 17 ? [["This evening", at(0, 18)]] : []), ["Tomorrow", at(1, 8)],
      ...(weekday < 4 ? [["This weekend", at(5 - weekday, 9)]] : []), ...(weekday < 6 ? [["Next week", at(7 - weekday, 8)]] : []),
    ];
    const finish = (date) => { $("later-dialog").close(); void done(wallClock(date), `${shortDate(date)} ${clock(date)}`); };
    $("later-choices").replaceChildren(...choices.map(([name, date]) =>
      button("choice", [node("span", localized(name)), node("span", daysAgo(date) ? `${shortDate(date)} ${clock(date)}` : clock(date), { class: "muted" })], () => finish(date))));
    $("later-time").value = wallClock(choices[0][1]);
    $("later-done").textContent = label;
    $("later-dialog").setAttribute("aria-label", label);
    $("later-error").textContent = "";
    $("later-form").onsubmit = (event) => {
      event.preventDefault();
      const date = new Date($("later-time").value);
      if (date > new Date()) finish(date);
      else $("later-error").textContent = localized("Choose a time in the future.");
    };
    $("later-dialog").showModal();
  }

  function snooze(chosen) {
    chooseTime(localized("Remind me"), async (until, shown) => {
      takeAway(chosen);
      try {
        await forAccounts(chosen, "snooze", { until });
        toast(localized("It comes back at {time}.", { time: shown }));
      } catch (error) {
        toast(error.message);
      }
      await reload();
    });
  }

  function marks(message) {
    const element = node("span", null, { class: "marks" });
    if (message.starred) element.append(icon("star-full", "starred"));
    if (message.has_attachments) element.append(icon("clip"));
    return element;
  }

  async function searchEverywhere() {
    if (!query || everywhere) return;
    everywhere = true;
    $("sync").disabled = true;
    await loadMessages();
    $("sync").disabled = false;
  }

  function markCurrent() {
    for (const row of $("messages").querySelectorAll(".row")) row.setAttribute("aria-current", String(row.dataset.id === current?.id));
  }

  /* Reader */

  function closeReader() {
    ++reading;
    current = draft = null;
    $("reader").hidden = true;
    $("mail").classList.remove("reading");
    markCurrent();
  }

  async function openMessage(summary) {
    const request = ++reading;
    try {
      const message = await call("read", { account: summary.account, id: summary.id });
      if (request !== reading) return;
      current = message;
      draft = null;
      $("reader").hidden = false;
      $("mail").classList.add("reading");
      markCurrent();
      renderMessage();
      $("page").scrollTop = 0;
      if (matchMedia("(max-width: 959px)").matches) $("reader").focus();
      if (message.unread) await mark("read");
    } catch (error) {
      if (request === reading) toast(error.message);
    }
  }

  /** Change a flag here at once, then store it. */
  async function mark(state) {
    if (!has("mark")) return;
    const { id, account: owner } = current;
    const change = { read: { unread: false }, unread: { unread: true }, starred: { starred: true }, unstarred: { starred: false } }[state];
    for (const item of [current, ...messages.filter((listed) => listed.id === id)]) Object.assign(item, change);
    renderStar();
    renderMessages();
    try {
      const result = await call("mark", { account: owner, id, state });
      if (result.sync_error) toast(result.sync_error);
      await loadFolders();
    } catch (error) {
      toast(error.message);
    }
  }

  function renderStar() {
    const label = localized(current.starred ? "Remove star" : "Star");
    $("star").replaceChildren(icon(current.starred ? "star-full" : "star", current.starred ? "starred" : ""));
    $("star").setAttribute("aria-pressed", String(Boolean(current.starred)));
    $("star").setAttribute("aria-label", label);
    $("star").title = label;
    $("star").hidden = !has("mark");
  }

  function renderMore() {
    const item = (name, label, run) => button("", [icon(name), node("span", label)], () => { toggleMenu(null); void run(); });
    const places = has("move") && current.folder !== "Drafts" ? targets(current.folder) : [];
    $("more-menu").replaceChildren(
      ...(has("mark") ? [item("unread", localized("Mark as unread"), async () => { const done = mark("unread"); closeReader(); await done; })] : []),
      ...(has("block") && !["Drafts", "Sent", "Junk"].includes(current.folder) ? [item("block", localized("Block sender"), blockSender)] : []),
      ...(places.length ? [node("hr"), node("small", localized("Move to"))] : []),
      ...places.map((target) => item(folderKind(target), folderName(target), () => move(target.id))),
    );
    $("more").hidden = !$("more-menu").childElementCount;
  }

  async function blockSender() {
    const { account: owner, id, from } = current;
    takeAway([current]);
    try {
      await call("block", { account: owner, id });
      toast(localized("Mail from {name} now goes to Junk.", { name: parsePerson(from).name }));
    } catch (error) {
      toast(error.message);
    }
    await reload();
  }

  async function unsubscribe() {
    try {
      const result = await call("unsubscribe", { account: current.account, id: current.id });
      if (result.page) return openLink(result.page);
      $("unsubscribe").hidden = true;
      toast(localized("You left this mailing list."));
    } catch (error) {
      toast(error.message);
    }
  }

  const SEALS = {
    signed: ["seal", "good", "The signature is the sender’s"], sign: ["seal", "good", "Sign"], unverified: ["seal", "", "The signature could not be checked"],
    invalid: ["junk", "bad", "The message was changed after it was signed"], encrypted: ["lock", "good", "Encrypted"], encrypt: ["lock", "good", "Encrypt"],
    locked: ["lock", "bad", "No key on this computer opens it"],
  };

  function renderSeals() {
    $("seals").replaceChildren(...(current.security || []).filter((seal) => SEALS[seal]).map((seal) => {
      const [name, tone, hint] = SEALS[seal];
      const element = node("span", null, { class: tone, title: localized(hint), role: "img", "aria-label": localized(hint) });
      element.append(icon(name));
      return element;
    }));
    $("unsubscribe").hidden = !current.unsubscribe || !has("unsubscribe");
  }

  /** Why a letter has not left yet, or when a message comes back. */
  function renderWaiting() {
    const due = current.due ? new Date(current.due) : null;
    const time = due && `${shortDate(due)} ${clock(due)}`;
    const element = $("waiting");
    element.hidden = false;
    if (current.folder === "Outbox") {
      const text = current.problem || (current.waiting ? localized("The mail server did not answer. Mail keeps trying.") : localized("Will be sent at {time}", { time }));
      element.replaceChildren(icon(current.problem ? "junk" : "clock"), node("span", text, { class: current.problem ? "problem" : "" }));
    } else if (current.folder === "INBOX" && due > new Date()) {
      element.replaceChildren(icon("clock"), node("span", localized("Comes back at {time}", { time })), button("soft", [node("span", localized("Return now"))], async () => {
        const back = current;
        closeReader();
        await call("snooze", { account: back.account, ids: [back.id] }).catch((error) => toast(error.message));
        await reload();
      }));
    } else element.hidden = true;
  }

  /** Take a letter back from the Outbox and open it again. */
  async function takeBack(letter) {
    const { draft: back } = await call("outbox_cancel", { account: letter.account, id: letter.id });
    closeReader();
    editDraft(back);
    await reload();
  }

  function renderConversation() {
    const others = current.conversation || [];
    $("conversation").hidden = !others.length;
    $("conversation").replaceChildren(...others.map((message) => {
      const sender = parsePerson(message.from);
      const date = new Date(message.date);
      return button("", [
        avatar(sender.name, sender.address || sender.name), node("strong", sender.name),
        node("span", message.snippet || "", { class: "muted" }),
        node("time", daysAgo(date) <= 1 ? clock(date) : shortDate(date), { class: "muted" }),
      ], () => openMessage(message));
    }));
  }

  function renderInvitation() {
    const event = current.invitation;
    $("invitation").hidden = !event;
    if (!event) return;
    const [start, end] = [new Date(event.start), new Date(event.end)];
    let when = event.all_day ? shortDate(new Date(`${event.start}T00:00`)) : `${shortDate(start)} ${clock(start)} – ${start.toDateString() === end.toDateString() ? "" : `${shortDate(end)} `}${clock(end)}`;
    if (event.repeats) when += ` · ${localized("Repeats")}`;
    const what = node("div");
    what.append(node("strong", event.title || localized("(No subject)")), node("span", when, { class: "muted" }));
    if (event.location) what.append(node("span", event.location, { class: "muted" }));
    if (event.method === "CANCEL") what.append(node("span", localized("This event was cancelled."), { class: "problem" }));
    if (event.method === "REQUEST" && has("invite_reply")) {
      const answers = node("div", null, { class: "answers" });
      answers.append(...[["accept", "Accept"], ["tentative", "Maybe"], ["decline", "Decline"]].map(([response, label]) =>
        button(event.response === response ? "solid capsule" : "soft", [node("span", localized(label))], () => answerInvitation(response))));
      what.append(answers);
    }
    $("invitation").replaceChildren(icon("calendar"), what);
  }

  async function answerInvitation(response) {
    const { id, account: owner, invitation } = current;
    if (invitation.response === response) return;
    try {
      const result = await call("invite_reply", { account: owner, id, response, "request-id": crypto.randomUUID() });
      if (current?.id === id) {
        current.invitation = result.invitation;
        renderInvitation();
      }
      toast(localized("Your answer was sent."));
    } catch (error) {
      toast(error.message);
    }
  }

  function renderMessage() {
    const message = current;
    const sender = parsePerson(message.from);
    const date = new Date(message.date);
    $("subject").textContent = subjectOf(message);
    avatar(sender.name, sender.address || sender.name, $("avatar"));
    $("from-name").textContent = sender.name;
    $("from-address").textContent = sender.address === sender.name ? "" : sender.address;
    $("to-line").textContent = [...list(message.to), ...list(message.cc)].join(", ");
    $("to-line").parentElement.hidden = !$("to-line").textContent;
    $("date").textContent = `${shortDate(date)} ${clock(date)}`;
    $("assistant").hidden = true;
    $("archive").hidden = !has("move") || ["Archive", "Drafts"].includes(message.folder);
    $("delete").hidden = !has(forGood() ? "delete" : "move");
    $("delete").title = localized(forGood() ? "Delete forever" : "Delete");
    renderStar();
    renderMore();
    renderSeals();
    renderWaiting();
    const outgoing = message.folder === "Outbox";
    $("later").hidden = !has("snooze") || message.folder !== "INBOX";
    for (const id of ["archive", "delete", "star", "more", "ai"]) $(id).hidden ||= outgoing;
    if (!outgoing) $("ai").hidden = !assistants.length;
    renderConversation();
    renderInvitation();

    const inline = (message.attachments || []).some((file) => file.inline);
    const web = message.remote_images > 0;
    $("show-images").hidden = !web || message.images_allowed || !has("message_images");
    renderBody({});
    if (inline || (web && message.images_allowed)) void loadImages(web && message.images_allowed);
    $("files").replaceChildren(...(message.attachments || []).filter((file) => !file.inline).map(fileCard));

    const soft = (name, label, run) => button("soft", [icon(name), node("span", localized(label))], run);
    if (outgoing) {
      const now = button("solid capsule", [icon("sent"), node("span", localized("Send now"))], async () => {
        now.disabled = true;
        try {
          await call("outbox_send", { account: message.account, id: message.id });
          toast(localized("Message sent."));
          closeReader();
        } catch (error) {
          toast(error.message);
          now.disabled = false;
        }
        await reload();
      });
      $("actions").replaceChildren(soft("compose", "Edit draft", () => takeBack(message).catch((error) => toast(error.message))), now);
    } else if (folderKind({ id: message.folder }) === "drafts") {
      $("actions").replaceChildren();
      void loadDraft();
    } else if (has("send") || has("draft_save")) {
      $("actions").replaceChildren(
        soft("reply", "Reply", () => reply(false)),
        soft("reply-all", "Reply all", () => reply(true)),
        soft("forward", "Forward", forward),
      );
    }
  }

  function renderBody(images) {
    // A fresh element drops the previous message's isolated tree.
    const body = node("div", null, { id: "body" });
    $("body").replaceWith(body);
    if (current.html?.trim()) {
      YuLetter.show(body, current.html, images, openLink);
    } else {
      body.className = "plain";
      body.textContent = current.body || "";
    }
  }

  async function loadImages(remote) {
    const { id, account: owner } = current;
    if (!has("message_images")) return;
    try {
      const result = await call("message_images", { account: owner, id, ...(remote && { remote: true }) });
      if (current?.id !== id) return;
      renderBody(Object.fromEntries(rows(result, ["images"]).map((image) => [image.url, `data:${image.content_type};base64,${image.data}`])));
    } catch (error) {
      toast(error.message);
    }
  }

  function openLink(link) {
    if (/^mailto:/i.test(link)) {
      compose({ to: decodeURIComponent(link.slice(7).split("?")[0]) });
      return;
    }
    // The page runs in a sandbox that cannot open windows.
    const field = node("textarea", null, { style: "position:fixed;opacity:0" });
    field.value = link;
    document.body.append(field);
    field.select();
    const copied = document.execCommand("copy");
    field.remove();
    toast(copied ? localized("Link copied: {link}", { link }) : link);
  }

  function fileCard(file) {
    const extension = (file.name.match(/\.([^.]{1,4})$/)?.[1] || "").toLowerCase();
    const kinds = { pdf: "#e5484d", doc: "#3b82f6", docx: "#3b82f6", txt: "#3b82f6", md: "#3b82f6", xls: "#16a34a", xlsx: "#16a34a", csv: "#16a34a", ppt: "#ea7317", pptx: "#ea7317", png: "#8b5cf6", jpg: "#8b5cf6", jpeg: "#8b5cf6", gif: "#8b5cf6", webp: "#8b5cf6", svg: "#8b5cf6" };
    const size = sizeOf(file.size);
    const what = node("span", null, { class: "what" });
    what.append(node("span", file.name), node("small", size));
    const { account: owner, id } = current;
    const card = button("file", [node("span", extension.toUpperCase(), { class: "kind", style: `--kind:${kinds[extension] || "#71717a"}` }), what, icon("download")], () => command(app, "attachment_download", {
      account: owner, id, attachment: file.id,
    }, (result) => toast(localized("Saved to {path}", { path: result.path })), {
      title: localized("Save attachment"), description: "", submitLabel: localized("Save"),
      fields: {
        account: { hidden: true }, id: { hidden: true }, attachment: { hidden: true }, "max-bytes": { hidden: true },
        output: { label: localized("Path"), type: "text", placeholder: `/tmp/${file.name}` },
      },
    }));
    card.disabled = !has("attachment_download");
    return card;
  }

  const forGood = () => ["Trash", "Junk", "Drafts"].includes(current.folder);
  const reload = () => Promise.all([loadFolders(), loadMessages()]);

  const move = (target) => relocate([current], target);

  const remove = () => discardAll([current]);

  async function loadDraft() {
    if (!has("native_draft")) return;
    const { id } = current;
    try {
      const result = await call("native_draft", { id });
      if (current?.id !== id || !result.draft) return;
      draft = result.draft;
      const edit = button("soft", [icon("compose"), node("span", localized("Edit draft"))], () => editDraft(draft));
      $("actions").replaceChildren(edit);
      if (has("draft_send")) {
        const send = button("solid capsule", [icon("sent"), node("span", localized("Send"))], async () => {
          send.disabled = true;
          try {
            const sent = await call("draft_send", {
              account: draft.account, id: draft.id, "sender-account": draft.account,
              review: draft.review, confirm: true, at: soon(), "request-id": crypto.randomUUID(),
            });
            closeReader();
            regret(sent);
            await reload();
          } catch (error) {
            toast(error.message);
            send.disabled = false;
          }
        });
        $("actions").append(send);
      }
    } catch (error) {
      toast(error.message);
    }
  }

  function editDraft(saved) {
    const { message } = saved;
    const asked = (wish) => (message.security || []).some((seal) => seal.startsWith(wish));
    compose({
      to: list(message.to).join(", "), cc: list(message.cc).join(", "), bcc: list(message.bcc).join(", "),
      subject: message.subject, text: message.body, account: saved.account, from: message.from, draft: saved,
      inReplyTo: message.in_reply_to, references: message.references, sign: asked("sign"), encrypt: asked("encrypt"),
      kept: (message.attachments || []).map(({ id, name, size }) => ({ id, name, size })),
    });
  }

  const soon = () => new Date(Date.now() + REGRET * 1000).toISOString();

  /** Offer to take a letter back until it leaves. */
  function regret(sent, restore) {
    // Without the background program this page sends the letter itself.
    const timer = setTimeout(async () => {
      await call("outbox_send", { account: sent.account, id: sent.id }).catch(() => {});
      await reload();
    }, (REGRET + 2) * 1000);
    toast(localized("Message sent."), async () => {
      clearTimeout(timer);
      try {
        const { draft: back } = await call("outbox_cancel", { account: sent.account, id: sent.id });
        closeReader();
        if (restore) {
          restore();
          await call("delete", { account: back.account, id: back.id, confirm: true });
        } else editDraft(back);
      } catch (error) {
        toast(error.message);
      }
      await reload();
    }, REGRET - 1);
  }

  /* Yu AI */

  const lang = language === "zh-CN" ? "zh" : "en";
  const assistants = [
    ["Summarize", "summarize", (m) => ({ body: m.body, subject: m.subject || "", sender: m.from || "", lang }), (result) => {
      const parts = [node("p", result.summary || result.raw || "")];
      for (const items of [result.key_points, result.action_items]) {
        if (!items?.length) continue;
        const points = node("ul");
        points.append(...items.map((item) => node("li", item)));
        parts.push(points);
      }
      return parts;
    }],
    ["Smart reply", "smart_reply", (m) => ({ thread: m.body, subject: m.subject || "", sender: m.from || "", lang }), (result) =>
      Object.values(result.suggestions || {}).filter(Boolean).map((text) => button("soft", [node("span", text)], () => reply(false, text)))],
    ["Triage", "triage", (m) => ({ subject: m.subject || "", sender: m.from || "", snippet: m.snippet || "" }), (result) => {
      const tags = node("div", null, { class: "tags" });
      tags.append(...[result.category, result.priority, ...(result.tags || [])].filter(Boolean).map((tag) => node("span", localized(tag))));
      return [tags, node("p", result.reason || "")];
    }],
    ["Translate to English", "translate", (m) => ({ text: m.body, target: "English" }), (result) => [node("p", result.translation)]],
    ["Translate to Chinese", "translate", (m) => ({ text: m.body, target: "Simplified Chinese" }), (result) => [node("p", result.translation)]],
  ].filter(([, tool]) => has(tool));

  $("ai-menu").replaceChildren(...assistants.map(([label, tool, args, render]) => button("", [node("span", localized(label))], async () => {
    toggleMenu(null);
    const { id } = current;
    $("assistant").hidden = false;
    $("assistant-text").replaceChildren(node("p", localized("Thinking…"), { class: "muted" }));
    let content;
    try {
      content = render(await call(tool, args(current)));
    } catch (error) {
      content = [node("p", error.message)];
    }
    if (current?.id === id) $("assistant-text").replaceChildren(...content);
  })));
  $("ai").hidden = !assistants.length;

  /* Composer */

  function reply(all, text = "") {
    const own = identities().filter((item) => item.account === current.account);
    const isOwn = (address) => own.some((item) => same(item.address, address));
    const sender = parsePerson(current.from);
    // Answering one's own message goes to the people it was sent to.
    const mine = isOwn(sender.address);
    const to = mine ? list(current.to) : [current.reply_to || current.from];
    const known = [...own.map((item) => item.address), ...to.map((person) => parsePerson(person).address)];
    // The answer comes from the address the message was sent to.
    const from = [...list(current.to), ...list(current.cc)].map((person) => parsePerson(person).address).find(isOwn);
    const secret = (current.security || []).includes("encrypted");
    const cc = [];
    for (const person of all ? [...(mine ? [] : list(current.to)), ...list(current.cc)] : []) {
      const { address } = parsePerson(person);
      if (address && !known.some((item) => same(item, address))) {
        known.push(address);
        cc.push(person);
      }
    }
    compose({
      to: to.join(", "), cc: cc.join(", "), text, account: current.account, from, sign: secret, encrypt: secret, replyTo: current.id, quote: `${sender.name}: ${current.snippet || ""}`,
      inReplyTo: current.rfc_message_id, references: `${current.references || ""} ${current.rfc_message_id}`.trim(),
      subject: /^re:/i.test(current.subject || "") ? current.subject : `Re: ${current.subject || ""}`,
    });
  }

  function forward() {
    compose({
      account: current.account, forward: current.id, quote: `${parsePerson(current.from).name}: ${current.snippet || ""}`,
      subject: /^fwd:/i.test(current.subject || "") ? current.subject : `Fwd: ${current.subject || ""}`,
    });
  }

  function showHelper(visible) {
    $("helper").hidden = !visible;
    $("help").setAttribute("aria-expanded", String(visible));
  }

  function showCopies(visible) {
    $("cc-line").hidden = $("bcc-line").hidden = !visible;
    $("add-cc").hidden = visible;
  }

  /** The addresses the owner sends from. An alias is named, the account's own address is not. */
  const identities = () => accounts.filter((item) => item.id !== EVERY && item.can_send !== false).flatMap((item) => [
    { account: item.id, address: item.email, alias: "" },
    ...(item.aliases || []).map((alias) => ({ account: item.id, address: parsePerson(alias).address, alias })),
  ]);

  const chosenSender = () => identities()[$("sender").value];

  function signature() {
    const text = accounts.find((item) => item.id === chosenSender()?.account)?.signature;
    return text ? `\n\n-- \n${text}` : "";
  }

  function compose(message = {}) {
    writing = { files: [], kept: [], removed: [], ...message };
    const senders = identities();
    const owner = message.account || (account !== EVERY && account) || accounts.find((item) => item.default)?.id || senders[0]?.account;
    const from = message.from ? parsePerson(message.from).address : "";
    const exact = senders.findIndex((item) => item.account === owner && same(item.address, from));
    $("sender").replaceChildren(...senders.map((item, at) => node("option", item.address, { value: at })));
    $("sender").value = Math.max(exact < 0 ? senders.findIndex((item) => item.account === owner) : exact, 0);
    $("sender-line").hidden = senders.length < 2;
    void loadKeys();
    renderFiles();
    $("to").value = message.to || "";
    $("cc").value = message.cc || "";
    $("bcc").value = message.bcc || "";
    showCopies(Boolean(message.cc || message.bcc));
    $("subject-line").value = message.subject || "";
    writing.signature = message.draft ? "" : message.signature ?? signature();
    $("text").value = `${message.text || ""}${message.signature === undefined ? writing.signature : ""}`;
    $("quote").hidden = !message.quote;
    $("quote").firstElementChild.textContent = message.quote || "";
    $("intent").value = "";
    $("composer-error").textContent = "";
    showHelper(false);
    $("composer").showModal();
    if (message.to) {
      $("text").focus();
      $("text").setSelectionRange(0, 0);
    } else {
      $("to").focus();
    }
  }

  const isBlank = () => !writing.files.length && !["to", "cc", "bcc", "subject-line"].some((id) => $(id).value.trim()) && $("text").value.trim() === writing.signature.trim();

  /** Send the letter, now or at a time, or keep it as a draft. */
  async function finish(asDraft, at, shown) {
    const [to, cc, bcc, subject] = ["to", "cc", "bcc", "subject-line"].map((id) => $(id).value.trim().replace(/,$/, ""));
    if (!asDraft && !to && !cc && !bcc) {
      $("composer-error").textContent = localized("Add at least one recipient.");
      return;
    }
    const sender = chosenSender();
    const letter = {
      ...writing, to, cc, bcc, subject, text: $("text").value, account: sender.account, from: sender.alias || sender.address,
    };
    const args = {
      account: sender.account, subject, body: letter.text.trimEnd(), "request-id": crypto.randomUUID(),
      ...(sender.alias && { from: sender.alias }), ...(to && { to }), ...(cc && { cc }), ...((bcc || writing.draft) && { bcc }),
      ...(writing.sign && { sign: true }), ...(writing.encrypt && { encrypt: true }),
      ...(writing.files.length && { attachments: writing.files.map((file) => file.path) }),
    };
    if (writing.replyTo) args["reply-to"] = writing.replyTo;
    else if (writing.forward) args.forward = writing.forward;
    else {
      if (writing.inReplyTo) args["in-reply-to"] = writing.inReplyTo;
      if (writing.references) args.references = writing.references;
    }
    const busy = (value) => { for (const id of ["send", "send-later", "composer-close", "discard"]) $(id).disabled = value; };
    busy(true);
    $("composer-error").textContent = "";
    try {
      if (asDraft || writing.draft) {
        const { draft: saved } = await call("draft_save", {
          ...args, ...(writing.draft && {
            id: writing.draft.id, "source-account": writing.draft.account, "remove-attachments": writing.removed,
          }),
        });
        Object.assign(writing, { draft: saved, files: [], removed: [] });
        delete writing.replyTo;
        delete writing.forward;
        closeReader();
        if (asDraft) toast(localized("Draft saved."));
        else {
          sent(await call("draft_send", {
            account: saved.account, id: saved.id, "sender-account": saved.account,
            review: saved.review, confirm: true, at: at || soon(), "request-id": crypto.randomUUID(),
          }), shown);
        }
      } else sent(await call("send", { ...args, at: at || soon() }), shown, () => compose(letter));
      $("composer").close();
      await reload();
    } catch (error) {
      $("composer-error").textContent = error.message;
    } finally {
      busy(false);
      $("send").disabled = !has("send");
    }
  }

  function sent(letter, shown, restore) {
    if (shown) toast(localized("It will be sent at {time}.", { time: shown }));
    else regret(letter, restore);
  }

  /* Files */

  const sizeOf = (bytes) => (bytes < 1024 ? `${bytes} B` : bytes < 1048576 ? `${Math.floor(bytes / 1024)} KB` : `${(bytes / 1048576).toFixed(1)} MB`);

  function renderFiles() {
    const chip = (file, remove) => {
      const element = node("span", null, { class: "chip" });
      const close = button("ghost square tiny", [icon("close")], () => { remove(); renderFiles(); });
      close.setAttribute("aria-label", localized("Remove"));
      element.append(icon("clip"), node("span", file.name), node("small", file.path || file.id ? sizeOf(file.size) : "…"), close);
      return element;
    };
    $("attached").replaceChildren(
      ...writing.kept.map((file) => chip(file, () => { writing.kept = writing.kept.filter((item) => item !== file); writing.removed.push(file.id); })),
      ...writing.files.map((file) => chip(file, () => { writing.files = writing.files.filter((item) => item !== file); })),
    );
  }

  /** Bring files to the computer in pieces that fit a tool call. */
  async function attach(files) {
    const letter = writing;
    $("send").disabled = $("send-later").disabled = true;
    try {
      for (const source of files) {
        const file = { name: source.name || localized("Picture"), size: source.size };
        letter.files.push(file);
        renderFiles();
        const PIECE = 45000;
        const bytes = new Uint8Array(await source.arrayBuffer());
        try {
          let path;
          for (let at = 0; at === 0 || at < bytes.length; at += 14 * PIECE) {
            const data = [];
            for (let start = at; start < Math.min(at + 14 * PIECE, bytes.length); start += PIECE) {
              data.push(btoa(Array.from(bytes.subarray(start, start + PIECE), (byte) => String.fromCharCode(byte)).join("")));
            }
            ({ path } = await call("upload", { name: file.name, data, ...(path && { path }) }));
          }
          file.path = path;
        } catch (error) {
          letter.files = letter.files.filter((item) => item !== file);
          throw error;
        }
      }
    } catch (error) {
      $("composer-error").textContent = error.message;
    } finally {
      $("send").disabled = !has("send");
      $("send-later").disabled = false;
      if (writing === letter) renderFiles();
    }
  }

  /* PGP */

  async function loadKeys() {
    if (has("pgp_keys")) keys = rows(await call("pgp_keys").catch(() => ({})), ["keys"]);
    renderSecurity();
  }

  function renderSecurity() {
    const address = chosenSender()?.address.toLowerCase();
    const able = keys.some((key) => key.own && key.addresses.includes(address));
    for (const wish of ["sign", "encrypt"]) {
      $(wish).hidden = !able && !writing?.[wish];
      $(wish).setAttribute("aria-pressed", String(Boolean(writing?.[wish])));
    }
  }

  /** Close the composer; what the owner wrote stays as a draft. */
  function closeComposer() {
    if (isBlank() || !has("draft_save")) $("composer").close();
    else void finish(true);
  }

  async function discard() {
    const { draft: saved } = writing;
    $("composer").close();
    if (!saved || !has("delete")) return;
    closeReader();
    await call("delete", { account: saved.account, id: saved.id, confirm: true }).catch((error) => toast(error.message));
    await reload();
  }

  async function write() {
    const intent = $("intent").value.trim();
    if (!intent || $("write").disabled) return;
    $("write").disabled = true;
    $("composer-error").textContent = "";
    try {
      const result = await call("smart_compose", {
        intent, lang, style: $("tone").querySelector('[aria-pressed="true"]').dataset.tone,
        subject: $("subject-line").value.trim(), recipient: $("to").value.trim(), draft: $("text").value,
      });
      if (result.body) $("text").value = `${result.body}${writing.signature}`;
      if (result.subject && !$("subject-line").value.trim()) $("subject-line").value = result.subject;
    } catch (error) {
      $("composer-error").textContent = error.message;
    } finally {
      $("write").disabled = false;
    }
  }

  /* Accounts */

  function serviceOf(address) {
    const domain = address.trim().match(/^[^\s@]+@([^\s@]+\.[^\s@.]{2,})$/)?.[1].toLowerCase();
    if (!domain) return null;
    const app = localized("App password");
    const code = localized("Authorization code");
    const known = [
      [["gmail.com", "googlemail.com"], "google", app, "imap.gmail.com:993", "smtp.gmail.com:587"],
      [["outlook.com", "hotmail.com", "live.com", "msn.com"], "outlook"],
      [["icloud.com", "me.com", "mac.com"], "icloud", app, "imap.mail.me.com:993", "smtp.mail.me.com:587"],
      [["qq.com", "vip.qq.com", "foxmail.com"], "qq", code, "imap.qq.com:993", "smtp.qq.com:465"],
      [["163.com", "126.com", "yeah.net", "vip.163.com", "vip.126.com"], "netease", code, `imap.${domain}:993`, `smtp.${domain}:465`],
    ].find(([domains]) => domains.includes(domain));
    const [, brand, secret, imap, smtp] = known || [null, "imap", localized("Password"), `imap.${domain}:993`, `smtp.${domain}:465`];
    return { domain, brand, secret, imap, smtp };
  }

  function resetAccountForm() {
    $("account-form").reset();
    renderService();
  }

  function renderService() {
    const service = serviceOf($("address").value);
    const image = `brands/${service?.brand || "mail"}.svg`;
    if ($("service").getAttribute("src") !== image) $("service").src = image;
    $("details").hidden = $("servers").hidden = true;
    $("connect").textContent = localized("Continue");
    // Microsoft accepts only its own sign-in page, which this sandboxed page cannot open.
    const elsewhere = service?.brand === "outlook";
    $("connect").disabled = !service || elsewhere;
    $("account-error").classList.toggle("muted", elsewhere);
    $("account-error").textContent = elsewhere ? localized("Sign in to Outlook from the Email app on your desktop.") : "";
  }

  async function connect() {
    const service = serviceOf($("address").value);
    if (!service || $("connect").disabled) return;
    if ($("details").hidden) {
      $("secret").placeholder = service.secret;
      $("secret").setAttribute("aria-label", service.secret);
      $("imap").value = service.imap;
      $("smtp").value = service.smtp;
      $("servers").hidden = service.brand !== "imap";
      $("details").hidden = false;
      $("connect").textContent = localized("Connect");
      $("secret").focus();
      return;
    }
    if (!$("secret").value) {
      $("secret").focus();
      return;
    }
    const email = $("address").value.trim();
    $("connect").disabled = true;
    $("connect").textContent = localized("Connecting…");
    $("account-error").textContent = "";
    try {
      const result = await call("accounts", {
        email, username: email, backend: "imap", password: $("secret").value,
        "imap-endpoint": $("imap").value.trim(), "smtp-endpoint": $("smtp").value.trim(),
        ...($("name").value.trim() && { name: $("name").value.trim() }),
      });
      const id = result.account?.id;
      if (id && has("sync")) await call("sync", { account: id }).catch((error) => toast(error.message));
      if ($("account-dialog").open) $("account-dialog").close();
      resetAccountForm();
      await loadAccounts(id);
    } catch (error) {
      $("account-error").textContent = error.message;
      $("connect").textContent = localized("Connect");
    } finally {
      $("connect").disabled = false;
    }
  }

  function editAccount(item) {
    toggleMenu(null);
    avatar(item.name || item.email, item.email, $("settings-avatar"));
    $("settings-address").textContent = item.email;
    $("settings-name").value = item.name;
    $("settings-signature").value = item.signature || "";
    const fail = (error) => { $("settings-error").textContent = error.message; };
    /** Run a tool for the account and pass its result on, or show why it failed. */
    const store = async (tool, args, done) => {
      $("settings-error").textContent = "";
      try {
        await done(await call(tool, { account: item.id, ...args }));
      } catch (error) {
        fail(error);
      }
    };
    const entry = (text, remove, ...tools) => {
      const line = node("div", null, { class: "settings-line" });
      const close = button("ghost square tiny", [icon("close")], remove);
      close.setAttribute("aria-label", localized("Remove"));
      line.append(node("span", text), ...tools, close);
      return line;
    };
    const show = (page) => {
      for (const tab of $("settings-tabs").children) {
        tab.setAttribute("aria-pressed", String(tab.dataset.page === page));
        $(`page-${tab.dataset.page}`).hidden = tab.dataset.page !== page;
      }
      $("settings-error").textContent = "";
    };
    for (const tab of $("settings-tabs").children) tab.onclick = () => show(tab.dataset.page);
    $("settings-tabs").hidden = !has("rules") || !has("pgp_keys");

    const aliases = [...(item.aliases || [])];
    const renderAliases = () => $("aliases").replaceChildren(...aliases.map((alias, at) => entry(alias, () => { aliases.splice(at, 1); renderAliases(); })));
    const takeAlias = () => {
      const alias = $("alias").value.trim();
      if (!alias.includes("@")) return;
      aliases.push(alias);
      $("alias").value = "";
      renderAliases();
    };
    $("alias").value = "";
    $("alias").onkeydown = (event) => {
      if (event.key !== "Enter" || event.isComposing) return;
      event.preventDefault();
      takeAlias();
    };
    renderAliases();

    const removal = $("remove-account");
    removal.textContent = localized("Remove account");
    removal.hidden = !has("account_remove");
    let sure = false;
    const leave = (preferred) => async () => {
      $("settings-dialog").close();
      await loadAccounts(preferred);
    };
    removal.onclick = () => {
      if (sure) return void store("account_remove", { confirm: true }, leave());
      sure = true;
      removal.textContent = localized("Remove it and its mail from this computer");
    };
    $("settings-form").onsubmit = (event) => {
      event.preventDefault();
      takeAlias();
      void store("account_update", {
        name: $("settings-name").value.trim(), signature: $("settings-signature").value, ...(takes("account_update", "aliases") && { aliases }),
      }, leave(account));
    };

    /* Rules */
    let own = [];
    const place = (id) => { const found = own.find((target) => target.id === id); return found ? folderName(found) : id; };
    const renderRules = (result) => {
      const found = rows(result, ["rules"]);
      $("rules").hidden = !found.length;
      $("rules").replaceChildren(...found.map((rule) => {
        const what = [rule.sender, rule.recipient, rule.subject].filter(Boolean).join(" · ");
        const then = [rule.folder && place(rule.folder), rule.mark_read && localized("Mark as read"), rule.star && localized("Star")].filter(Boolean).join(" · ");
        return entry(`${what} → ${then}`, () => store("rule_remove", { rule: rule.id }, renderRules));
      }));
    };
    const loadRules = () => store("rules", {}, renderRules);
    const wishes = ["rule-read", "rule-star"];
    const resetRule = () => {
      for (const id of ["rule-sender", "rule-subject", "rule-recipient", "rule-folder"]) $(id).value = "";
      for (const id of wishes) $(id).setAttribute("aria-pressed", "false");
    };
    for (const id of wishes) $(id).onclick = () => $(id).setAttribute("aria-pressed", String($(id).getAttribute("aria-pressed") !== "true"));
    const wish = (id) => $(id).getAttribute("aria-pressed") === "true";
    $("add-rule").onclick = () => store("rule_add", {
      sender: $("rule-sender").value.trim(), subject: $("rule-subject").value.trim(), recipient: $("rule-recipient").value.trim(),
      folder: $("rule-folder").value, "mark-read": wish("rule-read"), star: wish("rule-star"),
    }, async () => {
      resetRule();
      await loadRules();
      await reload();
    });
    if (has("rules")) {
      void store("folders", {}, async (result) => {
        own = rows(result, ["folders"]);
        const open = own.filter((target) => !["INBOX", "Drafts", "Sent", "Outbox", "Snoozed"].includes(target.id));
        $("rule-folder").replaceChildren(node("option", localized("Move to"), { value: "" }), ...open.map((target) => node("option", folderName(target), { value: target.id })));
        resetRule();
        await loadRules();
      });
    }

    /* Keys */
    const renderKeys = (result) => {
      keys = rows(result, ["keys"]);
      $("keys").hidden = !keys.length;
      $("keys").replaceChildren(...keys.map((key) => {
        const save = button("ghost square tiny", [icon("download")], () => command(app, "pgp_export", { fingerprint: key.fingerprint }, (saved) => toast(localized("Saved to {path}", { path: saved.path })), {
          title: localized("Save public key"), description: "", submitLabel: localized("Save"),
          fields: { fingerprint: { hidden: true }, output: { label: localized("Path"), type: "text", placeholder: `/tmp/${key.addresses[0] || "key"}.asc` } },
        }));
        save.setAttribute("aria-label", localized("Save public key"));
        const line = entry(key.addresses[0] || key.user, () => {
          if (line.dataset.sure) return void onlyKeys("pgp_remove", { fingerprint: key.fingerprint, confirm: true });
          line.dataset.sure = "yes";
          line.lastElementChild.replaceChildren(node("span", localized("Delete key"), { class: "problem" }));
        }, ...(key.own ? [save] : []));
        line.prepend(icon(key.own ? "key" : "lock"));
        return line;
      }));
      $("create-key").hidden = keys.some((key) => key.own && key.addresses.includes(item.email.toLowerCase()));
      $("create-key").disabled = false;
      $("key-password").hidden = true;
      $("key-password").value = "";
    };
    const onlyKeys = async (tool, args = {}) => {
      $("settings-error").textContent = "";
      try {
        renderKeys(await call(tool, args));
      } catch (error) {
        $("create-key").disabled = false;
        fail(error);
      }
    };
    $("create-key").onclick = () => {
      $("create-key").disabled = true;
      void onlyKeys("pgp_create", { account: item.id });
    };
    let keyFile = null;
    const importKey = async () => {
      const bytes = new Uint8Array(await keyFile.arrayBuffer());
      const text = Array.from(bytes, (byte) => String.fromCharCode(byte)).join("");
      if (text.includes("PRIVATE KEY BLOCK") && $("key-password").hidden) {
        $("key-password").hidden = false;
        $("key-password").focus();
        return;
      }
      const data = (btoa(text).match(/.{1,60000}/g) || []);
      try {
        const { path } = await call("upload", { name: keyFile.name, data });
        await onlyKeys("pgp_import", { path, password: $("key-password").value });
        if ($("key-password").hidden) keyFile = null;
      } catch (error) {
        fail(error);
      }
    };
    $("key-file").onchange = () => {
      [keyFile] = $("key-file").files;
      $("key-file").value = "";
      $("key-password").hidden = true;
      if (keyFile) void importKey();
    };
    $("import-key").onclick = () => (keyFile && !$("key-password").hidden ? void importKey() : $("key-file").click());
    $("key-password").onkeydown = (event) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      void importKey();
    };
    if (has("pgp_keys")) void onlyKeys("pgp_keys");

    show("general");
    $("settings-error").textContent = "";
    $("settings-dialog").showModal();
  }

  function renderAccount() {
    const active = accounts.find((item) => item.id === account);
    $("account").replaceChildren(accountAvatar(active), node("span", active.name || active.email), icon("down"));
    $("account-menu").replaceChildren(
      ...accounts.map((item) => {
        const line = node("div", null, { class: "entry" });
        line.append(button("", [
          accountAvatar(item), node("span", item.id === EVERY ? item.name : item.email || item.name),
          ...(item.id === account ? [icon("check", "check")] : []),
        ], () => { toggleMenu(null); void openAccount(item.id); }));
        if (item.id !== EVERY && has("account_update")) {
          const settings = button("ghost square", [icon("settings")], () => editAccount(item));
          settings.title = localized("Account settings");
          settings.setAttribute("aria-label", settings.title);
          line.append(settings);
        }
        return line;
      }),
      node("hr"),
      button("", [icon("plus"), node("span", localized("Add account"))], () => {
        toggleMenu(null);
        resetAccountForm();
        $("account-dialog").append($("account-form"));
        $("account-dialog").showModal();
        $("address").focus();
      }),
    );
  }

  async function openAccount(id) {
    account = id;
    folders = [];
    renderAccount();
    try {
      await loadFolders();
    } catch (error) {
      toast(error.message);
    }
    await openFolder(folders.find((item) => folderKind(item) === "inbox")?.id || folder);
  }

  async function loadAccounts(preferred) {
    let found;
    try {
      found = rows(await call("accounts"), ["accounts"]);
    } catch (error) {
      toast(error.message);
      return;
    }
    // The built-in placeholder mailbox is not an account the owner added.
    found = found.filter((item) => item.email !== "local@yuos.local");
    $("welcome").hidden = Boolean(found.length);
    $("mail").hidden = !found.length;
    if (!found.length) {
      resetAccountForm();
      $("welcome").append($("account-form"));
      $("address").focus();
      return;
    }
    accounts = found.length > 1 ? [{ id: EVERY, name: localized("All inboxes") }, ...found] : found;
    await openAccount(accounts.some((item) => item.id === preferred) ? preferred : accounts[0].id);
  }

  /* Wiring */

  $("account").onclick = () => toggleMenu("account");
  $("ai").onclick = () => toggleMenu("ai");
  $("more").onclick = () => toggleMenu("more");
  $("later").onclick = () => snooze([current]);
  $("unsubscribe").onclick = unsubscribe;
  $("empty-folder").onclick = emptyFolder;
  $("folder-more").onclick = () => toggleMenu("folder-more");
  $("unpick").onclick = unpick;
  $("pick-all").onclick = () => {
    for (const message of messages) picked.add(message.id);
    renderPicked();
  };
  $("pick-read").onclick = () => markAll(pickedMessages().some((message) => message.unread) ? "read" : "unread");
  $("pick-star").onclick = () => markAll(pickedMessages().every((message) => message.starred) ? "unstarred" : "starred");
  $("pick-later").onclick = () => snooze(pickedMessages());
  $("pick-archive").onclick = () => relocate(pickedMessages(), "Archive");
  $("pick-move").onclick = () => toggleMenu("pick-move");
  $("pick-delete").onclick = () => discardAll(pickedMessages());
  for (const id of ["later-dialog", "folder-dialog"]) {
    $(id).onclick = ({ target }) => { if (target === $(id)) $(id).close(); };
  }
  $("star").onclick = () => mark(current.starred ? "unstarred" : "starred");
  $("messages").onscroll = ({ target }) => {
    if (target.scrollHeight - target.scrollTop - target.clientHeight < 200) void extendList();
  };
  $("drawer").onclick = () => $("mail").classList.toggle("folders-open");
  $("compose").onclick = () => compose();
  $("compose").disabled = !has("send") && !has("draft_save");
  $("close").onclick = closeReader;
  $("archive").onclick = () => move("Archive");
  $("delete").onclick = remove;
  $("assistant-close").onclick = () => { $("assistant").hidden = true; };
  $("show-images").onclick = () => {
    $("show-images").hidden = true;
    current.images_allowed = true;
    void loadImages(true);
  };
  const [everything, unread] = $("filter").children;
  for (const [element, value] of [[everything, false], [unread, true]]) {
    element.onclick = () => {
      pressed("filter", element);
      unreadOnly = value;
      void restartList();
    };
  }
  let typing = 0;
  $("query").oninput = () => {
    query = $("query").value.trim();
    clearTimeout(typing);
    typing = setTimeout(() => { renderFolders(); void restartList(); }, 200);
  };
  $("query").onkeydown = (event) => {
    if (event.key === "Enter" && !event.isComposing) void searchEverywhere();
  };
  async function sync() {
    $("sync").disabled = $("offline").disabled = true;
    try {
      if (has("sync")) await Promise.all(chosenAccounts().map((item) => call("sync", { account: item.id })));
    } catch (error) {
      $("offline").hidden = false;
      $("offline").title = error.message;
    }
    await Promise.all([loadFolders().catch(() => {}), loadMessages()]);
    $("sync").disabled = $("offline").disabled = false;
  }
  $("sync").onclick = $("offline").onclick = sync;

  $("composer-close").onclick = closeComposer;
  $("discard").onclick = discard;
  $("add-cc").onclick = () => {
    showCopies(true);
    $("cc").focus();
  };
  $("drop-quote").onclick = () => {
    // The reply still belongs to its conversation.
    delete writing.replyTo;
    delete writing.forward;
    $("quote").hidden = true;
  };
  $("sender").onchange = () => {
    renderSecurity();
    if (writing.draft || !$("text").value.endsWith(writing.signature)) return;
    const text = $("text").value.slice(0, $("text").value.length - writing.signature.length);
    writing.signature = signature();
    $("text").value = `${text}${writing.signature}`;
  };
  for (const element of $("tone").children) element.onclick = () => pressed("tone", element);
  $("help").hidden = !has("smart_compose");
  $("help").onclick = () => {
    showHelper($("helper").hidden);
    if (!$("helper").hidden) $("intent").focus();
  };
  $("write").onclick = write;
  $("intent").onkeydown = (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    void write();
  };
  $("send").disabled = !has("send");
  // Only this button sends: Enter in a field must never do so.
  $("send").onclick = () => finish(false);
  $("send-later").hidden = !takes("send", "at");
  $("send-later").onclick = () => chooseTime(localized("Schedule"), (at, shown) => finish(false, at, shown));
  for (const wish of ["sign", "encrypt"]) {
    $(wish).onclick = () => {
      writing[wish] = !writing[wish];
      renderSecurity();
    };
  }
  $("attach").hidden = !has("upload");
  $("attach").onclick = () => $("picker").click();
  $("picker").onchange = () => {
    void attach([...$("picker").files]);
    $("picker").value = "";
  };
  if (has("upload")) {
    $("composer").ondragover = (event) => event.preventDefault();
    $("composer").ondrop = (event) => {
      if (!event.dataTransfer.files.length) return;
      event.preventDefault();
      void attach([...event.dataTransfer.files]);
    };
    $("composer").onpaste = (event) => {
      if (!event.clipboardData.files.length || event.clipboardData.types.includes("text/plain")) return;
      event.preventDefault();
      void attach([...event.clipboardData.files]);
    };
  }
  $("composer").oncancel = (event) => {
    event.preventDefault();
    closeComposer();
  };

  $("address").oninput = renderService;
  $("account-form").onsubmit = (event) => {
    event.preventDefault();
    void connect();
  };
  $("account-close").onclick = () => $("account-dialog").close();
  $("settings-close").onclick = () => $("settings-dialog").close();
  new ResizeObserver(() => YuLetter.fit($("body"))).observe($("page"));

  // Mail also changes in the background and at the Agent's hands.
  setInterval(() => {
    if (document.hidden || !accounts.length || extending || $("sync").disabled || picked.size) return;
    void loadFolders().then(loadMessages).catch(() => {});
  }, 30000);

  void loadAccounts();
});
