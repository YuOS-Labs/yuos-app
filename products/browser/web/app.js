YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi;
  const $ = (selector) => document.querySelector(selector);
  let mode = "read";
  let attached = false;
  let search = false;
  let reader = true;
  const has = (command) => Boolean(YuOsApp.tool(app, command));
  let busy = false;
  let selected = null;
  let generation = 0;
  let history = [];
  let historyIndex = -1;
  let currentUrl = "";
  ui.showApp(app);

  function checked(value) {
    ui.output($("#raw"), value);
    if (value && value.error) throw new Error(String(value.error));
    return value;
  }
  function call(command, args = {}) {
    const tool = YuOsApp.tool(app, command);
    if (!tool) throw new Error(localized("This entry does not declare {command}.", { command }));
    return YuOsApp.call(tool.name, args);
  }
  function httpUrl(value, base) {
    const url = new URL(value, base);
    if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) {
      throw new Error(localized("Use an HTTP or HTTPS URL without embedded credentials."));
    }
    return url.href;
  }
  function update() {
    $("#page-action-options").hidden = !$("#page-actions").childElementCount;
    $("#go").disabled = busy || attached && !selected || !search && !reader && !attached;
    $("#back").disabled = busy || historyIndex < 1;
    $("#forward").disabled = busy || historyIndex >= history.length - 1;
    $("#reload").disabled = busy || !currentUrl;
    $("#snapshot").disabled = busy || !selected || !has("browser-attached.page.snapshot");
    $("#activate").disabled = busy || !selected || !has("browser-attached.tabs.activate");
    $("#query-form").querySelector("button").disabled = busy || !selected || !has("browser-attached.dom.query");
  }
  async function perform(action, render) {
    if (busy) return;
    busy = true;
    const controls = Array.from(document.querySelectorAll("button, input, select")).filter((control) => !control.disabled);
    controls.forEach((control) => { control.disabled = true; });
    await ui.run(null, async () => checked(await action()), render, $("#notice"));
    busy = false;
    controls.forEach((control) => { control.disabled = false; });
    update();
  }
  function empty(target, text) {
    ui.replace(target, [ui.node("p", text, { class: "empty" })]);
  }
  function clearPage(title) {
    $("#page-title").textContent = title;
    for (const id of ["#page-url", "#page-meta", "#page-content"]) $(id).textContent = "";
    $("#page-links").replaceChildren();
    $("#page-actions").replaceChildren();
    $("#dom-results").replaceChildren();
  }
  function modal(command, defaults, render, options) {
    if (busy || !has(command)) return;
    const version = generation;
    ui.command(app, command, defaults, (value) => {
      checked(value);
      if (version !== generation) return;
      render(value);
    }, options);
  }
  function pageAction(label, command, defaults, render, options) {
    if (!has(command)) return;
    const button = ui.node("button", label, { type: "button" });
    button.onclick = () => modal(command, defaults(), render, options);
    $("#page-actions").append(button);
  }
  function saved(value) {
    const path = value.saved || value.output;
    const confirmed = attached ? typeof value.saved === "string" && value.saved : value.ok === true && typeof value.output === "string" && value.output;
    $("#outcome").textContent = confirmed ? localized("Backend saved screenshot: {path}{value}", { path, value: value.bytes == null ? "" : localized(" ({bytes} bytes)", { bytes: value.bytes }) }) :
      localized("No saved screenshot outcome confirmed{value}. Inspect the backend response and destination before trying again.", { value: path ? localized(" (reported output: {path})", { path }) : "" });
  }
  function readerActions() {
    pageAction(localized("Save page screenshot"), "web.screenshot", () => ({ url: currentUrl }), saved, {
      title: localized("Save a web page screenshot"), submitLabel: localized("Capture to file"),
      description: localized("Uses isolated Helium, not the desktop profile. Saves a PNG only to a new file at the approved path."),
      fields: { url: { readOnly: true }, output: { label: localized("Authorized output file") } },
    });
    pageAction(localized("Request AI summary"), "web.summarize", () => ({ url: currentUrl }), (value) => {
      if (typeof value.summary !== "string") throw new Error(localized("No summary was returned."));
      $("#page-content").textContent = value.summary;
      $("#page-meta").textContent = localized("AI summary of {source_chars} source characters. Original page can be reloaded.", { source_chars: value.source_chars ?? localized("unknown") });
    }, {
      title: localized("Request an AI page summary"), submitLabel: localized("Request summary"),
      description: localized("Explicit AI request under OS consent and aggregate budget. This fetches the saved URL again; no provider fallback is used."),
      fields: { url: { readOnly: true } },
    });
  }
  function renderPage(value) {
    if (!value || typeof value.text !== "string") throw new Error(localized("The backend returned no readable page text."));
    clearPage(value.title || localized("Untitled page"));
    currentUrl = value.url || currentUrl;
    $("#page-url").textContent = currentUrl;
    $("#page-meta").textContent = [value.engine, value.warning].filter(Boolean).join(" - ");
    $("#page-content").textContent = value.text || localized("This page contains no extractable text.");
    const links = Array.isArray(value.links) ? value.links : [];
    for (const link of links) {
      let url;
      try { url = httpUrl(link.href, currentUrl); } catch { continue; }
      const button = ui.node("button", `${link.text || url} - ${url}`, { type: "button" });
      button.onclick = () => load(url);
      $("#page-links").append(button);
    }
    readerActions();
  }
  function load(url, index) {
    if (busy) return;
    void perform(() => call("web.read", { url: httpUrl(url) }), (value) => {
      renderPage(value);
      generation++;
      $("#address").value = currentUrl;
      if (index === undefined) {
        history = history.slice(0, historyIndex + 1);
        history.push(currentUrl);
        historyIndex = history.length - 1;
      } else historyIndex = index;
      $("#outcome").textContent = localized("Page text loaded. Returned HTML is never executed in this view.");
    });
  }
  function renderSearch(value) {
    if (!value || !Array.isArray(value.results)) throw new Error(localized("The search backend returned no result list."));
    clearPage(localized("Select a search result"));
    generation++;
    const results = value.results;
    $("#outcome").textContent = localized("{results} {value} results via {value2} for \"{query}\".", { results: results.length, value: $("#search-kind").value === "image" ? localized("image") : localized("web"), value2: value.provider || value.engine || localized("automatic"), query: value.query });
    ui.replace($("#results"), results.map((item) => {
      const card = ui.node("article", null, { class: "card stack" });
      card.append(ui.node("h2", item.title || localized("Untitled result"), { class: "prose" }), ui.node("p", item.url, { class: "prose" }),
        ui.node("p", item.snippet || item.source || "", { class: "prose" }));
      if (item.width || item.height) card.append(ui.node("p", `${item.width} x ${item.height}`, { class: "muted small" }));
      const button = ui.node("button", localized("Select result"), { type: "button" });
      button.onclick = () => {
        clearPage(item.title || localized("Selected result"));
        $("#page-url").textContent = item.url || "";
        $("#page-content").textContent = item.snippet || item.source || localized("No description supplied.");
        $("#page-meta").textContent = item.thumbnail ?
          localized("Image URLs are metadata only. This entry does not fetch or display remote images.") :
          localized("This search entry does not declare page reading or tab navigation.");
      };
      card.append(button);
      return card;
    }));
    if (!results.length) empty($("#results"), localized("No matches. Change the query or explicitly choose another provider."));
  }
  function selectTab(tab) {
    if (busy) return;
    selected = tab;
    generation++;
    clearPage(tab.title || localized("Tab {id}", { id: tab.id }));
    $("#address").value = tab.url;
    $("#page-url").textContent = tab.url;
    $("#page-meta").textContent = localized("Tab {id}{value}. Selection does not change browser focus.", { id: tab.id, value: tab.active ? localized(" - active in its window") : "" });
    for (const button of $("#tabs").querySelectorAll("button")) {
      button.classList.toggle("selected", button.dataset.tabId === String(tab.id));
      button.setAttribute("aria-pressed", String(button.dataset.tabId === String(tab.id)));
    }
    pageAction(localized("Save visible tab screenshot"), "browser-attached.page.screenshot", () => ({
      tab_id: tab.id, page_url: tab.url,
    }), saved, {
      title: localized("Capture selected tab to a new PNG"), submitLabel: localized("Capture tab"),
      description: localized("This operation brings the tab and its window to the foreground. The output must be a new authorized path. It is not a desktop screenshot."),
      fields: { tab_id: { readOnly: true }, page_url: { readOnly: true }, output: { label: localized("Authorized output file") } },
    });
    update();
  }
  function refreshTabs() {
    void perform(() => call("browser-attached.tabs.list"), (value) => {
      if (!Array.isArray(value.tabs)) throw new Error(localized("The backend returned no tab list."));
      const previousId = selected && selected.id;
      selected = null;
      generation++;
      clearPage(localized("Select an open tab"));
      ui.replace($("#tabs"), value.tabs.map((tab) => {
        const button = ui.node("button", `${tab.active ? `[${localized("Active")}] ` : ""}${tab.title || localized("Untitled")} - ${tab.url}`, {
          type: "button", "data-tab-id": tab.id, "aria-pressed": "false",
        });
        button.onclick = () => selectTab(tab);
        return button;
      }));
      if (!value.tabs.length) empty($("#tabs"), localized("No tabs reported. This entry needs its authorized browser bridge."));
      $("#outcome").textContent = previousId ? localized("Tabs refreshed. Reselect a tab to bind controls to its latest reported URL.") : "";
    });
  }
  function renderElements(value, target) {
    if (!Array.isArray(value.matches)) throw new Error(localized("No element matches were returned."));
    $("#outcome").textContent = localized("{matches} of {total} matching elements{value}.", { matches: value.matches.length, total: value.total, value: value.truncated ? localized(" (bounded result)") : "" });
    ui.replace($("#dom-results"), value.matches.map((item) => {
      const card = ui.node("article", null, { class: "card stack" });
      card.append(ui.node("h3", `${item.tag} ${item.attrs && (item.attrs["aria-label"] || item.attrs.name) || ""}`),
        ui.node("p", item.text || (item.secret ? localized("Sensitive field: current value is not exposed.") : localized("No visible text.")), { class: "prose" }),
        ui.node("p", item.visible ? localized("Visible when queried") : localized("Not visible when queried"), { class: "muted small" }));
      const version = generation;
      function action(label, command, extra, options) {
        if (!has(command)) return;
        const button = ui.node("button", label, { type: "button" });
        button.onclick = () => {
          if (busy || version !== generation || !selected || selected.id !== target.id || selected.url !== target.url) return;
          selected = null;
          generation++;
          $("#dom-results").replaceChildren();
          $("#page-actions").replaceChildren();
          update();
          modal(command, { tab_id: target.id, page_url: target.url, reference: item.ref, ...extra }, (result) => {
            $("#outcome").textContent = result.clicked === true ? localized("Click reported by the backend. Refresh tabs before another page action.") :
              result.filled === true ? localized("Field fill reported. Query again to obtain fresh element references.") : localized("Action outcome was not confirmed.");
            generation++;
            $("#dom-results").replaceChildren();
            $("#page-actions").replaceChildren();
            selected = null;
            update();
          }, {
            title: label, submitLabel: label,
            description: localized("Targets this queried element on the selected tab's reported page. A changed page or stale reference must be queried again. No automatic retry."),
            fields: { tab_id: { readOnly: true }, page_url: { readOnly: true }, reference: { readOnly: true },
              value: { label: item.secret ? localized("Secret value (requires its own approval)") : localized("Text to enter"), type: item.secret ? "password" : "textarea", allowEmpty: true, includeEmpty: true } },
            ...options,
          });
        };
        card.append(button);
      }
      action(localized("Click element"), "browser-attached.dom.click", {});
      if (["input", "textarea", "select"].includes(item.tag)) {
        action(item.secret ? localized("Fill sensitive field") : localized("Fill field"),
          item.secret ? "browser-attached.dom.fill_secret" : "browser-attached.dom.fill", { value: "" });
      }
      return card;
    }));
    if (!value.matches.length) empty($("#dom-results"), localized("No elements match this selector."));
  }

  function configureMode() {
    mode = $("#mode").value;
    attached = mode === "tabs";
    search = mode === "search";
    reader = mode === "read";
    $("#search-options").hidden = !search;
    $("#workspace").className = attached ? "split" : "stack";
    $("#provider").required = search;
    $("#limit").required = search;
    $("#tabs-section").hidden = !attached;
    $("#inspect").hidden = !attached;
    $("#reader-controls").hidden = !reader;
    $("#address-label").textContent = search ? localized("Search query") : attached ? localized("Navigate selected tab to") : localized("Read a web address");
    $("#address").placeholder = search ? localized("What would you like to find?") : "https://example.com";
    $("#address").maxLength = search ? 2048 : 8192;
    $("#go").textContent = search ? localized("Search") : attached ? localized("Navigate selected tab") : localized("Read page");
    $("#scope").textContent = search ? localized("Search without attached-browser login state or remote image loading.") :
      reader ? localized("Headless page text and links, not an embedded desktop browser.") :
        localized("Controls the authorized attached browser. This view does not render a remote browser or create new tabs.");
    $("#navigation-help").textContent = attached ? localized("Refresh and select a tab first. Navigation changes the real selected tab.") :
      search ? localized("Choose an engine or use Automatic. The OS enforces network authority.") :
        localized("Include http:// or https://. The backend may explicitly report its non-JavaScript urllib fallback.");
    update();
  }
  $("#mode").onchange = () => {
    selected = null;
    currentUrl = "";
    history = [];
    historyIndex = -1;
    $("#address").value = "";
    $("#results").replaceChildren();
    clearPage(localized("No page selected"));
    configureMode();
    if (attached) refreshTabs();
    else $("#outcome").textContent = "";
  };
  $("#navigation").onsubmit = (event) => {
    event.preventDefault();
    if (busy || !$("#navigation").reportValidity()) return;
    if (search) {
      void perform(() => call(`search.${$("#search-kind").value}`, {
        engine: $("#provider").value, query: $("#address").value, max_results: Number($("#limit").value),
      }), renderSearch);
    } else if (reader) load($("#address").value);
    else if (selected) {
      const target = { ...selected };
      selected = null;
      generation++;
      clearPage(localized("Navigation pending - refresh tabs before inspecting again"));
      void perform(() => call("browser-attached.nav.go", { tab_id: target.id, url: httpUrl($("#address").value) }), (value) => {
        if (value.navigated !== target.id) throw new Error(localized("Navigation was not confirmed. Refresh tabs before trying again."));
        generation++;
        selected = null;
        clearPage(localized("Navigation reported - refresh tabs before inspecting"));
        $("#outcome").textContent = localized("Tab {id} navigation requested: {url}. The page may still be loading.", { id: target.id, url: value.url });
      });
    }
  };
  $("#refresh-tabs").onclick = refreshTabs;
  $("#back").onclick = () => load(history[historyIndex - 1], historyIndex - 1);
  $("#forward").onclick = () => load(history[historyIndex + 1], historyIndex + 1);
  $("#reload").onclick = () => load(currentUrl, historyIndex);
  $("#snapshot").onclick = () => {
    if (!selected) return;
    const target = { ...selected };
    void perform(() => call("browser-attached.page.snapshot", { tab_id: target.id, page_url: target.url, kind: "text" }), (value) => {
      if (typeof value.text !== "string") throw new Error(localized("The backend returned no page text."));
      $("#page-title").textContent = value.title || localized("Untitled page");
      $("#page-url").textContent = value.url || target.url;
      $("#page-content").textContent = value.text || localized("No extractable text.");
      $("#page-meta").textContent = localized("Bounded plain-text snapshot; editable and sensitive values are redacted by the backend.");
      if (value.url && value.url !== target.url) {
        selected = null;
        generation++;
        $("#dom-results").replaceChildren();
        $("#page-actions").replaceChildren();
        $("#outcome").textContent = localized("The reported page URL changed. Refresh tabs and reselect before further actions.");
      }
    });
  };
  $("#activate").onclick = () => {
    if (!selected) return;
    const id = selected.id;
    void perform(() => call("browser-attached.tabs.activate", { tab_id: id }), (value) => {
      $("#outcome").textContent = value.activated === id ? localized("Tab {id} activation reported.", { id }) : localized("Tab activation was not confirmed.");
    });
  };
  $("#query-form").onsubmit = (event) => {
    event.preventDefault();
    if (!selected || !$("#query-form").reportValidity()) return;
    const target = { ...selected };
    generation++;
    $("#dom-results").replaceChildren();
    void perform(() => call("browser-attached.dom.query", { tab_id: target.id, page_url: target.url, selector: $("#selector").value }),
      (value) => renderElements(value, target));
  };
  configureMode();
  if (search) empty($("#results"), localized("Choose an engine and search to see results."));
});
