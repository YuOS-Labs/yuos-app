YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi; ui.showApp(app);
  const path = document.querySelector("#path");
  const text = document.querySelector("#text");
  const notice = document.querySelector("#notice");
  let proposal = "";
  const defaults = () => ({ path: path.value, file: path.value, text: [text.value] });
  function output(value) {
    if (typeof value.content === "string") {
      document.querySelector("#preview").value = value.content;
      document.querySelector("#file-info").textContent = localized("{path} - {format} - {lines} extracted lines", { path: value.path, format: value.format, lines: value.lines });
      return;
    }
    if (value.size !== undefined) {
      document.querySelector("#file-info").textContent = localized("{path} - {format} - {size} bytes - {value}", { path: value.path, format: value.format, size: value.size, value: value.readable ? localized("Parser available") : localized("No available parser for this file") });
      return;
    }
    if (value.output) {
      document.querySelector("#result").textContent = localized("Conversion reported: {input} -> {output} ({format})", { input: value.input, output: value.output, format: value.format });
      document.querySelector("#use-text").hidden = true;
      return;
    }
    proposal = value.summary || value.text || "";
    document.querySelector("#result").textContent = proposal;
    document.querySelector("#result-source").textContent = localized("Source: {source}{value}. This result does not write or replace the source document.", { source: value.source || localized("Explicit input"), value: value.model ? localized(" - Model: {model}", { model: value.model }) : "" });
    document.querySelector("#use-text").hidden = !proposal;
  }
  for (const [command, label] of [["read", localized("Read document")], ["info", localized("Document properties")], ["convert", localized("Convert format")]]) {
    const button = ui.node("button", label);
    button.disabled = !YuOsApp.tool(app, command);
    button.onclick = () => {
      if (!path.value.trim()) { notice.textContent = localized("Enter an authorized document path."); return; }
      if (command === "convert") {
        const extension = path.value.split(".").at(-1).toLowerCase();
        if (!["json", "csv"].includes(extension)) {
          notice.textContent = localized("This client converts JSON arrays of objects to CSV, or CSV to JSON.");
          return;
        }
        const format = extension === "json" ? "csv" : "json";
        ui.command(app, command, { path: path.value, to: format }, output, {
          title: localized("Convert document"), submitLabel: localized("Convert"),
          description: localized("Write the {format} sibling of this source. An existing output may be replaced; the source is unchanged.", { format: format.toUpperCase() }),
          fields: { path: { label: localized("Source document"), readOnly: true },
            to: { label: localized("Output format"), choices: [format] } },
        });
      } else void ui.run(button, () => YuOsApp.call(command, { path: path.value }), output, notice);
    };
    document.querySelector(command === "convert" ? "#convert-actions" : "#file-actions").append(button);
  }
  const source = document.querySelector("#input-source");
  source.onchange = () => { document.querySelector("#text-label").hidden = source.value !== "text"; };
  for (const [command, label] of [["summarize", localized("Summarize")], ["explain", localized("Explain")], ["rewrite", localized("Propose rewrite")]]) {
    const button = ui.node("button", label);
    button.disabled = !YuOsApp.tool(app, command);
    button.onclick = () => {
      const file = document.querySelector("#input-source").value === "file";
      if (!(file ? path.value : text.value).trim()) {
        notice.textContent = file ? localized("Choose an authorized file.") : localized("Enter the text to process.");
        return;
      }
      const arguments_ = file ? { file: path.value } : { text: [text.value] };
      if (command === "rewrite") arguments_.instruction = document.querySelector("#instruction").value;
      const label = file ? localized("Document {value}", { value: path.value }) : localized("Text entered below");
      void ui.run(button, () => YuOsApp.call(command, arguments_), (value) => output({ source: label, ...value }), notice);
    };
    document.querySelector("#ai-actions").append(button);
  }
  document.querySelector("#use-text").onclick = () => {
    text.value = proposal;
    source.value = "text";
    source.onchange();
    text.focus();
  };
  ui.allTools(document.querySelector("#more"), app, output, defaults);
});
