YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const $ = (id) => document.getElementById(id);
  const platform = {
    "gateway-discord": { name: "Discord", recipient: localized("Channel ID"), argument: "channel_id", repeatable: true, credential: "discord_bot_token" },
    "gateway-telegram": { name: "Telegram", recipient: localized("Chat ID"), argument: "chat_id", repeatable: true, limit: 4096, credential: "telegram_bot_token" },
    "gateway-slack": { name: "Slack", recipient: localized("Channel ID"), argument: "channel_id", limit: 4000, credential: "slack_bot_token" },
    "gateway-whatsapp": { name: "WhatsApp", recipient: localized("Recipient phone number (E.164)"), argument: "recipient_phone", limit: 4096, credential: localized("whatsapp_access_token and whatsapp_phone_number_id") },
  }[app.id];
  let busy = false;
  let reviewing = false;
  ui.showApp(app);
  if (!platform) { ui.replace($("workspace"), [ui.node("p", localized("This identity has no supported messaging channel."), { class: "empty" })]); return; }
  $("title").textContent = localized("{name} Channel", { name: platform.name });
  $("recipient-label").firstChild.textContent = platform.recipient;
  $("recipient").placeholder = app.id === "gateway-whatsapp" ? "+15551234567" : app.id === "gateway-telegram" ? localized("Exact chat ID or supported chat name") : localized("Exact provider channel ID");
  $("credential-note").textContent = localized("Outbound credentials: {credential}, through this App's existing OS configuration and environment precedence. This page never edits or stores tokens.", { credential: platform.credential });
  $("send-note").textContent = platform.limit ? localized("Messages are limited here to {limit} characters to avoid adapter truncation.", { limit: platform.limit }) : localized("Discord splits long text into multiple remote messages and disables mentions. A partial submission must not be resent automatically.");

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
    $("result-title").textContent = title;
    ui.replace($("result"), [detail(value)]);
  }
  async function request(control, command, args, done, notice = $("notice")) {
    if (busy) return;
    busy = true;
    try {
      await ui.run(control, async () => {
        const tool = YuOsApp.tool(app, command);
        if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
        const value = await YuOsApp.call(tool.name, args);
        if (value && value.ok === false) throw new Error(value.error || localized("The channel service refused the request."));
        return value;
      }, done, notice);
    } finally { busy = false; }
  }
  function review(command, args, title, explanation, summary = args) {
    if (busy || reviewing) return;
    reviewing = true;
    const dialog = ui.node("dialog"); const form = ui.node("form");
    const check = ui.node("input", null, { type: "checkbox", required: "" });
    const label = ui.node("label", localized("I confirm this action using only this channel App's authority.")); label.append(check);
    const notice = ui.node("p", "", { class: "notice", role: "status", "aria-live": "polite" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const execute = ui.node("button", title, { type: "submit", class: "primary" });
    const actions = ui.node("div", null, { class: "toolbar" }); actions.append(cancel, execute);
    form.append(ui.node("p", explanation), detail(summary), label, notice, actions);
    form.onsubmit = async (event) => {
      event.preventDefault();
      if (!check.checked || busy) return;
      cancel.disabled = true;
      const callArgs = command === "reply" ? { ...args, confirm: true } : args;
      await request(execute, command, callArgs, (value) => {
        evidence(title, value);
        if (command === "start" || command === "stop") $("receiver-state").textContent = localized("Refresh to confirm");
        $("notice").textContent = command === "send" || command === "reply" ?
          localized("Provider submission evidence is not delivery confirmation. No automatic resend was made.") :
          localized("Request returned. Refresh channel status to inspect the current OS state.");
        dialog.close();
      }, notice);
      cancel.disabled = false; check.checked = false;
      if (dialog.open) notice.append(ui.node("span", localized(" The outcome may be unknown. Inspect OS/provider evidence before retrying; messages are never automatically resent.")));
    };
    cancel.onclick = () => dialog.close();
    dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
    dialog.addEventListener("close", () => { reviewing = false; dialog.remove(); });
    dialog.append(ui.node("h2", title), form); document.body.append(dialog); dialog.showModal();
  }
  $("status").onclick = (event) => void request(event.currentTarget, "status", {}, (value) => {
    const reported = value && typeof value.running === "boolean";
    const running = reported ? value.running ? localized("Receiver reported running.") : localized("Receiver reported not running.") : localized("Receiver running state was not reported.");
    $("receiver-state").textContent = reported ? value.running ? localized("Running") : localized("Not running") : localized("State not reported");
    $("next-step").textContent = !reported ? localized("Next: inspect the status details below; this page does not infer receiver state.") :
      value.running ? localized("Next: reply to verified inbound events below, or stop the receiver to end new admission.") :
        localized("Next: confirm the OS channel binding (see setup prerequisites), then start the receiver. New outbound messages do not need it.");
    ui.replace($("state"), [ui.node("p", running), detail(value)]);
  });
  $("start").onclick = () => review("start", {}, localized("Start {name} receiver", { name: platform.name }), localized("The OS must already have an authenticated provider/account/sender binding to an existing Activity trigger. Starting cannot create a trigger or grant Agent authority. Initial polling establishes an inert baseline, not backlog replay."));
  $("stop").onclick = () => review("stop", {}, localized("Stop {name} receiver", { name: platform.name }), localized("Stop new inbound admission for this configured channel. Already-published events, Jobs and provider submissions are not cancelled or rolled back."));
  $("send-form").onsubmit = (event) => {
    event.preventDefault();
    try {
      let recipient = $("recipient").value.trim();
      const text = $("text").value;
      if (!recipient || /[\u0000-\u001f]/.test(recipient)) throw new Error(localized("Enter an exact provider recipient."));
      if (!text.trim()) throw new Error(localized("Enter message text."));
      if (app.id === "gateway-discord" && !/^[0-9]{1,20}$/.test(recipient)) throw new Error(localized("Discord channel ID must be a 1-20 digit snowflake."));
      if (platform.limit && Array.from(text).length > platform.limit) throw new Error(localized("Keep the message within {limit} characters to avoid truncation.", { limit: platform.limit }));
      if (app.id === "gateway-whatsapp") {
        if (!/^\+?[0-9\s()-]+$/.test(recipient)) throw new Error(localized("Direct WhatsApp send needs a phone number. Opaque BSUID recipients belong only to verified receipt-bound replies."));
        recipient = recipient.replace(/[^0-9]/g, "");
        if (!recipient) throw new Error(localized("Recipient phone must contain digits."));
      }
      const args = { [platform.argument]: recipient, text: platform.repeatable ? [text] : text };
      review("send", args, localized("Send {name} message once", { name: platform.name }), localized("This is a new outbound provider submission to the exact recipient, independent of receiver admission. It is not a response to an inbound event."), { recipient, message: text });
    } catch (error) { $("notice").textContent = error.message; }
  };
  $("reply-form").onsubmit = (event) => {
    event.preventDefault();
    try {
      const eventId = $("event-id").value.trim();
      const text = $("reply-text").value;
      if (!eventId || /[\u0000-\u001f]/.test(eventId)) throw new Error(localized("Paste a verified event ID from the OS channel evidence."));
      if (!text.trim()) throw new Error(localized("Enter reply text."));
      review("reply", { event_id: eventId, text: [text] }, localized("Reply through {name} receipt", { name: platform.name }), localized("The OS resolves the original owner/account/recipient/thread, binding and reply window. No recipient override is sent. An uncertain reply is held, never automatically resubmitted."), { verified_event_id: eventId, message: text, recipient: localized("Resolved only by the OS receipt; opaque WhatsApp identifiers stay unchanged") });
    } catch (error) { $("notice").textContent = error.message; }
  };
  for (const [inputId, countId] of [["text", "send-count"], ["reply-text", "reply-count"]]) {
    $(inputId).oninput = () => { $(countId).textContent = localized("{count} characters. Editing does not send anything.", { count: Array.from($(inputId).value).length }); };
  }
  $("discord-prefs").hidden = app.id !== "gateway-discord";
  if (app.id === "gateway-discord") {
    $("discord-prefs-form").onsubmit = (event) => {
      event.preventDefault();
      try {
        function ids(id, required) {
          const values = $(id).value.split(",").map((value) => value.trim()).filter(Boolean);
          if (required && !values.length || values.some((value) => !/^[0-9]{1,20}$/.test(value))) throw new Error(localized("Preference lists require exact comma-separated Discord IDs; at least one user is required."));
          return values.join(",");
        }
        const settings = [`allowed_users=${ids("discord-users", true)}`];
        const guilds = ids("discord-guilds", false); const channels = ids("discord-channels", false);
        if (guilds) settings.push(`allowed_guilds=${guilds}`);
        if (channels) settings.push(`allowed_channels=${channels}`);
        const rpm = Number($("discord-rpm").value);
        if (!Number.isInteger(rpm) || rpm < 1 || rpm > 60) throw new Error(localized("Requests per minute must be 1-60."));
        settings.push(`require_mention=${$("discord-mention").value}`, `requests_per_minute=${rpm}`);
        review("configure", { settings }, localized("Save Discord preferences"), localized("These are App-local, non-authoritative preferences, not current Root admission settings. They do not configure, start or authorize ingress. Blank optional lists are left unchanged."), { preference_updates: settings });
      } catch (error) { $("notice").textContent = error.message; }
    };
  }
}).catch((error) => {
  document.getElementById("notice").textContent = localized("Channel UI unavailable: {message}", { message: error.message });
});
