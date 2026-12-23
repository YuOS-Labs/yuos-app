YuOsApp.ready.then((app) => {
  "use strict";
  const { localized, language: locale } = YuOsApp;
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  const has = (command) => Boolean(YuOsApp.tool(app, command));
  let busy = false;
  let observed = false;
  ui.showApp(app);

  function call(command) {
    const tool = YuOsApp.tool(app, command);
    if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
    return YuOsApp.call(tool.name, {});
  }
  function checked(value) {
    ui.output($("#raw"), value);
    if (value && value.error) throw new Error(String(value.error));
    return value;
  }
  function update() {
    $("#refresh").disabled = busy || !has("status");
    for (const button of $("#controls").querySelectorAll("button")) button.disabled = busy || !observed;
  }
  function stale() {
    observed = false;
    $("#state").textContent = localized("Not currently confirmed");
    $("#observation").textContent = localized("Last observation - stale or unavailable");
  }
  function duration(micros) {
    if (typeof micros !== "number" || !Number.isFinite(micros) || micros < 0) return localized("Not reported");
    const seconds = Math.floor(micros / 1000000);
    const hours = Math.floor(seconds / 3600);
    return hours ? `${hours}:${String(Math.floor(seconds / 60) % 60).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}` :
      `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
  }
  function render(value) {
    const status = { Playing: localized("Playing"), Paused: localized("Paused"), Stopped: localized("Stopped") }[value && value.status];
    if (!status) throw new Error(localized("The service returned no recognized live playback state."));
    $("#state").textContent = localized("{status} (last confirmed)", { status });
    $("#observation").textContent = localized("Last confirmed native playback");
    $("#title").textContent = value.title || (value.url ? localized("Untitled media") : localized("No current media reported"));
    $("#artist").textContent = Array.isArray(value.artist) ? value.artist.join(", ") : "";
    $("#album").textContent = value.album ? localized("Album: {album}", { album: value.album }) : "";
    $("#url").textContent = value.url || localized("Not reported");
    $("#duration").textContent = duration(value.length_micros);
    $("#observed-at").textContent = localized("Observed locally at {value}. This is a snapshot, not a continuously updated playhead.", { value: new Date().toLocaleTimeString(locale) });
    $("#current-item").textContent = value.title || value.url ?
      localized("Current item only: {title}{value}", { title: value.title || value.url, value: Array.isArray(value.artist) && value.artist.length ? ` - ${value.artist.join(", ")}` : "" }) :
      localized("No current item reported. The playlist itself is not exposed.");
    observed = true;
  }
  async function perform(action, renderResult) {
    if (busy) return;
    busy = true;
    update();
    await ui.run(null, action, renderResult, $("#notice"));
    busy = false;
    update();
  }
  function refresh() {
    void perform(async () => {
      stale();
      return checked(await call("status"));
    }, render);
  }
  for (const [command, label] of [
    ["previous", localized("Previous")], ["play", localized("Play")], ["pause", localized("Pause")],
    ["toggle", localized("Play / pause")], ["next", localized("Next")], ["stop", localized("Stop")],
  ]) {
    if (!has(command)) continue;
    const button = ui.node("button", label, { type: "button" });
    button.onclick = () => {
      if (busy || !observed) return;
      void perform(async () => {
        stale();
        $("#outcome").textContent = localized("{label} requested once. Playback remains unconfirmed until the service reports it.", { label });
        const value = checked(await call(command));
        if (value?.ok !== true) throw new Error(localized("The command was not confirmed. Refresh state before requesting another control."));
        $("#outcome").textContent = localized("{label} request acknowledged by the service. Reading native state; no optimistic playback state is invented.", { label });
        return checked(await call("status"));
      }, render);
    };
    $("#controls").append(button);
  }
  $("#refresh").onclick = refresh;
  update();
  if (has("status")) refresh();
  else $("#notice").textContent = localized("This entry does not declare a playback observation service.");
});
