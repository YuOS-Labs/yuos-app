// Yu OS Agent — content script.
//
// Injected into the top frame of every page (per manifest).  Owns a per-page
// element table so background.js can refer to specific elements by handle
// across multiple verbs without re-querying.

(() => {
  if (window !== window.top) return;
  if (window.__yuosAgentInstalled) return;
  window.__yuosAgentInstalled = true;

  const refNonce = new Uint8Array(16);
  crypto.getRandomValues(refNonce);
  const REF_PREFIX =
    "doc#" + Array.from(refNonce, (byte) => byte.toString(16).padStart(2, "0")).join("") + ":el#";
  const LINK_REF_PREFIX = REF_PREFIX.replace(":el#", ":link#");
  const MAX_LINKS = 16;
  const LINK_REF_TTL_MS = 5000;
  // axTree caps — protect callers from pathological pages.
  const AX_MAX_NODES = 10_000;
  const AX_MAX_BYTES = 5 * 1024 * 1024;
  // Periodic prune of dead WeakRefs so long-lived tabs don't leak the
  // `table` Map unbounded.
  const PRUNE_INTERVAL_MS = 30_000;
  let nextRef = 1;
  const table = new Map(); // refId -> WeakRef<Element>
  const observedLinks = new Map();

  function originScope() {
    const parsed = new URL(window.location.href);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      throw new Error("page is not on an HTTP or HTTPS origin");
    }
    const port = parsed.port || (parsed.protocol === "https:" ? "443" : "80");
    return `${parsed.protocol}//${parsed.hostname}:${port}`;
  }

  function requireExpectedOrigin(expectedOrigin) {
    if (
      typeof expectedOrigin !== "string" ||
      expectedOrigin.length === 0 ||
      originScope() !== expectedOrigin
    ) {
      throw new Error("page origin changed before the authorized browser action");
    }
  }

  function makeRef(el) {
    const id = REF_PREFIX + nextRef++;
    table.set(id, new WeakRef(el));
    return id;
  }

  function resolveRef(ref) {
    const wr = table.get(ref);
    if (!wr) return null;
    const el = wr.deref();
    if (!el) {
      table.delete(ref);
      return null;
    }
    if (!el.isConnected) return null;
    return el;
  }

  function pruneRefs() {
    for (const [id, wr] of table) {
      if (wr.deref() === undefined) table.delete(id);
    }
  }
  setInterval(pruneRefs, PRUNE_INTERVAL_MS);

  const SECRET_HINT =
    /\b(?:password|passwd|pwd|secret|token|api key|access key|private key|auth code|authentication code|one time|otp|pin|cvv|cvc|security code|ssn|social security|credit card|card number)\b/;
  const BUTTON_INPUT_TYPES = new Set(["button", "submit", "reset", "image"]);
  const NON_TEXT_INPUT_TYPES = new Set([
    ...BUTTON_INPUT_TYPES,
    "checkbox",
    "radio",
  ]);
  const TEXT_BLOCK_TAGS = new Set([
    "address", "article", "aside", "blockquote", "div", "dl", "fieldset",
    "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4",
    "h5", "h6", "header", "hr", "li", "main", "nav", "ol", "p", "pre",
    "section", "table", "tbody", "td", "tfoot", "th", "thead", "tr", "ul",
  ]);

  function normaliseHint(value) {
    return String(value || "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, " ")
      .trim();
  }

  function isSecretField(el) {
    if (!(el instanceof Element)) return false;
    const tag = (el.tagName || "").toLowerCase();
    const type = tag === "input"
      ? (el.getAttribute("type") || "text").toLowerCase()
      : "";
    if (type === "password" || type === "hidden") return true;

    const autocomplete = (el.getAttribute("autocomplete") || "")
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean);
    if (autocomplete.some((value) =>
      value === "current-password" ||
      value === "new-password" ||
      value === "one-time-code" ||
      value === "webauthn" ||
      value.startsWith("cc-")
    )) {
      return true;
    }
    if (
      el.hasAttribute("data-private") ||
      el.hasAttribute("data-sensitive") ||
      el.hasAttribute("data-secret")
    ) {
      return true;
    }

    const role = (el.getAttribute("role") || "").toLowerCase();
    const fieldLike =
      ["input", "textarea", "select"].includes(tag) ||
      el.isContentEditable ||
      ["textbox", "searchbox", "combobox", "spinbutton"].includes(role);
    if (!fieldLike) return false;

    const hint = normaliseHint([
      el.id,
      el.getAttribute("name"),
      el.getAttribute("aria-label"),
      el.getAttribute("placeholder"),
      el.getAttribute("data-testid"),
    ].filter(Boolean).join(" "));
    return SECRET_HINT.test(hint);
  }

  function isEditableValueElement(el) {
    if (!(el instanceof Element)) return false;
    if (el instanceof HTMLInputElement) {
      const type = (el.type || "text").toLowerCase();
      return !NON_TEXT_INPUT_TYPES.has(type);
    }
    return (
      el instanceof HTMLTextAreaElement ||
      el instanceof HTMLSelectElement ||
      el.isContentEditable
    );
  }

  function hasEditableValue(el) {
    if (!isEditableValueElement(el)) return false;
    if (el.isContentEditable) {
      return !!(el.innerText || el.textContent || "").trim();
    }
    if (el instanceof HTMLSelectElement) {
      return el.selectedIndex >= 0;
    }
    return !!String(el.value || "").trim();
  }

  function redactCurrentValueEcho(el, text) {
    let result = String(text || "");
    if (!result || !isEditableValueElement(el)) return result;

    const values = [];
    if (el.isContentEditable) {
      values.push((el.innerText || el.textContent || "").trim());
    } else if (el instanceof HTMLSelectElement) {
      values.push(String(el.value || "").trim());
      const option = el.selectedOptions && el.selectedOptions[0];
      if (option) values.push((option.textContent || "").trim());
    } else {
      values.push(String(el.value || "").trim());
    }
    for (const value of values.filter(Boolean)) {
      if (result.trim() === value) return "[redacted input]";
      if (value.length >= 3) {
        result = result.split(value).join("[redacted input]");
      }
    }
    return result;
  }

  function explicitAccessibleName(el) {
    const direct =
      el.getAttribute("aria-label") ||
      el.getAttribute("alt") ||
      el.getAttribute("title") ||
      el.getAttribute("placeholder") ||
      "";
    if (direct) return redactCurrentValueEcho(el, direct);
    if (el.labels && el.labels.length) {
      return redactCurrentValueEcho(el, Array.from(el.labels)
        .map((label) => safeRenderedText(label, 120))
        .filter(Boolean)
        .join(" "));
    }
    return "";
  }

  function safeRenderedText(root, limit) {
    let output = "";
    let visited = 0;

    function append(value) {
      if (!value || output.length >= limit) return;
      output += String(value).slice(0, limit - output.length);
    }

    function walk(node) {
      if (!node || output.length >= limit) return;
      if (++visited > AX_MAX_NODES) return;
      if (node.nodeType === Node.TEXT_NODE) {
        append(node.nodeValue || "");
        return;
      }
      if (!(node instanceof Element)) return;

      const tag = (node.tagName || "").toLowerCase();
      if (["script", "style", "noscript", "template"].includes(tag)) return;
      if (tag === "input" && (node.type || "").toLowerCase() === "hidden") return;

      const cs = node.ownerDocument && node.ownerDocument.defaultView
        ? node.ownerDocument.defaultView.getComputedStyle(node)
        : null;
      if (cs && (cs.display === "none" || cs.visibility === "hidden" || +cs.opacity === 0)) {
        return;
      }

      if (isSecretField(node)) {
        if (
          hasEditableValue(node) ||
          (node.textContent || "").trim()
        ) {
          append(" [redacted sensitive field] ");
        }
        return;
      }
      if (isEditableValueElement(node)) {
        if (hasEditableValue(node)) append(" [redacted input] ");
        return;
      }
      if (
        node instanceof HTMLInputElement &&
        BUTTON_INPUT_TYPES.has((node.type || "").toLowerCase())
      ) {
        append(node.getAttribute("aria-label") || node.type || "button");
        return;
      }

      const block = TEXT_BLOCK_TAGS.has(tag);
      if (block || tag === "br") append("\n");
      for (const child of node.childNodes) walk(child);
      if (block) append("\n");
    }

    walk(root);
    return output
      .split("\n")
      .map((line) => line.replace(/\s+/g, " ").trim())
      .filter(Boolean)
      .join("\n")
      .slice(0, limit);
  }

  function visible(el) {
    if (!el.isConnected) return false;
    const cs = el.ownerDocument && el.ownerDocument.defaultView
      ? el.ownerDocument.defaultView.getComputedStyle(el)
      : null;
    if (cs && (cs.display === "none" || cs.visibility === "hidden" || +cs.opacity === 0)) return false;
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0;
  }

  function summarise(el) {
    const tag = (el.tagName || "").toLowerCase();
    const text = safeRenderedText(el, 240);
    const secret = isSecretField(el);
    const attrs = {};
    for (const name of ["id", "name", "type", "role", "aria-label", "placeholder", "href", "autocomplete"]) {
      if (secret && (name === "aria-label" || name === "placeholder")) continue;
      const v = el.getAttribute && el.getAttribute(name);
      if (v) attrs[name] = redactCurrentValueEcho(el, v);
    }
    const r = el.getBoundingClientRect();
    return {
      ref: makeRef(el),
      tag,
      text,
      attrs,
      rect: { x: r.x | 0, y: r.y | 0, w: r.width | 0, h: r.height | 0 },
      visible: visible(el),
      secret,
      value_present: hasEditableValue(el),
    };
  }

  function axTree(root, depth, max, budget) {
    if (depth > max) return null;
    if (!(root instanceof Element)) return null;
    if (budget.nodes >= AX_MAX_NODES) { budget.truncated = true; return null; }
    if (budget.bytes >= AX_MAX_BYTES)  { budget.truncated = true; return null; }
    const tag = (root.tagName || "").toLowerCase();
    if (tag === "script" || tag === "style" || tag === "noscript" || tag === "template") return null;
    if (tag === "input" && (root.type || "").toLowerCase() === "hidden") return null;
    const secret = isSecretField(root);
    const role = root.getAttribute("role") || implicitRole(tag) || (secret ? "sensitive" : "");
    const name = secret
      ? ""
      : (
        explicitAccessibleName(root) ||
        (root.matches && root.matches("button,a")
          ? safeRenderedText(root, 120)
          : "") ||
        (root instanceof HTMLInputElement &&
        BUTTON_INPUT_TYPES.has((root.type || "").toLowerCase())
          ? (root.type || "button")
          : "")
      );
    const node = {
      role,
      tag,
      name: name ? name.replace(/\s+/g, " ").slice(0, 240) : "",
      ref: makeRef(root),
    };
    if (isEditableValueElement(root)) {
      node.secret = secret;
      node.value_present = hasEditableValue(root);
    }
    budget.nodes++;
    // Approximate byte cost — role/tag/name + JSON overhead. We don't
    // need exactness; we only need a hard ceiling.
    budget.bytes += (node.role || "").length + node.tag.length + node.name.length + node.ref.length + 32;
    if (secret) return node;
    if (root.children && root.children.length) {
      const kids = [];
      for (const c of root.children) {
        if (budget.nodes >= AX_MAX_NODES || budget.bytes >= AX_MAX_BYTES) {
          budget.truncated = true;
          break;
        }
        const n = axTree(c, depth + 1, max, budget);
        if (n) kids.push(n);
      }
      if (kids.length) node.children = kids;
    }
    if (!node.role && !node.name && !node.children) return null;
    return node;
  }

  function implicitRole(tag) {
    switch (tag) {
      case "a": return "link";
      case "button": return "button";
      case "input": return "textbox";
      case "select": return "combobox";
      case "textarea": return "textbox";
      case "form": return "form";
      case "nav": return "navigation";
      case "main": return "main";
      case "header": return "banner";
      case "footer": return "contentinfo";
      case "h1": case "h2": case "h3": case "h4": case "h5": case "h6": return "heading";
      case "img": return "image";
      default: return "";
    }
  }

  function linkEvidence(el) {
    if (!(el instanceof HTMLAnchorElement) || !el.isConnected || !visible(el)
      || el.hasAttribute("download") || el.closest("[inert], [aria-hidden='true'], [aria-disabled='true']")
      || (el.hasAttribute("role") && el.getAttribute("role") !== "link")
      || (el.getAttribute("target") && el.getAttribute("target").toLowerCase() !== "_self")) {
      return null;
    }
    const rect = el.getBoundingClientRect();
    const left = Math.max(0, rect.left);
    const right = Math.min(innerWidth, rect.right);
    const top = Math.max(0, rect.top);
    const bottom = Math.min(innerHeight, rect.bottom);
    if (left >= right || top >= bottom
      || !el.contains(document.elementFromPoint((left + right) / 2, (top + bottom) / 2))) {
      return null;
    }
    let url;
    try {
      url = new URL(el.href);
    } catch {
      return null;
    }
    if (url.origin !== location.origin || !["http:", "https:"].includes(url.protocol)
      || url.username || url.password || url.href === location.href) {
      return null;
    }
    const label = (explicitAccessibleName(el) || safeRenderedText(el, 120))
      .replace(/\s+/g, " ").trim().slice(0, 120);
    return label ? { label, url: url.href } : null;
  }

  function linkSnapshot() {
    if (document.visibilityState !== "visible") throw new Error("target page is not visible");
    observedLinks.clear();
    const links = [];
    const source = location.href;
    const expires = performance.now() + LINK_REF_TTL_MS;
    const elements = document.links;
    for (let i = 0; i < Math.min(elements.length, 500) && links.length < MAX_LINKS; i++) {
      const el = elements[i];
      const evidence = linkEvidence(el);
      if (!evidence) continue;
      const ref = LINK_REF_PREFIX + nextRef++;
      observedLinks.set(ref, { el, source, expires, ...evidence });
      links.push({ ref, label: evidence.label });
    }
    return { kind: "links", links };
  }

  // ---------------------------------------------------------------------
  // Verb dispatch
  // ---------------------------------------------------------------------

  function resolveFillTarget(target) {
    const needle = String(target || "").trim();
    if (!needle) throw new Error("fill target is required");
    let el = needle.startsWith("doc#") ? resolveRef(needle) : null;
    if (!el) {
      try { el = document.querySelector(needle); } catch (_) { el = null; }
    }
    if (!el) {
      const lower = needle.toLowerCase();
      const candidates = document.querySelectorAll("input, textarea, select, [contenteditable='true'], [role='textbox']");
      for (const node of candidates) {
        if (!visible(node)) continue;
        const label = [
          explicitAccessibleName(node),
          node.getAttribute("name"),
          node.getAttribute("id"),
          node.getAttribute("placeholder"),
        ].filter(Boolean).join(" ").toLowerCase();
        if (label.includes(lower)) {
          el = node;
          break;
        }
      }
    }
    if (!el) throw new Error(`input element not found: ${needle}`);
    return { el, needle };
  }

  function resolveClickTarget(target) {
    const needle = String(target || "").trim();
    if (!needle) throw new Error("click target is required");
    let el = needle.startsWith("doc#") ? resolveRef(needle) : null;
    if (!el) {
      try { el = document.querySelector(needle); } catch (_) { el = null; }
    }
    if (!el) {
      const lower = needle.toLowerCase();
      const candidates = document.querySelectorAll(
        "a, button, [role='button'], [role='link'], input[type='submit'], input[type='button'], summary"
      );
      for (const node of candidates) {
        if (!visible(node)) continue;
        const label = (explicitAccessibleName(node) || safeRenderedText(node, 160)).toLowerCase();
        if (label === lower || (label && label.includes(lower))) {
          el = node;
          break;
        }
      }
    }
    if (!el) throw new Error(`element not found: ${needle}`);
    return { el };
  }

  function resolveSelection(target, option) {
    const needle = String(target || "").trim();
    let el = needle.startsWith("doc#") ? resolveRef(needle) : null;
    if (!el) {
      try { el = document.querySelector(needle); } catch (_) { el = null; }
    }
    if (!el) {
      const lower = needle.toLowerCase();
      el = [...document.querySelectorAll("select")].find((node) => [
        explicitAccessibleName(node), node.getAttribute("name"), node.getAttribute("id"),
      ].filter(Boolean).join(" ").toLowerCase().includes(lower));
    }
    if (!el || el.tagName !== "SELECT") throw new Error(`select element not found: ${needle}`);
    const want = String(option ?? "").trim().toLowerCase();
    const opt = [...el.options].find((o) => o.value.toLowerCase() === want || o.text.trim().toLowerCase() === want)
      || [...el.options].find((o) => o.text.toLowerCase().includes(want));
    if (!opt) throw new Error(`option not found: ${option}`);
    return { el, opt };
  }

  function resolveKeyTarget(target) {
    const needle = String(target || "").trim();
    let el = document.activeElement || document.body;
    if (needle) {
      el = needle.startsWith("doc#") ? resolveRef(needle) : null;
      if (!el) {
        try { el = document.querySelector(needle); } catch (_) { el = null; }
      }
      if (!el) throw new Error(`element not found: ${needle}`);
    }
    return { el, needle };
  }

  function requireSafeInput(el, action, key) {
    if (!isSecretField(el)) return;
    if (action === "fill_input") throw new Error("refusing to fill a secret/password field automatically");
    // Allow a confirmed submission or navigation without entering or editing a secret.
    const navigationKey = /^(enter|return|esc(ape)?|tab|home|end|page(up|down)|(arrow)?(up|down|left|right))$/i;
    if (typeof key !== "string" || !navigationKey.test(key.trim())) {
      throw new Error("refusing to type or edit text in a sensitive field");
    }
  }

  // Resolve without focusing, scrolling, typing or clicking during review.
  function panelTarget({ action, target, option, key, input_mode }) {
    const needle = String(target || "").trim();
    if (needle.startsWith("doc#") && !resolveRef(needle)) throw new Error("stale element");
    if (action === "click_element") return resolveClickTarget(target);
    if (action === "select_option") return resolveSelection(target, option);
    if (action !== "press_key" && action !== "fill_input") throw new Error("unknown page action");
    const { el } = action === "fill_input" ? resolveFillTarget(target) : resolveKeyTarget(target);
    if (!el || el instanceof HTMLIFrameElement) throw new Error("no top-frame input target");
    requireSafeInput(el, action, key);
    const editor = input_mode === "keyboard" ? el.closest(".monaco-editor") : null;
    if (editor && action === "fill_input" && !el.matches("input, textarea") && !el.isContentEditable) {
      // Monaco renders its text separately from the control that receives keys.
      // Bind the unique control in this editor before asking for confirmation.
      const inputs = [...editor.querySelectorAll(
        "textarea.inputarea, .native-edit-context, [contenteditable='true'][role='textbox']"
      )].filter((input) => input.closest(".monaco-editor") === editor);
      if (inputs.length !== 1) throw new Error("could not identify a unique keyboard input for this editor");
      requireSafeInput(inputs[0], action, key);
      return { el: inputs[0], source: el, editor, needle };
    }
    return { el, editor, needle };
  }

  function destination(el, action) {
    if (action !== "click_element" && action !== "press_key") return "";
    const control = el.closest("button, input, select, textarea") || el;
    return el.closest("a[href]")?.href
      || (control.hasAttribute("formaction") ? control.formAction : control.form?.action) || "";
  }

  function matchesOptionalRef(ref, el) {
    return ref ? Boolean(el && resolveRef(ref) === el) : !el;
  }

  // An element ref includes a per-document nonce. Re-resolve the original
  // selector/focus too, so replacements cannot inherit the user's decision.
  function checkedTarget(msg) {
    const { el, opt, needle, source, editor } = panelTarget(msg);
    const approved = msg.reviewed;
    if (resolveRef(approved.ref) !== el || destination(el, msg.action) !== approved.destination
      || !matchesOptionalRef(approved.sourceRef, source)
      || !matchesOptionalRef(approved.editorRef, editor)
      || (opt && (resolveRef(approved.optionRef) !== opt || opt.value !== approved.optionValue))) {
      throw new Error("target changed");
    }
    return { el, opt, needle };
  }

  // Where the page last saw a real mouse. The desktop compares it with where it moved the
  // Agent's mouse to, which tells exactly where the page is inside the browser window.
  let mouse = null;
  addEventListener("pointermove", (event) => {
    if (event.isTrusted) mouse = [event.clientX, event.clientY];
  }, { capture: true, passive: true });

  const VERBS = {
    // The desktop moves the Agent's real mouse here and presses it before the action runs.
    locate({ ref, zoom, act }) {
      const el = (ref && resolveRef(ref)) || observedLinks.get(ref)?.el || document.activeElement;
      if (document.visibilityState !== "visible" || !el || el === document.body) return {};
      const whole = el.getBoundingClientRect();
      if (whole.top < 0 || whole.left < 0 || whole.bottom > innerHeight || whole.right > innerWidth) {
        el.scrollIntoView({ behavior: "instant", block: "center" });
      }
      // A link may wrap over several lines; its first line is always part of it.
      const rect = el.getClientRects()[0];
      if (!rect || rect.width < 1 || rect.height < 1) return {};
      // A click goes to the middle; in a field the mouse stays clear of the text.
      const spot = act === "dom.fill"
        ? { x: rect.x + rect.width * 0.74, y: rect.y + rect.height * Math.min(0.6, 24 / rect.height) }
        : { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
      const over = document.elementFromPoint(spot.x, spot.y);
      const shadow = outerWidth - innerWidth * zoom;
      const scaled = (x, y) => [Math.round(x * zoom), Math.round(y * zoom)];
      return {
        title: document.title,
        // Only a first guess: the toolbar is above the page, a window shadow all around it.
        page: [0, Math.round(outerHeight - innerHeight * zoom - (shadow < 64 ? shadow : 0))],
        spot: scaled(spot.x, spot.y),
        mouse: mouse && scaled(...mouse),
        reachable: !!over && (el.contains(over) || !!el.shadowRoot || over.closest("label")?.control === el),
      };
    },

    query({ selector }) {
      let nodes;
      try {
        nodes = document.querySelectorAll(selector);
      } catch (e) {
        throw new Error(`invalid selector: ${e.message}`);
      }
      const out = [];
      const MAX = 50;
      for (let i = 0; i < nodes.length && i < MAX; i++) out.push(summarise(nodes[i]));
      return { matches: out, total: nodes.length, truncated: nodes.length > MAX };
    },

    click({ ref }) {
      const el = resolveRef(ref);
      if (!el) throw new Error(`stale ref: ${ref}`);
      el.scrollIntoView({ behavior: "instant", block: "center" });
      if (typeof el.click === "function") el.click();
      else el.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
      return { ref, clicked: true };
    },

    followLink({ ref }) {
      const previous = observedLinks.get(ref);
      observedLinks.clear();
      if (!previous || performance.now() >= previous.expires
        || document.visibilityState !== "visible" || location.href !== previous.source) {
        throw new Error("observed link is stale");
      }
      const current = linkEvidence(previous.el);
      if (current?.label !== previous.label || current?.url !== previous.url) {
        throw new Error("observed link changed before navigation");
      }
      // Navigate to the witnessed URL without running a DOM click handler.
      location.assign(previous.url);
      return { destination: previous.url };
    },

    fill({ ref, value, allow_secret }) {
      const el = resolveRef(ref);
      if (!el) throw new Error(`stale ref: ${ref}`);
      if (isSecretField(el) && !allow_secret) {
        throw new Error(
          "this field is detected as secret (password/cc/otp). " +
          "Use dom.fill_secret if you have approval."
        );
      }
      if ("value" in el) {
        const proto = Object.getPrototypeOf(el);
        const desc =
          Object.getOwnPropertyDescriptor(proto, "value") ||
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
        if (desc && desc.set) desc.set.call(el, value);
        else el.value = value;
      } else if (el.isContentEditable) {
        el.textContent = value;
      } else {
        throw new Error("element is not fillable");
      }
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return { ref, filled: true };
    },

    snapshot({ snapshot_kind }) {
      if (snapshot_kind === "links") return linkSnapshot();
      if (snapshot_kind === "text") {
        return {
          kind: "text",
          title: document.title || "",
          url: location.href,
          text: document.body ? safeRenderedText(document.body, 50000) : "",
          selection: String(getSelection() || "").trim().slice(0, 4000),
        };
      }
      const budget = { nodes: 0, bytes: 0, truncated: false };
      const tree = axTree(document.body || document.documentElement, 0, 24, budget);
      return {
        kind: "ax",
        title: document.title || "",
        url: location.href,
        tree,
        truncated: budget.truncated,
        node_count: budget.nodes,
      };
    },

    reviewAction(msg) {
      const { el, opt, source, editor } = panelTarget(msg);
      return {
        ref: makeRef(el), destination: destination(el, msg.action),
        sourceRef: source && makeRef(source), editorRef: editor && makeRef(editor),
        optionRef: opt && makeRef(opt), optionValue: opt?.value,
      };
    },

    checkFocus({ reviewed, action, key }) {
      const el = resolveRef(reviewed.ref);
      if (!el || el !== document.activeElement || destination(el, action) !== reviewed.destination) return false;
      if (!matchesOptionalRef(reviewed.editorRef, el.closest(".monaco-editor"))) return false;
      requireSafeInput(el, action, key);
      return true;
    },

    smartClick({ el }) {
      el.scrollIntoView({ behavior: "instant", block: "center" });
      if (typeof el.click === "function") el.click();
      else el.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
      return { clicked: true, tag: (el.tagName || "").toLowerCase(), text: safeRenderedText(el, 120) };
    },

    prepareFill({ el, needle }) {
      if (isSecretField(el)) {
        throw new Error("refusing to fill a secret/password field automatically");
      }
      const codeEditor = Boolean(el.closest(".monaco-editor"));
      if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el.isContentEditable || codeEditor)) {
        throw new Error("element is not fillable");
      }
      el.scrollIntoView({ behavior: "instant", block: "center" });
      el.focus();
      if (document.activeElement !== el) throw new Error("input did not accept keyboard focus");
      return {
        prepared: true,
        target: needle,
        single_line: el instanceof HTMLInputElement,
        code_editor: codeEditor,
      };
    },

    smartFill({ el, needle, value }) {
      if (isSecretField(el)) {
        throw new Error("refusing to fill a secret/password field automatically");
      }
      const textValue = String(value ?? "");
      if ("value" in el) {
        const proto = Object.getPrototypeOf(el);
        const desc =
          Object.getOwnPropertyDescriptor(proto, "value") ||
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
        if (desc && desc.set) desc.set.call(el, textValue);
        else el.value = textValue;
      } else if (el.isContentEditable || el.closest(".monaco-editor")) {
        el.scrollIntoView({ behavior: "instant", block: "center" });
        el.focus();
        if (el.isContentEditable) {
          const selection = window.getSelection();
          const range = document.createRange();
          range.selectNodeContents(el);
          selection.removeAllRanges();
          selection.addRange(range);
        } else {
          el.dispatchEvent(new KeyboardEvent("keydown", {
            key: "a", code: "KeyA", keyCode: 65, which: 65,
            ctrlKey: true, bubbles: true, cancelable: true,
          }));
        }
        const clipboard = new DataTransfer();
        clipboard.setData("text/plain", textValue);
        const paste = new ClipboardEvent("paste", {
          clipboardData: clipboard,
          bubbles: true,
          cancelable: true,
        });
        el.dispatchEvent(paste);
        if (!paste.defaultPrevented) {
          if (el.closest(".monaco-editor")) throw new Error("editor did not handle paste");
          el.textContent = textValue;
        }
      } else {
        throw new Error("element is not fillable");
      }
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return { filled: true, target: needle };
    },

    pressKey(msg) {
      const { key, reviewed } = msg;
      // The native dom.press path still supplies its own origin-checked target.
      const { el, needle } = reviewed ? msg : resolveKeyTarget(msg.target);
      const raw = String(key || "Enter").trim();
      const SPECIAL = {
        up: ["ArrowUp", "ArrowUp", 38], arrowup: ["ArrowUp", "ArrowUp", 38],
        down: ["ArrowDown", "ArrowDown", 40], arrowdown: ["ArrowDown", "ArrowDown", 40],
        left: ["ArrowLeft", "ArrowLeft", 37], arrowleft: ["ArrowLeft", "ArrowLeft", 37],
        right: ["ArrowRight", "ArrowRight", 39], arrowright: ["ArrowRight", "ArrowRight", 39],
        enter: ["Enter", "Enter", 13], return: ["Enter", "Enter", 13],
        esc: ["Escape", "Escape", 27], escape: ["Escape", "Escape", 27],
        space: [" ", "Space", 32], tab: ["Tab", "Tab", 9],
        backspace: ["Backspace", "Backspace", 8], delete: ["Delete", "Delete", 46],
        home: ["Home", "Home", 36], end: ["End", "End", 35],
        pageup: ["PageUp", "PageUp", 33], pagedown: ["PageDown", "PageDown", 34],
      };
      const spec = SPECIAL[raw.toLowerCase()];
      let name = spec ? spec[0] : raw;
      let code = spec ? spec[1] : raw;
      let keyCode = spec ? spec[2] : 0;
      if (!spec && raw.length === 1) {
        if (raw === " ") { name = " "; code = "Space"; keyCode = 32; }
        else if (/[a-zA-Z]/.test(raw)) { code = `Key${raw.toUpperCase()}`; keyCode = raw.toUpperCase().charCodeAt(0); }
        else if (/[0-9]/.test(raw)) { code = `Digit${raw}`; keyCode = raw.charCodeAt(0); }
        else { keyCode = raw.charCodeAt(0); }
      }
      if (needle) el.focus?.();
      const init = { key: name, code, keyCode, which: keyCode, bubbles: true, cancelable: true };
      const down = el.dispatchEvent(new KeyboardEvent("keydown", init));
      el.dispatchEvent(new KeyboardEvent("keypress", init));
      el.dispatchEvent(new KeyboardEvent("keyup", init));
      if (name === "Enter" && down && el.form) {
        if (reviewed && (!el.isConnected || destination(el, "press_key") !== reviewed.destination)) {
          throw new Error("submission target changed");
        }
        if (typeof el.form.requestSubmit === "function") el.form.requestSubmit();
        else el.form.submit();
      }
      return { pressed: name, tag: (el.tagName || "").toLowerCase() };
    },

    prepareKey({ el, needle }) {
      if (needle) el.focus?.();
      if (document.activeElement !== el) throw new Error("key target did not accept keyboard focus");
      return { focused: true, tag: (el.tagName || "").toLowerCase() };
    },

    selectOption({ el, opt }) {
      el.selectedIndex = opt.index;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return { selected: opt.value, text: opt.text.trim() };
    },

    scroll({ direction }) {
      const dir = String(direction || "down").toLowerCase();
      if (dir === "top") window.scrollTo({ top: 0, behavior: "smooth" });
      else if (dir === "bottom") window.scrollTo({ top: document.documentElement.scrollHeight, behavior: "smooth" });
      else if (dir === "up") window.scrollBy({ top: -Math.round(window.innerHeight * 0.75), behavior: "smooth" });
      else window.scrollBy({ top: Math.round(window.innerHeight * 0.75), behavior: "smooth" });
      return { scrolled: dir, scrollY: Math.round(window.scrollY) };
    },
  };

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (!msg || !msg.yuos_agent || !msg.kind) return false;
    const handler = VERBS[msg.kind];
    if (!handler) {
      sendResponse({ error: `unknown content verb: ${msg.kind}` });
      return false;
    }
    try {
      requireExpectedOrigin(msg.expected_origin);
      if (msg.expected_url !== undefined && msg.expected_url !== location.href) throw new Error("page changed");
      if (msg.reviewed && msg.kind !== "checkFocus") Object.assign(msg, checkedTarget(msg));
    } catch (e) {
      sendResponse(msg.reviewed ? { cancelled: true } : { error: e.message });
      return false;
    }
    try {
      const result = handler(msg);
      sendResponse({ result });
    } catch (e) {
      sendResponse({ error: e && e.message ? e.message : String(e) });
    }
    return false;
  });
})();
