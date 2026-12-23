YuOsApp.ready.then((app) => {
  "use strict";
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  const has = (command) => Boolean(YuOsApp.tool(app, command));
  const native = app.id === "yuos-term";
  const { localized } = YuOsApp;
  let busy = false;
  let jobs = [];
  let jobsGeneration = 0;
  let view = "runner";
  const history = [];
  $("#exit").textContent = localized("No command run");
  $("#stdout").textContent = localized("No output yet.");
  $("#stderr").textContent = localized("No output yet.");
  ui.showApp(app);

  function call(command, args = {}) {
    const tool = YuOsApp.tool(app, command);
    if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
    return YuOsApp.call(tool.name, args);
  }
  function show(next) {
    view = next;
    document.querySelectorAll(".it[data-view]").forEach((item) => item.classList.toggle("on", item.dataset.view === next));
    $("#view-title").textContent = { runner: localized("Command Runner"), scripts: localized("Scripts"), jobs: localized("Background Jobs"), history: localized("Request History") }[next];
    $("#v-runner").hidden = next !== "runner";
    $("#v-scripts").hidden = next !== "scripts";
    $("#v-jobs").hidden = next !== "jobs";
    $("#v-history").hidden = next !== "history";
    $("#v-output").hidden = next !== "runner" && next !== "scripts";
  }
  function segment(select) {
    let seg = select.nextElementSibling;
    if (!seg || !seg.classList.contains("seg")) {
      seg = ui.node("div", null, { class: "seg", role: "group" });
      select.after(seg);
    }
    seg.replaceChildren(...Array.from(select.options).map((option) => {
      const button = ui.node("button", option.textContent, { type: "button" });
      button.dataset.value = option.value;
      button.onclick = () => {
        if (busy || select.value === option.value) return;
        select.value = option.value;
        select.dispatchEvent(new Event("change"));
      };
      return button;
    }));
  }
  function syncSegments() {
    document.querySelectorAll("select.seg-source").forEach((select) => {
      const seg = select.nextElementSibling;
      seg.querySelectorAll("button").forEach((button) => {
        button.classList.toggle("on", button.dataset.value === select.value);
        button.disabled = busy || select.disabled;
      });
    });
  }
  function update() {
    const background = $("#mode").value === "start";
    $("#run-label").textContent = background ? localized("Start Background Job") : $("#shell").checked ? localized("Execute Shell Command") : localized("Run Program");
    $("#timeout").disabled = busy || background;
    $("#shell").disabled = busy || background;
    $("#refresh-jobs").disabled = busy || !has("ps");
    $("#which").disabled = busy || !has("which");
    $("#run").disabled = busy || !has(background ? "start" : "run");
    $("#code").required = $("#script-source").value === "inline";
    $("#script-file").required = $("#script-source").value === "file";
    $("#code-label").hidden = $("#script-source").value !== "inline";
    $("#script-file-label").hidden = $("#script-source").value !== "file";
    syncSegments();
  }
  async function perform(action, render, failed) {
    if (busy) return;
    busy = true;
    const controls = Array.from(document.querySelectorAll("button, input, select, textarea"))
      .filter((control) => !control.disabled && !control.closest(".side, #stream-seg"));
    controls.forEach((control) => { control.disabled = true; });
    const result = await ui.run(null, async () => {
      const value = await action();
      ui.output($("#raw"), value);
      if (value && value.error && !value.timed_out) throw new Error(String(value.error));
      return value;
    }, render, $("#notice"));
    if (result === undefined && failed) failed();
    busy = false;
    controls.forEach((control) => { control.disabled = false; });
    update();
  }
  function addArgument(value = "") {
    const row = ui.node("div", null, { class: "line" });
    const input = ui.node("input", null, { "aria-label": localized("Program argument"), autocomplete: "off", class: "mono" });
    input.value = value;
    const remove = ui.node("button", null, { type: "button", class: "rm", title: localized("Remove"), "aria-label": localized("Remove") });
    remove.innerHTML = '<svg><use href="#i-minus"/></svg>';
    remove.onclick = () => { if (!busy) { row.remove(); number(); } };
    row.append(ui.node("span", "", { class: "idx" }), input, remove);
    $("#arguments").append(row);
    number();
  }
  function number() {
    $("#arguments").querySelectorAll(".idx").forEach((node, index) => { node.textContent = String(index + 1); });
  }
  function argumentsList() {
    return Array.from($("#arguments").querySelectorAll("input")).map((input) => input.value);
  }
  function setExit(text, state = "") {
    $("#exit").textContent = text;
    $("#exit").className = `pill r ${state}`;
  }
  function clearOutput(label) {
    setExit(localized("Pending - no confirmed result"));
    $("#stdout").textContent = "";
    $("#stderr").textContent = "";
    $("#output-info").textContent = label;
    $("#outcome").textContent = localized("Request sent only once. If it fails or times out, inspect state before retrying.");
  }
  function renderOutput(value) {
    if (!value || typeof value.stdout !== "string" || typeof value.stderr !== "string") throw new Error(localized("The backend returned no captured output. The execution outcome is not confirmed."));
    $("#stdout").textContent = value.stdout || localized("(empty)");
    $("#stderr").textContent = value.stderr || localized("(empty)");
    if (value.timed_out) setExit(localized(value.exit_code == null ? "Timed out" : "Timed out — exit {code}", { code: value.exit_code }), "bad");
    else if (value.exit_code == null) setExit(localized("Exit status unknown"));
    else setExit(localized("Exit {code}", { code: value.exit_code }), value.exit_code === 0 ? "ok" : "bad");
    $("#output-info").textContent = [value.timed_out ? localized("The timeout was reported by the backend.") : localized("Completed bounded capture, not a live terminal."), value.truncated ? localized("The backend truncated output.") : ""].filter(Boolean).join(" ");
    $("#outcome").textContent = value.timed_out ? localized("Backend reported a timeout. No automatic retry.") : value.exit_code === 0 ? localized("Program exited with code 0.") : localized(value.exit_code == null ? "The program returned an unknown exit status; this is not reported as success." : "Program returned {code}; this is not reported as success.", { code: value.exit_code });
  }
  function header(labels) {
    const row = ui.node("div", null, { class: "lhead" });
    row.append(...labels.map((label) => ui.node("div", label)));
    return row;
  }
  function renderHistory() {
    if (!history.length) {
      ui.replace($("#history"), [ui.node("p", localized("No requests completed in this page."), { class: "empty" })]);
      return;
    }
    ui.replace($("#history"), [header([localized("Request"), localized("Mode"), localized("Result"), ""]), ...history.map((entry) => {
      const row = ui.node("div", null, { class: "lrow" });
      const text = `${entry.command} ${entry.arguments.map((arg) => JSON.stringify(arg)).join(" ")}`.trim();
      const outcome = entry.pid ? localized("Started PID {pid}", { pid: entry.pid }) : localized("Exit {code}", { code: entry.exit ?? "?" });
      const state = entry.pid || entry.exit === 0 ? "ok" : "bad";
      const pill = ui.node("span", outcome, { class: `pill ${state}` });
      const result = ui.node("div");
      result.append(pill);
      const button = ui.node("button", localized("Reuse"), { type: "button" });
      button.onclick = () => {
        if (busy) return;
        $("#program").value = entry.command;
        $("#arguments").replaceChildren();
        entry.arguments.forEach(addArgument);
        $("#mode").value = entry.mode;
        $("#shell").checked = entry.shell === true;
        $("#outcome").textContent = localized("Request copied to the form. Review and submit to execute.");
        update();
        show("runner");
      };
      const action = ui.node("div", null, { class: "act" });
      action.append(button);
      row.append(ui.node("div", text, { class: "mono", title: text }), ui.node("div", entry.mode === "start" ? localized("Background Job") : localized("Capture Output"), { class: "dim" }), result, action);
      return row;
    })]);
  }
  function remember(request, value) {
    history.unshift({ ...request, exit: value.exit_code, pid: value.pid });
    history.splice(20);
    renderHistory();
  }
  function setJobsCount(count) {
    $("#jobs-count").hidden = count == null;
    $("#jobs-count").textContent = count == null ? "" : String(count);
  }
  function renderJobs(value) {
    if (!value || !Array.isArray(value.processes)) throw new Error(localized("The backend returned no process registry."));
    jobs = value.processes;
    jobsGeneration++;
    setJobsCount(jobs.length);
    if (!jobs.length) {
      ui.replace($("#jobs"), [ui.node("p", localized("No live jobs in this entry's background registry."), { class: "empty" })]);
      return;
    }
    ui.replace($("#jobs"), [header(["PID", localized("Command"), localized("Started"), ""]), ...jobs.map((job) => {
      const row = ui.node("div", null, { class: "lrow" });
      const text = Array.isArray(job.command) ? job.command.map((arg) => JSON.stringify(arg)).join(" ") : localized("Command not reported");
      const action = ui.node("div", null, { class: "act" });
      if (has("stop") && Number.isInteger(job.pid) && job.pid > 0) {
        const button = ui.node("button", localized("Stop…"), { type: "button", class: "danger" });
        const version = jobsGeneration;
        button.onclick = () => stopDialog(job, version);
        action.append(button);
      }
      row.append(ui.node("div", String(job.pid), { class: "mono" }), ui.node("div", text, { class: "mono", title: text }),
        ui.node("div", job.started || localized("not reported"), { class: "dim" }), action);
      return row;
    })]);
  }
  function stopDialog(job, version) {
    if (busy || version !== jobsGeneration || !jobs.includes(job)) return;
    const dialog = ui.node("dialog");
    dialog.append(ui.node("h2", localized("Stop registered PID {pid}?", { pid: job.pid })), ui.node("p", localized("Sends SIGTERM to this exact PID. Registry presence is not a process-identity token; the process may exit or the PID may be reused. No arbitrary PID field or automatic retry is provided.")));
    const form = ui.node("form");
    const label = ui.node("label", null, { class: "chk" });
    const confirm = ui.node("input", null, { type: "checkbox", required: "" });
    label.append(confirm, ui.node("span", localized("I reviewed the selected registered process and want to send this signal.")));
    const actions = ui.node("div", null, { class: "toolbar" });
    const cancel = ui.node("button", localized("Cancel"), { type: "button" });
    const submit = ui.node("button", localized("Signal PID {pid}", { pid: job.pid }), { type: "submit", class: "danger primary" });
    cancel.onclick = () => dialog.close();
    actions.append(cancel, submit);
    form.append(label, actions);
    form.onsubmit = (event) => {
      event.preventDefault();
      if (busy || !form.reportValidity() || version !== jobsGeneration || !jobs.includes(job)) return;
      jobs = [];
      jobsGeneration++;
      setJobsCount(null);
      ui.replace($("#jobs"), [ui.node("p", localized("Refresh jobs to obtain a new registry snapshot before another control."), { class: "empty" })]);
      $("#jobs-help").textContent = localized("Stop requested once for PID {pid}. Its outcome is not yet confirmed.", { pid: job.pid });
      void perform(() => call("stop", { pid: job.pid }), (value) => {
        $("#jobs-help").textContent = value.pid === job.pid && value.status === "stopped" ? localized("Backend reported the stop signal for PID {pid}. This does not independently verify process exit.", { pid: job.pid }) : localized("The stop outcome was not confirmed. Refresh the registry before another request.");
      }, () => {
        $("#jobs-help").textContent = localized("Stop of PID {pid} failed or is unconfirmed. Refresh the registry; no signal is retried automatically.", { pid: job.pid });
      }).finally(() => dialog.close());
    };
    dialog.append(form);
    dialog.addEventListener("close", () => dialog.remove());
    document.body.append(dialog);
    dialog.showModal();
  }

  document.querySelectorAll(".it[data-view]").forEach((item) => { item.onclick = () => show(item.dataset.view); });
  document.querySelectorAll("#stream-seg button").forEach((button) => {
    button.onclick = () => {
      document.querySelectorAll("#stream-seg button").forEach((other) => other.classList.toggle("on", other === button));
      $("#stdout").hidden = button.dataset.stream !== "stdout";
      $("#stderr").hidden = button.dataset.stream !== "stderr";
    };
  });
  $("#add-argument").onclick = () => { if (!busy) addArgument(); };
  $("#mode").onchange = update;
  $("#shell").onchange = update;
  $("#script-source").onchange = update;
  $("#language").onchange = update;
  $("#shell-option").hidden = native || !YuOsApp.tool(app, "run")?.args.some((arg) => arg.name === "shell");
  if (has("start")) $("#mode").append(ui.node("option", localized("Background Job"), { value: "start" }));
  document.querySelectorAll("select.seg-source").forEach(segment);
  const timeoutArg = YuOsApp.tool(app, "run")?.args.find((arg) => arg.name === (native ? "timeout_secs" : "timeout"));
  $("#timeout").value = String(timeoutArg?.default ?? 30);
  if (native) $("#timeout").max = "600";
  $("#command").onsubmit = (event) => {
    event.preventDefault();
    if (busy || !$("#command").reportValidity()) return;
    const mode = $("#mode").value;
    const command = $("#program").value;
    const arguments_ = argumentsList();
    const args = { command, arguments: arguments_ };
    const shell = mode === "run" && !native && $("#shell").checked;
    if (mode === "run") {
      args[native ? "timeout_secs" : "timeout"] = Number($("#timeout").value);
      if (!native) args.shell = shell;
    }
    clearOutput(`${mode === "start" ? localized("Background request") : localized("Captured execution")}: ${command}`);
    void perform(() => call(mode, args), (value) => {
      if (mode === "start") {
        if (!Number.isInteger(value.pid) || value.pid < 1) throw new Error(localized("No background PID was confirmed. Refresh jobs before considering another start."));
        setExit(localized("Started PID {pid}", { pid: value.pid }), "ok");
        $("#stdout").textContent = localized("Background output is not exposed by this entry's tools.");
        $("#stderr").textContent = localized("No live background stream is available.");
        $("#outcome").textContent = localized("Backend reported PID {pid}. Refresh jobs to observe its registry state.", { pid: value.pid });
      } else renderOutput(value);
      remember({ command, arguments: arguments_, mode, shell }, value);
    }, () => {
      setExit(localized("Failed or unconfirmed outcome"), "bad");
      $("#outcome").textContent = localized("No completed execution result confirmed. Inspect state before another execution; nothing is retried automatically.");
    });
  };
  $("#which").onclick = () => {
    const program = $("#program").value;
    if (!program.trim()) { $("#lookup").textContent = localized("Enter an executable name first."); return; }
    $("#lookup").textContent = "";
    void perform(() => call("which", native ? { program } : { name: program }), (value) => {
      $("#lookup").textContent = value.path ? `${program}: ${value.path}` : `${program}: ${localized("no executable found.")}`;
    });
  };
  $("#scripts").hidden = !has("script");
  document.querySelector('.it[data-view="scripts"]').hidden = !has("script");
  $("#script-form").onsubmit = (event) => {
    event.preventDefault();
    if (busy || !$("#script-form").reportValidity()) return;
    const inline = $("#script-source").value === "inline";
    const args = { lang: $("#language").value, timeout: Number($("#script-timeout").value) };
    if (inline) args.code = [$("#code").value];
    else args.file = $("#script-file").value;
    clearOutput(localized("Explicit {lang} script request", { lang: args.lang }));
    void perform(() => call("script", args), renderOutput, () => {
      setExit(localized("Failed or unconfirmed script outcome"), "bad");
      $("#outcome").textContent = localized("Script result not confirmed. No automatic retry.");
    });
  };
  $("#refresh-jobs").onclick = () => {
    jobs = [];
    jobsGeneration++;
    setJobsCount(null);
    $("#jobs-help").textContent = localized("Only this exec entry's registry is shown, not native PTYs or all host processes. Refresh is explicit; background output files are not readable through these tools.");
    ui.replace($("#jobs"), [ui.node("p", localized("Loading registry..."), { class: "empty" })]);
    void perform(() => call("ps"), renderJobs, () => {
      $("#jobs").replaceChildren(ui.node("p", localized("Process registry unavailable. No empty registry is inferred and no job can be selected."), { class: "empty" }));
    });
  };
  $("#jobs-help").textContent = has("ps") ? localized("Only this exec entry's registry is shown, not native PTYs or all host processes. Refresh is explicit; background output files are not readable through these tools.") : localized("This native entry has no background registry, job-list or signal tool. Its bounded command runner is separate from native PTYs.");
  $("#jobs").append(ui.node("p", has("ps") ? localized("Refresh to inspect registered jobs.") : localized("Job controls are unavailable for this entry."), { class: "empty" }));
  renderHistory();
  $("#desktop").hidden = !has("open");
  $("#desktop").onclick = () => {
    ui.command(app, "open", {}, (value) => {
      ui.output($("#raw"), value);
      $("#outcome").textContent = value.opened === true ? localized("Native terminal activation reported. No command was sent to it.") : localized("Native activation was not confirmed.");
    }, { title: localized("Open a native terminal window"), submitLabel: localized("Open native window"), description: localized("Explicit desktop activation through this entry's fixed OS service, not an embedded PTY. No command is automatically executed."),
      fields: { cwd: { label: localized("Optional authorized absolute working directory"), type: "text" } } });
    const cancel = document.querySelector("dialog[open] .toolbar button[type=button]");
    if (cancel) cancel.textContent = localized("Cancel");
  };
  show(view);
  update();
});
