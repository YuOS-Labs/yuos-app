(() => {
  "use strict";
  const $ = (selector) => document.querySelector(selector);
  const node = YuOsUi.node;

  YuOsApp.ready.then((app) => {
    const { localized, language: locale } = YuOsApp;
    const has = (command) => Boolean(YuOsApp.tool(app, command));
    const native = app.id === "yuos-notifications";
    const canCompose = has(native ? "post" : "send");
    const access = { history: !native && has("list"), posted: native && has("post"), dismiss: native && has("close"), diagnostics: true };
    const labels = { history: localized("Source History"), posted: localized("Posted This Session"), dismiss: localized("Dismiss by ID"), diagnostics: localized("Latest Backend Response") };
    const navigation = [...document.querySelectorAll("[data-view]")];
    const durableId = /^notif-[a-fA-F0-9]{32}$/;
    const bareUtc = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d$/;
    const shortTime = new Intl.DateTimeFormat(locale, {
      month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit", hourCycle: "h23", timeZone: "UTC",
    });
    const dialog = $("#confirm");
    const receipts = [];
    let records = [];
    let total = 0;
    let loaded = false;
    let busy = false;
    let closeAttempted = false;
    let unreadOnly = false;
    let inspectorOpen = true;
    let selectedId = null;
    let view;
    let countStatus = "";
    let outcome = "";

    function icon(name, className) {
      const namespace = "http://www.w3.org/2000/svg";
      const svg = document.createElementNS(namespace, "svg");
      const use = document.createElementNS(namespace, "use");
      svg.setAttribute("aria-hidden", "true");
      if (className) svg.setAttribute("class", className);
      use.setAttribute("href", `#i-${name}`);
      svg.append(use);
      return svg;
    }
    function showNotice(text, isError = false, target = $("#notice")) {
      target.textContent = text;
      target.hidden = !text;
      target.classList.toggle("error", isError);
    }
    function update() {
      const inspect = canCompose && view !== "diagnostics" && inspectorOpen;
      $("#inspector").hidden = !inspect;
      $("#inspector-toggle").setAttribute("aria-expanded", String(inspect));
      $(".panels").classList.toggle("full", !inspect);
      $("#refresh").disabled = busy || !access.history;
      $("#limit").disabled = busy || !access.history;
      $("#send-button").disabled = busy || !canCompose;
      $("#review").disabled = busy || !access.dismiss;
      $("#confirm-button").disabled = busy || closeAttempted;
      $("#cancel").disabled = dialog.open && busy;
      for (const button of document.querySelectorAll(".row-action")) button.disabled = busy;
      $("#characters").textContent = native
        ? localized("{headline} / 240 headline · {body} / 4000 body", { headline: [...$("#summary").value].length, body: [...$("#body").value].length })
        : `${[...$("#message").value].length} / 4000`;
    }
    async function perform(command, args, apply, failed, target = $("#notice")) {
      const tool = YuOsApp.tool(app, command);
      if (!tool || busy) return;
      const writeInputs = ["post", "send"].includes(command)
        ? [...$("#send").querySelectorAll("input:not(:disabled), textarea:not(:disabled)")] : [];
      busy = true;
      for (const input of writeInputs) input.disabled = true;
      update();
      showNotice(localized("Working…"), false, target);
      try {
        const result = await YuOsApp.call(tool.name, args);
        YuOsUi.output($("#raw"), result);
        $("#raw").hidden = false;
        $("#raw-empty").hidden = true;
        if (result?.error) throw new Error(String(result.error));
        apply(result);
        showNotice("", false, target);
      } catch (error) {
        showNotice(error.message, true, target);
        if (failed) failed();
      } finally {
        busy = false;
        for (const input of writeInputs) input.disabled = false;
        update();
      }
    }
    function utc(value) {
      if (!value) return localized("Not provided");
      return `${value}${bareUtc.test(value) ? " UTC" : ""}`;
    }
    function historyTime(value) {
      if (!value) return localized("Not provided");
      const parsed = Date.parse(bareUtc.test(value) ? `${value}Z` : value);
      return Number.isFinite(parsed) ? shortTime.format(parsed) : value;
    }
    function renderFooter(visibleCount) {
      let detail = "";
      if (view === "history") {
        detail = `${loaded ? `${localized("{count} match this view", { count: visibleCount })} · ` : ""}${localized("Delivery does not mark notifications as read.")}`;
      }
      $("#outcome").textContent = outcome || detail;
      $("#list-state").textContent = view === "history" ? countStatus : "";
    }
    function renderRecords() {
      $("#history-count").textContent = loaded ? records.length : "";
      $("#posted-count").textContent = access.posted ? receipts.length : "";
      if (view !== "history" && view !== "posted") {
        $("#total").textContent = "";
        renderFooter(0);
        return;
      }
      const posted = view === "posted";
      $("#actions-heading").hidden = !posted || !access.dismiss;
      $("#time-heading").textContent = localized(posted ? "Time" : "Time (UTC)");
      const filter = $("#filter").value.trim().toLowerCase();
      const source = posted ? receipts : records;
      const visible = source.filter((entry) =>
        (posted || !unreadOnly || entry.read === false) &&
        `${entry.id} ${entry.message || entry.summary || ""} ${entry.body || ""}`.toLowerCase().includes(filter));
      $("#total").textContent = posted ? localized("{count} receipts on this page", { count: receipts.length })
        : loaded ? localized("{count} fetched of {total}", { count: records.length, total }) : "";
      const rows = [];
      for (const [index, entry] of visible.entries()) {
        const active = entry.id === selectedId;
        const rawMessage = (posted ? entry.body : entry.message) || "";
        const kind = localized(entry.urgent ? "Urgent notification" : "Notification");
        const [firstLine, ...rest] = rawMessage.trim().split(/\r?\n/);
        const title = posted ? entry.summary : firstLine || kind;
        const subtitle = posted ? rawMessage || localized("No body") : rest.join(" ").trim() || kind;
        const when = posted ? entry.received : utc(entry.timestamp);
        const state = posted ? localized(entry.dismissed ? "Dismissed" : entry.closeRequested ? "Dismissal requested" : "ID returned")
          : localized(entry.read === false ? "Unread" : entry.read === true ? "Read flag set" : "Not reported");
        const row = node("tr", null, { class: active ? "entry selected" : "entry" });
        const main = node("button", null, { type: "button", class: "row-main", "aria-expanded": active, "aria-controls": `details-${index}` });
        const message = node("span");
        message.append(node("b", title), node("small", subtitle));
        main.append(icon(posted ? "inbox" : entry.urgent ? "warn" : "bell", entry.urgent ? "warning" : ""), message);
        const firstCell = node("td");
        firstCell.append(main);
        const status = node("td", null, { title: state });
        if (!posted && entry.read === false) status.append(node("span", null, { class: "dot", "aria-hidden": "true" }));
        status.append(state);
        const idPreview = durableId.test(entry.id) ? `${entry.id.slice(0, 10)}…${entry.id.slice(-4)}` : entry.id;
        row.append(firstCell, node("td", posted ? when : historyTime(entry.timestamp), { title: when }), status,
          node("td", idPreview, { class: "mono", title: entry.id }));
        if (posted && access.dismiss) {
          const cell = node("td");
          if (!entry.dismissed && !entry.closeRequested) {
            const action = node("button", localized("Review dismissal"), { type: "button", class: "row-action" });
            action.onclick = () => openConfirmation(entry.id);
            action.disabled = busy;
            cell.append(action);
          }
          row.append(cell);
        }
        const detailRow = node("tr", null, { id: `details-${index}` });
        detailRow.hidden = !active;
        const cell = node("td", null, { colspan: row.children.length });
        const detail = node("div", null, { class: "entry-details" });
        detail.append(node("b", posted ? title : kind), node("p", rawMessage || localized("No body")),
          node("p", `${when} · ${state}${!posted && entry.state ? ` · ${entry.state}` : ""}`),
          node("p", entry.id, { class: "mono" }));
        const combined = `${entry.summary || ""} ${entry.body || ""} ${entry.message || ""}`.toLowerCase();
        if (entry.urgent || combined.includes("error") || combined.includes("fail")) {
          detail.append(node("a", localized("Report Issue"), {
            class: "button",
            target: "_blank",
            rel: "noopener noreferrer",
            href: `https://github.com/YuOS-Labs/Yu-OS/issues/new?labels=bug&title=${encodeURIComponent("[Bug] " + (entry.summary || entry.message || "Error").slice(0, 80))}&body=${encodeURIComponent("## Details\n```\n" + (entry.body || entry.message || "") + "\n```\n")}`,
          }));
        }
        cell.append(detail);
        detailRow.append(cell);
        main.onclick = () => {
          selectedId = active ? null : entry.id;
          renderRecords();
          document.querySelectorAll(".row-main")[index]?.focus();
        };
        rows.push(row, detailRow);
      }
      YuOsUi.replace($("#rows"), rows);
      $("#empty").hidden = visible.length > 0;
      $("#empty").textContent = localized(source.length ? "No loaded entries match the filters." : posted ? "No post receipts on this page. This entry cannot list service history." : loaded ? "The service returned no records for this source." : "No source history loaded.");
      renderFooter(visible.length);
    }
    function showView(next) {
      if (!access[next]) return;
      if (view !== next) {
        $("#filter").value = "";
        selectedId = null;
      }
      view = next;
      const list = view === "history" || view === "posted";
      for (const button of navigation) {
        if (button.dataset.view === view) button.setAttribute("aria-current", "page");
        else button.removeAttribute("aria-current");
      }
      $("#title").textContent = labels[view];
      $("#history-tools").hidden = view !== "history";
      $("#search").hidden = !list;
      $("#list").hidden = !list;
      $("#dismiss-page").hidden = view !== "dismiss";
      $("#raw-page").hidden = view !== "diagnostics";
      $("#compose").hidden = $("#inspector-toggle").hidden = !canCompose || view === "diagnostics";
      renderRecords();
      update();
    }
    function refresh() {
      if (busy || !access.history) return;
      const limit = $("#limit").valueAsNumber;
      if (!Number.isInteger(limit) || limit < 1 || limit > 100) {
        showNotice(localized("Enter a fetch limit from 1 to 100."), true);
        return;
      }
      countStatus = localized("Loading source history…");
      outcome = "";
      renderRecords();
      void perform("list", { limit }, (value) => {
        if (!Array.isArray(value?.notifications) || !Number.isInteger(value.total) || value.total < 0) {
          throw new Error(localized("The service did not return valid source history."));
        }
        records = value.notifications;
        total = value.total;
        loaded = true;
        countStatus = localized("Refreshed at {time}", { time: new Date().toLocaleTimeString(locale) });
        renderRecords();
      }, () => {
        countStatus = localized(loaded ? "Refresh failed. Showing the last successful results." : "Source history unavailable; this does not mean it is empty.");
        renderRecords();
      });
    }
    function openConfirmation(id) {
      if (busy || !access.dismiss || !durableId.test(id)) return;
      closeAttempted = false;
      $("#confirm-id").value = id;
      $("#cancel").textContent = localized("Cancel");
      showNotice("", false, $("#confirm-notice"));
      dialog.showModal();
      update();
    }
    function validateText(value, field, max, optional, multiline) {
      const invalid = multiline ? /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/ : /[\u0000-\u001f\u007f-\u009f]/;
      if ((!optional && !value.trim()) || [...value].length > max || invalid.test(value)) {
        throw new Error(localized("{field} must be valid plain text of at most {max} characters.", { field, max }));
      }
    }
    function postArguments() {
      const summary = $("#summary").value;
      const body = $("#body").value;
      const sender = $("#sender").value || "Yu OS Agent";
      const expiry = $("#expiry").valueAsNumber;
      validateText(summary, localized("Headline"), 240, false, false);
      validateText(body, localized("Optional body"), 4000, true, true);
      validateText(sender, localized("Display sender (not source identity)"), 128, false, false);
      if (body && !body.trim()) throw new Error(localized("A supplied body must contain non-whitespace text."));
      if (!Number.isInteger(expiry) || expiry < -1 || expiry > 2147483647) throw new Error(localized("Popup timeout must be −1, 0, or a positive signed 32-bit integer."));
      const args = { summary, body, app_name: sender, icon: $("#icon").value, expire_ms: expiry, transient: $("#transient").checked };
      if ($("#dedupe").value) args.dedupe_key = $("#dedupe").value;
      return args;
    }

    $("#scope").textContent = localized(native ? "Native posts and same-source dismissal only. This entry cannot list OS history or acknowledge notifications. Display labels do not change source identity." : "Only OS records produced by notify are listed. Native, other app or task records, and legacy JSON are excluded. This view cannot change read state.");
    $("#compose-title").textContent = $("#send-button span").textContent = localized(native ? "Post Notification" : "Send Notification");
    $("#message-label").hidden = $("#urgent-label").hidden = $("#message").disabled = $("#urgent").disabled = native;
    $("#message").required = !native;
    $("#summary-label").hidden = $("#body-label").hidden = $("#post-options").hidden = !native;
    $("#summary").required = native;
    for (const el of document.querySelectorAll("#summary, #body, #post-options input")) el.disabled = !native;
    for (const button of navigation) {
      const next = button.dataset.view;
      button.disabled = !access[next];
      if (button.disabled) {
        const entry = next === "history" ? "notify" : "yuos-notifications";
        button.title = entry === app.id ? localized("This App entry does not expose this operation.") : localized("Open the {entry} entry to use this view.", { entry });
        button.setAttribute("aria-label", `${labels[next]}. ${button.title}`);
      }
      button.onclick = () => showView(next);
    }
    for (const filterButton of [$("#all"), $("#unread")]) {
      filterButton.onclick = () => {
        unreadOnly = filterButton.id === "unread";
        $("#all").setAttribute("aria-pressed", String(!unreadOnly));
        $("#unread").setAttribute("aria-pressed", String(unreadOnly));
        selectedId = null;
        renderRecords();
      };
    }
    $("#filter").oninput = () => {
      selectedId = null;
      renderRecords();
    };
    $("#refresh").onclick = refresh;
    $("#limit").onkeydown = (event) => { if (event.key === "Enter") refresh(); };
    $("#compose").onclick = () => {
      inspectorOpen = true;
      update();
      $(native ? "#summary" : "#message").focus();
    };
    $("#inspector-toggle").onclick = () => { inspectorOpen = !inspectorOpen; update(); };
    for (const el of document.querySelectorAll("#summary, #body, #message")) el.oninput = update;
    $("#send").onsubmit = (event) => {
      event.preventDefault();
      if (busy || !canCompose || !$("#send").reportValidity()) return;
      let args;
      try {
        if (native) args = postArguments();
        else {
          const message = $("#message").value;
          validateText(message, localized("Message"), 4000, false, true);
          args = { message, urgent: $("#urgent").checked };
        }
      } catch (error) {
        showNotice(error.message, true);
        return;
      }
      outcome = localized("Sending once. If the outcome is unknown, check state before trying again.");
      renderRecords();
      void perform(native ? "post" : "send", args, (value) => {
        if (typeof value?.id !== "string" || !durableId.test(value.id)) throw new Error(localized("No valid durable ID was returned. The send outcome is unconfirmed."));
        $("#receipt").textContent = `${localized("Durable ID")}: ${value.id}${value.timestamp ? `\n${localized("Created")}: ${utc(value.timestamp)}` : ""}`;
        outcome = localized("Durable ID returned.");
        if (native) {
          const duplicate = receipts.findIndex((entry) => entry.id === value.id);
          if (duplicate === -1) {
            receipts.unshift({ id: value.id, summary: args.summary, body: args.body, received: new Date().toLocaleTimeString(locale) });
            receipts.splice(50);
          }
          if ($("#summary").value === args.summary && $("#body").value === args.body) {
            $("#summary").value = $("#body").value = "";
          }
        } else {
          if ($("#message").value === args.message) $("#message").value = "";
          countStatus = localized("Refresh to see the authoritative source state.");
        }
        renderRecords();
      });
    };
    $("#close-form").onsubmit = (event) => {
      event.preventDefault();
      if ($("#close-form").reportValidity()) openConfirmation($("#close-id").value);
    };
    $("#cancel").onclick = () => dialog.close();
    dialog.oncancel = (event) => { if (busy) event.preventDefault(); };
    $("#confirm-form").onsubmit = (event) => {
      event.preventDefault();
      const id = $("#confirm-id").value;
      if (busy || closeAttempted || !access.dismiss || !durableId.test(id)) return;
      closeAttempted = true;
      const entry = receipts.find((receipt) => receipt.id === id);
      if (entry && !entry.dismissed) entry.closeRequested = true;
      outcome = localized("Dismissal requested once. If the outcome is unknown, check state before retrying.");
      renderFooter(0);
      void perform("close", { id }, (value) => {
        if (value?.ok !== true || value.id !== id || value.state !== "dismissed") throw new Error(localized("The service did not confirm dismissal. No read or acknowledgement is inferred."));
        if (entry) { entry.dismissed = true; entry.closeRequested = false; }
        outcome = localized("Dismissal confirmed for {id}. This is not acknowledgement.", { id });
        dialog.close();
        renderRecords();
      }, () => {
        $("#cancel").textContent = localized("Close");
        renderRecords();
      }, $("#confirm-notice"));
    };

    showView(access.history ? "history" : access.posted ? "posted" : access.dismiss ? "dismiss" : "diagnostics");
    $("#connecting").hidden = true;
    $("#workspace").hidden = false;
    if (access.history) refresh();
  });
})();
