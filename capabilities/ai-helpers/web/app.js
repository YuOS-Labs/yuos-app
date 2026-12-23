YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi; ui.showApp(app);
  const form = document.querySelector("#summarize");
  const text = form.elements.text;
  text.oninput = () => { document.querySelector("#input-state").textContent = localized("{value} characters", { value: text.value.length }); };
  function output(value) {
    document.querySelector("#result").textContent = value.summary;
    const details = [];
    if (value.model) details.push(localized("Model: {model}", { model: value.model }));
    if (value.provider) details.push(localized("Provider: {provider}", { provider: value.provider }));
    if (value.usage) details.push(localized("App-reported usage: {units} units", { units: value.usage.units }));
    if (value.budget) {
      const { period, units_used, units_cap } = value.budget;
      const usage = units_cap === 0 ? localized("{units_used} units used (unlimited)", { units_used }) :
        localized("{units_used} of {units_cap} units used", { units_used, units_cap });
      details.push(localized("Shared App AI budget {period}: {usage}", { period, usage }));
    }
    document.querySelector("#usage").textContent = details.join(" - ");
  }
  form.onsubmit = (event) => {
    event.preventDefault();
    const submitted = text.value;
    if (!submitted.trim()) { document.querySelector("#notice").textContent = localized("Enter text to summarize."); return; }
    void ui.run(form.querySelector("button"), () => YuOsApp.call("run", { text: submitted }), (value) => {
      document.querySelector("#summary-source").textContent = localized("Summary of the submitted {submitted} characters. Input edits are not resubmitted automatically.", { submitted: submitted.length });
      output(value);
    }, document.querySelector("#notice"));
  };
  ui.allTools(document.querySelector("#more"), app, output);
});
