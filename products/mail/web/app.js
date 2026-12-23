YuOsApp.ready.then((app) => {
  "use strict";
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  const has = (name) => YuOsApp.tool(app, name);
  const { localized, language: locale } = YuOsApp;

  const accountsSelect = $("#accounts");
  const foldersRoot = $("#folders");
  const messagesRoot = $("#messages");
  const notice = $("#notice");
  const accountItems = new Map();

  let folder = null;
  let folderItems = [];
  let accountState = "loading";
  let selected = null;
  let activeQuery = "";
  let generation = 0;
  let readGeneration = 0;
  let editingDraft = null;

  function svgIcon(name) {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    const use = document.createElementNS(ns, "use");
    svg.setAttribute("class", "icon");
    svg.setAttribute("aria-hidden", "true");
    use.setAttribute("href", `#icon-${name}`);
    svg.append(use);
    return svg;
  }

  function actionBtn(label, iconName, cls = "btn") {
    const button = ui.node("button", null, { type: "button", class: cls });
    if (iconName) button.append(svgIcon(iconName));
    button.append(ui.node("span", label));
    return button;
  }

  function setNotice(text, isError = false) {
    notice.textContent = text || "";
    notice.classList.toggle("error", Boolean(isError));
  }

  function folderDisplayName(entry) {
    if (!entry) return localized("Inbox");
    const uses = entry.special_use || [];
    const names = { inbox: localized("Inbox"), drafts: localized("Drafts"), sent: localized("Sent"), archives: localized("Archive"), trash: localized("Trash") };
    for (const [use, name] of Object.entries(names)) {
      if (uses.includes(use)) return name;
    }
    return entry.name || entry.id;
  }

  function folderIconName(entry) {
    const uses = entry?.special_use || [];
    if (uses.includes("inbox")) return "inbox";
    if (uses.includes("drafts")) return "drafts";
    if (uses.includes("sent")) return "sent";
    if (uses.includes("archives")) return "archive";
    if (uses.includes("trash")) return "trash";
    return "folder";
  }

  function formatRowDate(iso) {
    if (!iso) return "";
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return "";
    const now = new Date();
    const sameDay = date.toDateString() === now.toDateString();
    return sameDay
      ? date.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", hour12: false })
      : date.toLocaleDateString(locale, { month: "short", day: "numeric" });
  }

  function parseSender(raw) {
    const text = (raw || "").trim();
    if (!text) return { name: localized("Unknown sender"), addr: "" };
    const match = text.match(/^(.*?)<([^>]+)>$/);
    if (match) {
      const name = match[1].trim().replace(/^"|"$/g, "");
      return { name: name || match[2].trim(), addr: match[2].trim() };
    }
    return { name: text, addr: text.includes("@") ? text : "" };
  }

  function addresses(value) {
    return Array.isArray(value) ? value.join(", ") : value || "";
  }

  function renderStart() {
    renderFolderButtons();
    $("#folder-title").textContent = activeQuery ? localized("Search results") : folder ? folderDisplayName(folder) : localized("Mailbox");
    renderReaderEmpty();
    if (selected) displayMessage(selected);
  }

  function renderReaderEmpty() {
    const title = { loading: localized("Loading accounts…"), empty: localized("No mail accounts"), unavailable: localized("Couldn’t load mail accounts"), ready: localized("Select a message to read") };
    $("#reader-empty-title").textContent = title[accountState];
    $("#reader-empty-sub").hidden = accountState !== "empty" || !has("accounts");
    $("#reader-empty-sub").textContent = localized("Add an account to see your mail.");
  }

  function resetReader() {
    selected = null;
    ++readGeneration;
    $("#reader-pane").hidden = true;
    $("#reader-empty").hidden = false;
    $("#ai-panel").hidden = true;
    $("#draft-banner").hidden = true;
    messagesRoot.querySelector('[aria-pressed="true"]')?.setAttribute("aria-pressed", "false");
  }

  function renderFolderButtons() {
    const buttons = folderItems.map((entry) => {
      const btn = ui.node("button", null, {
        type: "button",
        class: "f",
        "aria-pressed": String(folder?.id === entry.id && !activeQuery),
      });
      btn.append(svgIcon(folderIconName(entry)), ui.node("span", folderDisplayName(entry)));
      if (entry.unread_count > 0) {
        btn.append(ui.node("span", String(entry.unread_count), { class: "n" }));
      }
      btn.onclick = () => selectFolder(entry);
      return btn;
    });
    foldersRoot.replaceChildren(...buttons);
  }

  async function refreshFoldersQuietly() {
    if (!accountsSelect.value || !has("folders")) return;
    try {
      const result = await YuOsApp.call("folders", { account: accountsSelect.value });
      folderItems = ui.rows(result, ["folders"]);
      if (folder) {
        folder = folderItems.find((item) => item.id === folder.id) || folder;
      }
      renderFolderButtons();
    } catch {
      // Keep existing folder state on background refresh error.
    }
  }

  function renderAiSummary(result) {
    const out = $("#ai-output");
    out.replaceChildren();
    if (result.summary) {
      out.append(ui.node("p", result.summary));
    }
    if (Array.isArray(result.key_points) && result.key_points.length) {
      const ul = ui.node("ul");
      for (const pt of result.key_points) ul.append(ui.node("li", pt));
      out.append(ul);
    }
    if (Array.isArray(result.action_items) && result.action_items.length) {
      const ul = ui.node("ul");
      for (const act of result.action_items) ul.append(ui.node("li", `→ ${act}`));
      out.append(ul);
    }
    if (!out.children.length && result.raw) {
      out.append(ui.node("p", result.raw));
    }
    $("#ai-panel").hidden = false;
  }

  function renderSmartReplies(result) {
    const out = $("#ai-output");
    out.replaceChildren();
    const suggestions = result.suggestions || {};
    const styles = { formal: localized("Formal"), casual: localized("Casual"), short: localized("Short") };
    const wrap = ui.node("div", null, { class: "ai-reply-chips" });
    for (const [styleKey, text] of Object.entries(suggestions)) {
      if (!text) continue;
      const btn = ui.node("button", `${styles[styleKey] || styleKey}: ${text}`, { type: "button", class: "btn subtle" });
      btn.onclick = () => {
        const sender = parseSender(selected?.from);
        openCompose({
          to: sender.addr || selected?.from || "",
          subject: /^re:/i.test(selected?.subject || "") ? selected.subject : `Re: ${selected?.subject || ""}`,
          body: text,
        });
      };
      wrap.append(btn);
    }
    out.append(wrap);
    $("#ai-panel").hidden = false;
  }

  async function moveSelected(targetFolder) {
    if (!selected || !has("move")) return;
    try {
      await YuOsApp.call("move", {
        account: selected.account || accountsSelect.value,
        id: selected.id,
        folder: targetFolder,
        "mark-read": true,
      });
      setNotice(localized("Message moved."));
      resetReader();
      await refreshFoldersQuietly();
      await loadMessages();
    } catch (error) {
      setNotice(error.message, true);
    }
  }

  async function loadDraftBanner(messageVal) {
    const banner = $("#draft-banner");
    const actions = $("#draft-actions");
    banner.hidden = true;
    actions.replaceChildren();
    if (!has("native_draft")) return;
    const req = readGeneration;
    try {
      const res = await YuOsApp.call("native_draft", { id: messageVal.id });
      if (req !== readGeneration || !res.draft) return;
      const draft = res.draft;
      $("#draft-fingerprint").textContent = draft.review;
      const editBtn = actionBtn(localized("Edit draft"), "pen", "btn subtle");
      editBtn.onclick = () => openCompose({
        to: addresses(draft.message.to),
        cc: addresses(draft.message.cc),
        subject: draft.message.subject || "",
        body: draft.message.body || "",
      }, draft);
      actions.append(editBtn);

      if (has("draft_send")) {
        const sendBtn = actionBtn(localized("Confirm & send"), "sent", "btn primary");
        sendBtn.onclick = async () => {
          sendBtn.disabled = true;
          try {
            await YuOsApp.call("draft_send", {
              account: draft.account,
              id: draft.id,
              "sender-account": accountsSelect.value || draft.account,
              review: draft.review,
              confirm: true,
              "request-id": crypto.randomUUID(),
            });
            setNotice(localized("Message sent."));
            resetReader();
            await refreshFoldersQuietly();
            await loadMessages();
          } catch (error) {
            setNotice(error.message, true);
            sendBtn.disabled = false;
          }
        };
        actions.append(sendBtn);
      }
      banner.hidden = false;
    } catch (error) {
      setNotice(error.message, true);
    }
  }

  function displayMessage(value) {
    selected = value;
    $("#reader-empty").hidden = true;
    $("#reader-pane").hidden = false;
    $("#ai-panel").hidden = true;

    const sender = parseSender(value.from);
    $("#subject").textContent = value.subject || localized("(No subject)");
    $("#sender-name").textContent = sender.name;
    const recipLine = addresses(value.to);
    $("#sender-detail").textContent = [sender.addr, recipLine ? `→ ${recipLine}` : ""].filter(Boolean).join(" · ");
    $("#avatar").textContent = (sender.name.match(/[\p{L}\p{N}]/u)?.[0] || "?").toLocaleUpperCase();
    $("#message-date").textContent = value.date ? new Date(value.date).toLocaleString(locale) : "";
    $("#message-body").textContent = value.body || "";

    const actions = $("#message-actions");
    actions.replaceChildren();
    if (!$("#compose-btn").disabled) {
      const replyBtn = actionBtn(localized("Reply"), "reply");
      replyBtn.onclick = () => openCompose({
        to: sender.addr || value.from || "",
        subject: /^re:/i.test(value.subject || "") ? value.subject : `Re: ${value.subject || ""}`,
        body: `\n\n--- ${sender.name} ---\n${value.body || ""}`,
      });
      const fwdBtn = actionBtn(localized("Forward"), "fwd");
      fwdBtn.onclick = () => openCompose({
        to: "",
        subject: /^fwd:/i.test(value.subject || "") ? value.subject : `Fwd: ${value.subject || ""}`,
        body: `\n\n--- ${localized("Forwarded")} ---\n${value.body || ""}`,
      });
      actions.append(replyBtn, fwdBtn);
    }

    if (has("move")) {
      if (value.folder !== "Archive") {
        const archBtn = actionBtn(localized("Archive"), "archive");
        archBtn.onclick = () => { void moveSelected("Archive"); };
        actions.append(archBtn);
      }
      if (value.folder !== "Trash") {
        const delBtn = actionBtn(localized("Delete"), "trash");
        delBtn.onclick = () => { void moveSelected("Trash"); };
        actions.append(delBtn);
      }
    }

    if (has("summarize") && value.body) {
      const sumBtn = actionBtn(localized("Summary"), "ai");
      sumBtn.onclick = async () => {
        sumBtn.disabled = true;
        try {
          const res = await YuOsApp.call("summarize", {
            body: value.body,
            subject: value.subject || "",
            sender: value.from || "",
            lang: locale === "zh-CN" ? "zh" : "en",
          });
          renderAiSummary(res);
        } catch (error) {
          setNotice(error.message, true);
        } finally {
          sumBtn.disabled = false;
        }
      };
      actions.append(sumBtn);
    }

    if (has("smart_reply") && value.body) {
      const srBtn = actionBtn(localized("Smart reply"), "ai");
      srBtn.onclick = async () => {
        srBtn.disabled = true;
        try {
          const res = await YuOsApp.call("smart_reply", {
            thread: value.body,
            subject: value.subject || "",
            sender: value.from || "",
            lang: locale === "zh-CN" ? "zh" : "en",
          });
          renderSmartReplies(res);
        } catch (error) {
          setNotice(error.message, true);
        } finally {
          srBtn.disabled = false;
        }
      };
      actions.append(srBtn);
    }

    const attContainer = $("#attachments");
    attContainer.replaceChildren();
    for (const att of value.attachments || []) {
      const chip = ui.node("div", null, { class: "att" });
      chip.append(svgIcon("clip"), ui.node("span", `${att.name} · ${att.size} ${localized("bytes")}`));
      if (has("attachment_download")) {
        const saveBtn = ui.node("button", localized("Save"), { type: "button", class: "btn subtle" });
        saveBtn.onclick = () => ui.command(app, "attachment_download", {
          account: value.account || accountsSelect.value,
          id: value.id,
          attachment: att.id,
        }, (res) => {
          setNotice(`${res.path} (${res.bytes} ${localized("bytes")})`);
        }, {
          title: `${localized("Save")}: ${att.name}`,
          submitLabel: localized("Save"),
          fields: {
            account: { hidden: true },
            id: { hidden: true },
            attachment: { hidden: true },
            output: { label: localized("Path"), type: "text", placeholder: `/tmp/${att.name}` },
          },
        });
        chip.append(saveBtn);
      }
      attContainer.append(chip);
    }

    const srcFolder = folderItems.find((entry) => entry.id === value.folder);
    if (srcFolder?.special_use?.includes("drafts")) {
      void loadDraftBanner(value);
    } else {
      $("#draft-banner").hidden = true;
    }
  }

  function renderMessageList(result) {
    const items = ui.rows(result, ["messages"]);
    $("#message-count").textContent = items.length ? String(items.length) : "";
    if (!items.length) {
      const empty = activeQuery
        ? localized("No matching messages")
        : folder?.special_use?.includes("inbox")
          ? localized("Inbox is empty")
          : localized("No messages yet");
      messagesRoot.replaceChildren(ui.node("p", empty, { class: "list-empty" }));
      return;
    }
    const nodes = items.map((item) => {
      const sender = parseSender(item.from);
      const row = ui.node("button", null, {
        type: "button",
        class: item.unread ? "row u" : "row",
        "aria-pressed": String(selected?.id === item.id),
      });
      const head = ui.node("div", null, { class: "a" });
      head.append(
        ui.node("span", sender.name, { class: "s" }),
        ui.node("span", formatRowDate(item.date), { class: "d" }),
      );
      const subj = ui.node("div", item.subject || localized("(No subject)"), { class: "t" });
      const prev = ui.node("div", null, { class: "p" });
      prev.append(ui.node("span", item.snippet || "", { class: "p-text" }));
      if (item.has_attachments) prev.append(svgIcon("clip"));
      row.append(head, subj, prev);
      row.onclick = async () => {
        const req = ++readGeneration;
        try {
          const full = await YuOsApp.call("read", {
            account: item.account || accountsSelect.value,
            id: item.id,
          });
          if (req !== readGeneration) return;
          displayMessage(full);
          messagesRoot.querySelector('[aria-pressed="true"]')?.setAttribute("aria-pressed", "false");
          row.setAttribute("aria-pressed", "true");
          if (matchMedia("(max-width: 680px)").matches && document.activeElement === row) $("#reader-pane").focus();
          if (item.unread && has("move")) {
            row.classList.remove("u");
            item.unread = false;
            void YuOsApp.call("move", {
              account: item.account || accountsSelect.value,
              id: item.id,
              folder: item.folder || folder?.id || "INBOX",
              "mark-read": true,
            }).then(() => refreshFoldersQuietly()).catch(() => {});
          }
        } catch (error) {
          if (req === readGeneration) setNotice(error.message, true);
        }
      };
      return row;
    });
    messagesRoot.replaceChildren(...nodes);
  }

  async function loadMessages() {
    const command = activeQuery ? "search" : "list";
    if (!accountsSelect.value || !has(command) || (!activeQuery && !folder)) return;
    const req = ++generation;
    $("#folder-title").textContent = activeQuery ? localized("Search results") : folderDisplayName(folder);
    const args = { account: accountsSelect.value, "max-results": 50 };
    if (folder) args.folder = folder.id;
    if (activeQuery) args.query = activeQuery;
    else if ($("#unread-only").checked) args.unread = true;
    try {
      const result = await YuOsApp.call(command, args);
      if (req !== generation) return;
      renderMessageList(result);
    } catch (error) {
      if (req === generation) setNotice(error.message, true);
    }
  }

  function selectFolder(entry) {
    folder = entry;
    activeQuery = "";
    $("#query").value = "";
    resetReader();
    renderFolderButtons();
    $("#query").disabled = $("#search-btn").disabled = !has("search");
    $("#unread-only").disabled = !has("list");
    $("#sync-btn").disabled = !has("sync") && !has("list");
    void loadMessages();
  }

  async function selectAccount() {
    const req = ++generation;
    resetReader();
    setNotice("");
    folder = null;
    folderItems = [];
    activeQuery = "";
    $("#query").value = "";
    $("#folder-title").textContent = localized("Mailbox");
    $("#message-count").textContent = "";
    $("#query").disabled = $("#search-btn").disabled = $("#unread-only").disabled = $("#sync-btn").disabled = true;
    messagesRoot.replaceChildren();
    renderFolderButtons();
    const acct = accountItems.get(accountsSelect.value);
    $("#compose-btn").disabled = !acct?.can_send || !(has("send") || has("draft_save"));
    if (!acct || !has("folders")) return;
    try {
      const result = await YuOsApp.call("folders", { account: acct.id });
      if (req !== generation) return;
      folderItems = ui.rows(result, ["folders"]);
      const inboxIdx = Math.max(
        folderItems.findIndex((entry) => entry.special_use?.includes("inbox")),
        0,
      );
      if (folderItems.length) selectFolder(folderItems[inboxIdx]);
      else messagesRoot.replaceChildren(ui.node("p", localized("No messages yet"), { class: "list-empty" }));
    } catch (error) {
      if (req === generation) setNotice(error.message, true);
    }
  }

  function openCompose(defaults = {}, draftToReplace = null) {
    editingDraft = draftToReplace;
    $("#compose-to").value = defaults.to || "";
    $("#compose-cc").value = defaults.cc || "";
    $("#cc-row").hidden = !defaults.cc;
    $("#toggle-cc").setAttribute("aria-expanded", String(!$("#cc-row").hidden));
    $("#compose-subject").value = defaults.subject || "";
    $("#compose-body").value = defaults.body || "";
    $("#compose-ai-bar").hidden = true;
    $("#compose-ai-btn").setAttribute("aria-expanded", "false");
    $("#compose-notice").textContent = "";
    $("#compose-notice").classList.remove("error");
    $("#compose-dialog").showModal();
    ($("#compose-to").value ? $("#compose-body") : $("#compose-to")).focus();
  }

  async function submitCompose(asDraft) {
    const noticeEl = $("#compose-notice");
    noticeEl.textContent = "";
    noticeEl.classList.remove("error");
    const to = $("#compose-to").value.trim();
    const cc = $("#compose-cc").value.trim();
    const subject = $("#compose-subject").value.trim();
    const body = $("#compose-body").value;
    if (!to || !subject || !body.trim()) {
      noticeEl.textContent = localized("Please enter a recipient, subject, and message body.");
      noticeEl.classList.add("error");
      return;
    }
    const args = {
      account: accountsSelect.value,
      to,
      subject,
      body,
      "request-id": crypto.randomUUID(),
    };
    if (cc) args.cc = cc;
    if (asDraft && editingDraft) {
      args.id = editingDraft.id;
      args["source-account"] = editingDraft.account;
    }
    const command = asDraft ? "draft_save" : "send";
    const btn = asDraft ? $("#compose-save-draft") : $("#compose-send");
    btn.disabled = true;
    try {
      await YuOsApp.call(command, args);
      $("#compose-dialog").close();
      editingDraft = null;
      setNotice(asDraft ? localized("Draft saved.") : localized("Message sent."));
      await refreshFoldersQuietly();
      await loadMessages();
    } catch (error) {
      noticeEl.textContent = error.message;
      noticeEl.classList.add("error");
    } finally {
      btn.disabled = false;
    }
  }

  async function loadAccounts(preferredId = null) {
    if (!has("accounts")) {
      accountState = "unavailable";
      renderReaderEmpty();
      return;
    }
    try {
      const result = await YuOsApp.call("accounts");
      const list = ui.rows(result, ["accounts"]);
      accountItems.clear();
      for (const item of list) accountItems.set(item.id, item);
      accountsSelect.replaceChildren(
        ...list.map((item) =>
          ui.node("option", item.email ? `${item.name} (${item.email})` : item.name || item.id, {
            value: item.id,
          })
        )
      );
      accountsSelect.disabled = !list.length;
      accountState = list.length ? "ready" : "empty";
      renderReaderEmpty();
      if (preferredId && accountItems.has(preferredId)) {
        accountsSelect.value = preferredId;
      }
      if (list.length) await selectAccount();
    } catch (error) {
      accountState = "unavailable";
      renderReaderEmpty();
      setNotice(error.message, true);
    }
  }

  // Wire top-level controls
  accountsSelect.onchange = () => { void selectAccount(); };
  $("#unread-only").onchange = () => { void loadMessages(); };
  $("#search-btn").onclick = () => {
    activeQuery = $("#query").value.trim();
    if (!activeQuery) {
      selectFolder(folder);
      return;
    }
    renderFolderButtons();
    void loadMessages();
  };
  $("#query").oninput = () => {
    if (activeQuery && !$("#query").value.trim()) selectFolder(folder);
  };
  $("#query").onkeydown = (ev) => {
    if (ev.key === "Enter") {
      ev.preventDefault();
      $("#search-btn").click();
    }
  };

  $("#sync-btn").onclick = async () => {
    if (!accountsSelect.value) return;
    $("#sync-btn").disabled = true;
    try {
      if (has("sync")) {
        await YuOsApp.call("sync", { account: accountsSelect.value });
        setNotice(localized("Inbox synchronized."));
      }
      await refreshFoldersQuietly();
      await loadMessages();
    } catch (error) {
      setNotice(error.message, true);
    } finally {
      $("#sync-btn").disabled = false;
    }
  };

  $("#ai-close").onclick = () => { $("#ai-panel").hidden = true; };

  // Compose dialog wiring
  $("#compose-btn").onclick = () => openCompose();
  $("#compose-close").onclick = () => $("#compose-dialog").close();
  $("#toggle-cc").onclick = () => {
    $("#cc-row").hidden = !$("#cc-row").hidden;
    $("#toggle-cc").setAttribute("aria-expanded", String(!$("#cc-row").hidden));
  };
  $("#compose-save-draft").onclick = () => { void submitCompose(true); };
  $("#compose-form").onsubmit = (ev) => {
    ev.preventDefault();
    void submitCompose(false);
  };
  $("#compose-ai-btn").onclick = () => {
    $("#compose-ai-bar").hidden = !$("#compose-ai-bar").hidden;
    $("#compose-ai-btn").setAttribute("aria-expanded", String(!$("#compose-ai-bar").hidden));
    if (!$("#compose-ai-bar").hidden) $("#compose-ai-intent").focus();
  };
  $("#compose-ai-run").onclick = async () => {
    const intent = $("#compose-ai-intent").value.trim();
    const style = $("#compose-ai-style").value;
    if (!intent) return;
    $("#compose-ai-run").disabled = true;
    try {
      if (has("smart_compose")) {
        const res = await YuOsApp.call("smart_compose", {
          intent,
          subject: $("#compose-subject").value.trim(),
          recipient: $("#compose-to").value.trim(),
          draft: $("#compose-body").value,
          style,
          lang: locale === "zh-CN" ? "zh" : "en",
        });
        if (res.body) $("#compose-body").value = res.body;
        if (res.subject && !$("#compose-subject").value.trim()) {
          $("#compose-subject").value = res.subject;
        }
      } else if (has("draft")) {
        const res = await YuOsApp.call("draft", { context: intent, style });
        if (res.draft) $("#compose-body").value = res.draft;
      }
    } catch (error) {
      $("#compose-notice").textContent = error.message;
      $("#compose-notice").classList.add("error");
    } finally {
      $("#compose-ai-run").disabled = false;
    }
  };

  // Account setup dialog wiring
  $("#add-account-btn").hidden = !has("accounts");
  $("#add-account-btn").onclick = () => {
    $("#account-form").reset();
    $("#acct-server-fields").hidden = true;
    $("#account-notice").textContent = "";
    $("#account-dialog").showModal();
    $("#acct-email").focus();
  };
  $("#acct-backend").onchange = () => {
    $("#acct-server-fields").hidden = $("#acct-backend").value !== "imap";
  };
  $("#account-close").onclick = () => $("#account-dialog").close();
  $("#account-cancel").onclick = () => $("#account-dialog").close();
  $("#account-form").onsubmit = async (ev) => {
    ev.preventDefault();
    const noticeEl = $("#account-notice");
    noticeEl.textContent = "";
    noticeEl.classList.remove("error");
    const args = {
      email: $("#acct-email").value.trim(),
      backend: $("#acct-backend").value,
    };
    if ($("#acct-name").value.trim()) args.name = $("#acct-name").value.trim();
    if (args.backend === "imap") {
      if ($("#acct-imap").value.trim()) args["imap-endpoint"] = $("#acct-imap").value.trim();
      if ($("#acct-smtp").value.trim()) args["smtp-endpoint"] = $("#acct-smtp").value.trim();
      if ($("#acct-user").value.trim()) args.username = $("#acct-user").value.trim();
      if ($("#acct-pass").value) args.password = $("#acct-pass").value;
    }
    $("#account-submit").disabled = true;
    try {
      const res = await YuOsApp.call("accounts", args);
      $("#account-dialog").close();
      setNotice(localized("Account saved."));
      await loadAccounts(res.account?.id || null);
    } catch (error) {
      noticeEl.textContent = error.message;
      noticeEl.classList.add("error");
    } finally {
      $("#account-submit").disabled = false;
    }
  };

  renderStart();
  void loadAccounts();
});
