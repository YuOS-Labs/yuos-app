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
    element.style.cssText = "--tint:#0a84ff24;--tint-ink:#0a84ff;--tint-dark:#0a84ff33;--tint-ink-dark:#0a84ff";
    return element;
  }

  function toast(text, undo) {
    $("toast").firstElementChild.textContent = text;
    $("toast").hidden = !text;
    $("undo").hidden = !undo;
    $("undo").onclick = () => {
      $("toast").hidden = true;
      void undo();
    };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { $("toast").hidden = true; }, 6000);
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
    return daysAgo(date) < 300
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

  const menus = [["account", "account-menu"], ["ai", "ai-menu"], ["more", "more-menu"]];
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
    else closeReader();
  });

  /* Folders */

  function folderKind(item) {
    if (item.id === STARRED) return "star";
    const names = { inbox: "inbox", drafts: "drafts", sent: "sent", archives: "archive", archive: "archive", trash: "trash", junk: "junk", spam: "junk" };
    return names[(item.special_use || []).find((use) => names[use])] || names[item.id.toLowerCase()] || "folder";
  }

  function folderName(item) {
    const names = { inbox: "Inbox", drafts: "Drafts", sent: "Sent", archive: "Archive", trash: "Trash", junk: "Junk" };
    const kind = folderKind(item);
    return names[kind] ? localized(names[kind]) : item.name || item.id;
  }

  const activeFolder = () => folders.find((item) => item.id === folder);
  const ownMail = () => ["drafts", "sent"].includes(folderKind(activeFolder() || { id: folder }));

  function renderFolders() {
    $("folders").replaceChildren(...folders.map((item) => {
      const element = button("", [icon(folderKind(item)), node("span", folderName(item))], () => openFolder(item.id));
      if (item.unread_count > 0) element.append(node("span", item.unread_count));
      element.setAttribute("aria-current", String(item.id === folder && !query));
      return element;
    }));
    const active = activeFolder();
    $("title").textContent = query ? localized("Search") : active ? folderName(active) : "";
    $("count").textContent = !query && active?.unread_count > 0 ? active.unread_count : "";
    $("filter").hidden = Boolean(query);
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
      if (known) known.unread_count += item.unread_count;
      else merged.set(item.id, { ...item });
    }
    folders = [...merged.values()];
    if (takes("list", "starred")) {
      const after = folders.findIndex((item) => item.id === "INBOX") + 1;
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
    limit = PAGE;
    exhausted = extending = everywhere = false;
    return loadMessages();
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
        .sort((a, b) => new Date(b.date) - new Date(a.date)).slice(0, limit);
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
      if (query || folder === STARRED || !takes("sync", "older")) exhausted = true;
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
      const date = new Date(message.date);
      if (period(date) !== group) children.push(node("h3", group = period(date)));
      const other = ownMail() && list(message.to).length ? parsePerson(list(message.to).join(", ")) : parsePerson(message.from);
      const row = button(message.unread ? "row unread" : "row", [
        node("span", null, { class: "dot" }),
        avatar(other.name, other.address || other.name),
        node("span", other.name, { class: "name" }),
        node("span", subjectOf(message), { class: "title" }),
        node("span", message.snippet || "", { class: "snippet" }),
        marks(message),
        node("span", daysAgo(date) <= 1 ? clock(date) : shortDate(date), { class: "date" }),
      ], () => openMessage(message));
      row.dataset.id = message.id;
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
    $("empty").querySelector("span").textContent = query ? localized("No results") : localized("No messages");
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
    const fixed = [STARRED, "Drafts", "Sent", current.folder];
    const targets = has("move") && current.folder !== "Drafts" ? folders.filter((target) => !fixed.includes(target.id)) : [];
    $("more-menu").replaceChildren(
      ...(has("mark") ? [item("unread", localized("Mark as unread"), async () => { const done = mark("unread"); closeReader(); await done; })] : []),
      ...(targets.length ? [node("hr"), node("small", localized("Move to"))] : []),
      ...targets.map((target) => item(folderKind(target), folderName(target), () => move(target.id))),
    );
    $("more").hidden = !$("more-menu").childElementCount;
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
    renderConversation();
    renderInvitation();

    const inline = (message.attachments || []).some((file) => file.inline);
    const web = message.remote_images > 0;
    $("show-images").hidden = !web || message.images_allowed || !has("message_images");
    renderBody({});
    if (inline || (web && message.images_allowed)) void loadImages(web && message.images_allowed);
    $("files").replaceChildren(...(message.attachments || []).filter((file) => !file.inline).map(fileCard));

    const soft = (name, label, run) => button("soft", [icon(name), node("span", localized(label))], run);
    if (folderKind({ id: message.folder }) === "drafts") {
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
    const size = file.size < 1024 ? `${file.size} B` : file.size < 1048576 ? `${Math.floor(file.size / 1024)} KB` : `${(file.size / 1048576).toFixed(1)} MB`;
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

  async function move(target) {
    const { account: owner, id, folder: from } = current;
    try {
      const moved = await call("move", { account: owner, id, folder: target });
      closeReader();
      toast(localized("Message moved."), async () => {
        await call("move", { account: owner, id: moved.id, folder: from }).catch((error) => toast(error.message));
        await reload();
      });
      await reload();
    } catch (error) {
      toast(error.message);
    }
  }

  async function remove() {
    if (!forGood()) return move("Trash");
    const { account: owner, id } = current;
    try {
      await call("delete", { account: owner, id, confirm: true });
      closeReader();
      await reload();
    } catch (error) {
      toast(error.message);
    }
  }

  async function loadDraft() {
    if (!has("native_draft")) return;
    const { id } = current;
    try {
      const result = await call("native_draft", { id });
      if (current?.id !== id || !result.draft) return;
      draft = result.draft;
      const edit = button("soft", [icon("compose"), node("span", localized("Edit draft"))], () => compose({
        to: list(draft.message.to).join(", "), cc: list(draft.message.cc).join(", "), bcc: list(draft.message.bcc).join(", "),
        subject: draft.message.subject, text: draft.message.body, account: draft.account, draft,
        inReplyTo: draft.message.in_reply_to, references: draft.message.references,
      }));
      $("actions").replaceChildren(edit);
      if (has("draft_send")) {
        const send = button("solid capsule", [icon("sent"), node("span", localized("Send"))], async () => {
          send.disabled = true;
          try {
            await call("draft_send", {
              account: draft.account, id: draft.id, "sender-account": draft.account,
              review: draft.review, confirm: true, "request-id": crypto.randomUUID(),
            });
            toast(localized("Message sent."));
            closeReader();
            await Promise.all([loadFolders(), loadMessages()]);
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
    const own = accounts.find((item) => item.id === current.account)?.email || "";
    const sender = parsePerson(current.from);
    // Answering one's own message goes to the people it was sent to.
    const mine = same(sender.address, own);
    const to = mine ? list(current.to) : [current.from];
    const known = [own, ...to.map((person) => parsePerson(person).address)];
    const cc = [];
    for (const person of all ? [...(mine ? [] : list(current.to)), ...list(current.cc)] : []) {
      const { address } = parsePerson(person);
      if (address && !known.some((item) => same(item, address))) {
        known.push(address);
        cc.push(person);
      }
    }
    compose({
      to: to.join(", "), cc: cc.join(", "), text, account: current.account, replyTo: current.id, quote: `${sender.name}: ${current.snippet || ""}`,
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

  function signature() {
    const text = accounts.find((item) => item.id === $("sender").value)?.signature;
    return text ? `\n\n-- \n${text}` : "";
  }

  function compose(message = {}) {
    writing = { ...message };
    const senders = accounts.filter((item) => item.id !== EVERY && item.can_send !== false);
    $("sender").replaceChildren(...senders.map((item) => node("option", item.email || item.name, { value: item.id })));
    $("sender").value = message.account || (account !== EVERY && account) || senders.find((item) => item.default)?.id || senders[0]?.id || "";
    $("sender-line").hidden = senders.length < 2;
    $("to").value = message.to || "";
    $("cc").value = message.cc || "";
    $("bcc").value = message.bcc || "";
    showCopies(Boolean(message.cc || message.bcc));
    $("subject-line").value = message.subject || "";
    writing.signature = message.draft ? "" : signature();
    $("text").value = `${message.text || ""}${writing.signature}`;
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

  const isBlank = () => !["to", "cc", "bcc", "subject-line"].some((id) => $(id).value.trim()) && $("text").value.trim() === writing.signature.trim();

  async function finish(asDraft) {
    const [to, cc, bcc, subject] = ["to", "cc", "bcc", "subject-line"].map((id) => $(id).value.trim().replace(/,$/, ""));
    if (!asDraft && !to && !cc && !bcc) {
      $("composer-error").textContent = localized("Add at least one recipient.");
      return;
    }
    const args = {
      account: $("sender").value, subject, body: $("text").value.trimEnd(), "request-id": crypto.randomUUID(),
      ...(to && { to }), ...(cc && { cc }), ...((bcc || writing.draft) && { bcc }),
    };
    if (writing.replyTo) args["reply-to"] = writing.replyTo;
    else if (writing.forward) args.forward = writing.forward;
    else {
      if (writing.inReplyTo) args["in-reply-to"] = writing.inReplyTo;
      if (writing.references) args.references = writing.references;
    }
    $("send").disabled = $("composer-close").disabled = $("discard").disabled = true;
    $("composer-error").textContent = "";
    try {
      if (asDraft || writing.draft) {
        const { draft: saved } = await call("draft_save", {
          ...args, ...(writing.draft && { id: writing.draft.id, "source-account": writing.draft.account }),
        });
        writing.draft = saved;
        delete writing.replyTo;
        delete writing.forward;
        if (!asDraft) {
          await call("draft_send", {
            account: saved.account, id: saved.id, "sender-account": saved.account,
            review: saved.review, confirm: true, "request-id": crypto.randomUUID(),
          });
        }
        closeReader();
      } else {
        await call("send", args);
      }
      $("composer").close();
      toast(asDraft ? localized("Draft saved.") : localized("Message sent."));
      await reload();
    } catch (error) {
      $("composer-error").textContent = error.message;
    } finally {
      $("send").disabled = !has("send");
      $("composer-close").disabled = $("discard").disabled = false;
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
    $("settings-error").textContent = "";
    const removal = $("remove-account");
    removal.textContent = localized("Remove account");
    removal.hidden = !has("account_remove");
    let sure = false;
    const store = async (tool, args) => {
      try {
        await call(tool, { account: item.id, ...args });
        $("settings-dialog").close();
        await loadAccounts(tool === "account_remove" ? undefined : account);
      } catch (error) {
        $("settings-error").textContent = error.message;
      }
    };
    removal.onclick = () => {
      if (sure) return void store("account_remove", { confirm: true });
      sure = true;
      removal.textContent = localized("Remove it and its mail from this computer");
    };
    $("settings-form").onsubmit = (event) => {
      event.preventDefault();
      void store("account_update", { name: $("settings-name").value.trim(), signature: $("settings-signature").value });
    };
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
    if (document.hidden || !accounts.length || extending || $("sync").disabled) return;
    void loadFolders().then(loadMessages).catch(() => {});
  }, 30000);

  void loadAccounts();
});
