// Yu OS Agent — background service worker.
//
// Connects a long-lived Native Messaging port to com.yuos.browser, then
// translates requests coming from the host into chrome.tabs / chrome.scripting
// calls and forwards results back.  The port stays open for the lifetime of
// the SW, which keeps the SW awake (an active native port is treated as
// "in use" by Chromium, so the 30 s idle timeout does not kill us).
//
// Wire format (both directions on the port):
//   { id: "<uuid>", verb: "<verb>", args: {...} }
//   { id: "<uuid>", ok: true,  result: {...} }
//   { id: "<uuid>", ok: false, error: "..." }

const HOST_NAME = "com.yuos.browser";
const PASSWORDS_HOST = "com.yuos.passwords";
// Leaves time for a captcha or second factor between the password and the end of the login.
const PENDING_SAVE_TTL_MS = 5 * 60_000;
const RECONNECT_BACKOFF_MS = [500, 1000, 2000, 5000, 10000];
// A connection is considered "stable" — and the backoff index reset — only
// after STABLE_MS without a disconnect, OR after at least one successful
// message round-trip. This stops a retry storm when the host accepts the
// connectNative handshake but then immediately drops us.
const STABLE_MS = 5000;
// Defense-in-depth limits for the `eval` verb (see HANDLERS["eval"]).
const EVAL_MAX_BYTES = 64 * 1024;
const EVAL_FORBIDDEN = /\bimport\s*\(|\bchrome\.|\bbrowser\.|__proto__/;

let port = null;
let reconnectIdx = 0;
let stableTimer = null;
let seenRoundTrip = false;
let paused = true;
let browserStateGeneration = 0;
const pendingActions = new Map();

chrome.tabs.onActivated.addListener(({ windowId }) => {
  browserStateGeneration++;
  for (const request of pendingActions.values()) {
    // Creating the approved new tab activates it before grouping finishes.
    if (request.started && request.action === "open_tab") continue;
    if (request.args.windowId === windowId) request.invalidate();
  }
});
chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if (changeInfo.url !== undefined || changeInfo.status === "loading") {
    browserStateGeneration++;
    invalidateTabActions(tabId, "navigation");
  }
  if (changeInfo.groupId !== undefined) invalidateTabActions(tabId, "group_tabs");
});
chrome.tabs.onRemoved.addListener((tabId) => {
  browserStateGeneration++;
  invalidateTabActions(tabId);
  chrome.storage.session.remove([`pwTyped:${tabId}`, `pwPending:${tabId}`]).catch(() => {});
});
chrome.tabs.onReplaced.addListener((_addedId, removedId) => {
  browserStateGeneration++;
  invalidateTabActions(removedId);
});
chrome.tabs.onDetached.addListener(invalidateTabActions);

function setState(s) {
  const badge = { idle: "", acting: "•", paused: "-", error: "!" }[s] ?? "";
  const colour = {
    idle: "#666",
    acting: "#10b981",
    paused: "#666",
    error: "#ef4444",
  }[s] ?? "#666";
  try {
    chrome.action.setBadgeBackgroundColor({ color: colour });
    chrome.action.setBadgeText({ text: badge });
  } catch (_) {}
}

function connect() {
  if (paused || port) return;
  let connection;
  try {
    connection = chrome.runtime.connectNative(HOST_NAME);
    port = connection;
  } catch (e) {
    console.warn("[yuos-agent] connectNative threw:", e);
    scheduleReconnect();
    return;
  }
  // Do NOT reset reconnectIdx here — the host may disconnect immediately
  // after the handshake, which would otherwise cause a 500 ms retry storm.
  // Reset only after a stable interval or a successful round-trip.
  seenRoundTrip = false;
  if (stableTimer) clearTimeout(stableTimer);
  stableTimer = setTimeout(() => {
    if (port) reconnectIdx = 0;
    stableTimer = null;
  }, STABLE_MS);
  connection.onMessage.addListener((message) => onHostMessage(connection, message));
  connection.onDisconnect.addListener(() => {
    const err = chrome.runtime.lastError;
    if (port !== connection) return;
    console.warn("[yuos-agent] host disconnected:", err && err.message);
    port = null;
    if (stableTimer) { clearTimeout(stableTimer); stableTimer = null; }
    setState("error");
    scheduleReconnect();
  });
  setState("idle");
}

function scheduleReconnect() {
  const delay = RECONNECT_BACKOFF_MS[
    Math.min(reconnectIdx, RECONNECT_BACKOFF_MS.length - 1)
  ];
  reconnectIdx++;
  setTimeout(connect, delay);
}

async function onHostMessage(connection, msg) {
  if (port !== connection) return;
  const id = msg && msg.id;
  const verb = msg && msg.verb;
  const args = (msg && msg.args) || {};
  if (!id || !verb) {
    reply(connection, id || "no-id", false, null, "request missing id or verb");
    return;
  }
  setState("acting");
  try {
    const handler = HANDLERS[verb];
    if (!handler) throw new Error(`unknown verb: ${verb}`);
    const result = await handler(args);
    reply(connection, id, true, result, null);
  } catch (e) {
    reply(connection, id, false, null, e && e.message ? e.message : String(e));
  } finally {
    if (port === connection) setState("idle");
    // First successful (or even handled-with-error) round-trip from the
    // host means the channel is functioning. Reset reconnect backoff so
    // the *next* disconnect starts from the shortest delay again.
    if (port === connection && !seenRoundTrip) {
      seenRoundTrip = true;
      reconnectIdx = 0;
    }
  }
}

function reply(connection, id, ok, result, error) {
  if (port !== connection) return;
  const msg = { id, ok };
  if (ok) msg.result = result;
  else msg.error = error || "unknown error";
  try {
    connection.postMessage(msg);
  } catch (e) {
    console.warn("[yuos-agent] postMessage failed:", e);
  }
}

function originScope(rawUrl) {
  const parsed = new URL(rawUrl);
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new Error("tab is not on an HTTP or HTTPS origin");
  }
  const port = parsed.port || (parsed.protocol === "https:" ? "443" : "80");
  return `${parsed.protocol}//${parsed.hostname}:${port}`;
}

async function requireExpectedOrigin(tabId, expectedOrigin) {
  if (typeof expectedOrigin !== "string" || expectedOrigin.length === 0) {
    throw new Error("expected_origin is required");
  }
  const tab = await chrome.tabs.get(tabId);
  if (originScope(tab.url || "") !== expectedOrigin) {
    throw new Error("tab origin changed before the authorized browser action");
  }
  return tab;
}

async function requireActiveExpectedOrigin(windowId, tabId, expectedOrigin) {
  const [active] = await chrome.tabs.query({ active: true, windowId });
  if (!active || active.id !== tabId) {
    throw new Error("target tab is no longer active for capture");
  }
  if (originScope(active.url || "") !== expectedOrigin) {
    throw new Error("active tab origin changed during capture");
  }
}

function verifyNavigation(tab, destination) {
  return new Promise((resolve) => {
    const finish = (verified) => {
      chrome.tabs.onUpdated.removeListener(onUpdated);
      clearTimeout(timeout);
      resolve({ verified });
    };
    const check = (current) => {
      if (!current.active || current.windowId !== tab.windowId
        || (current.url !== tab.url && current.url !== destination)) {
        finish(false);
      } else if (current.url === destination && current.status === "complete") {
        finish(true);
      }
    };
    const onUpdated = (id, _changes, current) => {
      if (id === tab.id) check(current);
    };
    const timeout = setTimeout(() => finish(false), 2000);
    chrome.tabs.onUpdated.addListener(onUpdated);
    chrome.tabs.get(tab.id).then(check, () => finish(false));
  });
}

// ---------------------------------------------------------------------------
// Verb handlers
// ---------------------------------------------------------------------------

const HANDLERS = {
  "tabs.list": async () => {
    const tabs = await chrome.tabs.query({});
    const filtered = tabs.filter((t) => !t.incognito);
    return {
      tabs: filtered.map((t) => ({
        id: t.id,
        windowId: t.windowId,
        title: t.title || "",
        url: t.url || "",
        active: !!t.active,
        audible: !!t.audible,
        pinned: !!t.pinned,
        incognito: !!t.incognito,
      })),
    };
  },

  "tabs.activate": async ({ id }) => {
    const tab = await chrome.tabs.get(id);
    await chrome.windows.update(tab.windowId, { focused: true });
    await chrome.tabs.update(id, { active: true });
    return { activated: id };
  },

  "tabs.create": async ({ url }) => {
    if (typeof url !== "string" || !/^https?:\/\//i.test(url)) {
      throw new Error("URL must use http or https");
    }
    const created = await chrome.tabs.create({ url, active: true });
    return { opened_tab_id: created.id, url: created.url || url };
  },

  "nav.go": async ({ id, url }) => {
    await chrome.tabs.update(id, { url });
    return { navigated: id, url };
  },

  "nav.follow": async ({ id, ref, expected_origin }) => {
    const tab = await requireExpectedOrigin(id, expected_origin);
    if (!tab.active) throw new Error("target tab is no longer active");
    const { destination } = await sendToContent(id, {
      kind: "followLink", ref, expected_origin,
    });
    return verifyNavigation(tab, destination);
  },

  "dom.query": async ({ id, selector, expected_origin }) => {
    await requireExpectedOrigin(id, expected_origin);
    return sendToContent(id, {
      kind: "query",
      selector,
      expected_origin,
    });
  },

  "dom.locate": async ({ id, ref, act, expected_origin }) => {
    await requireExpectedOrigin(id, expected_origin);
    const zoom = await chrome.tabs.getZoom(id);
    return sendToContent(id, { kind: "locate", ref, zoom, act, expected_origin });
  },

  "dom.click": async ({ id, ref, expected_origin }) => {
    await requireExpectedOrigin(id, expected_origin);
    return sendToContent(id, { kind: "click", ref, expected_origin });
  },

  "dom.fill": async ({ id, ref, value, allow_secret, expected_origin }) => {
    await requireExpectedOrigin(id, expected_origin);
    return sendToContent(id, {
      kind: "fill",
      ref,
      value,
      allow_secret: !!allow_secret,
      expected_origin,
    });
  },

  "dom.press": async ({ id, ref, key, expected_origin }) => {
    await requireExpectedOrigin(id, expected_origin);
    return sendToContent(id, {
      kind: "pressKey",
      target: ref || "",
      key,
      expected_origin,
    });
  },

  "page.snapshot": async ({ id, kind, expected_origin }) => {
    const tab = await requireExpectedOrigin(id, expected_origin);
    if (kind === "links" && !tab.active) throw new Error("target tab is no longer active");
    return sendToContent(id, {
      kind: "snapshot",
      snapshot_kind: kind || "ax",
      expected_origin,
    });
  },

  "page.screenshot": async ({ id, expected_origin }) => {
    const tab = await requireExpectedOrigin(id, expected_origin);
    await chrome.windows.update(tab.windowId, { focused: true });
    await chrome.tabs.update(id, { active: true });
    await sleep(150);
    await requireActiveExpectedOrigin(tab.windowId, id, expected_origin);
    const captureGeneration = browserStateGeneration;
    const dataUrl = await chrome.tabs.captureVisibleTab(tab.windowId, {
      format: "png",
    });
    if (browserStateGeneration !== captureGeneration) {
      throw new Error("browser state changed during capture");
    }
    await requireActiveExpectedOrigin(tab.windowId, id, expected_origin);
    const prefix = "data:image/png;base64,";
    if (!dataUrl.startsWith(prefix)) {
      throw new Error("browser capture did not return PNG data");
    }
    const b64 = dataUrl.slice(prefix.length);
    return { data: b64 };
  },

  "eval": async ({ id, expr, allow_eval, expected_origin }) => {
    await requireExpectedOrigin(id, expected_origin);
    // Defense in depth: even if the host is trusted, refuse to evaluate
    // arbitrary JS unless the caller explicitly opts in *and* the code
    // passes a few sanity filters. The actual evaluation still runs in
    // the page's MAIN world via chrome.scripting.executeScript, which
    // is already process-isolated from the extension.
    if (!allow_eval) {
      throw new Error(
        "eval requires { allow_eval: true } cap — the caller must " +
        "explicitly opt in (see browser-agent --allow-eval policy)."
      );
    }
    if (typeof expr !== "string") {
      throw new Error("eval: expr must be a string");
    }
    // UTF-8 byte length (not character count) so the limit is meaningful.
    const byteLen = new TextEncoder().encode(expr).length;
    if (byteLen > EVAL_MAX_BYTES) {
      throw new Error(
        `eval: expr too large (${byteLen} bytes > ${EVAL_MAX_BYTES})`
      );
    }
    if (EVAL_FORBIDDEN.test(expr)) {
      throw new Error(
        "eval: expr contains forbidden token (import(, chrome., browser., __proto__)"
      );
    }
    const [{ result }] = await chrome.scripting.executeScript({
      target: { tabId: id },
      world: "MAIN",
      func: (code, expectedOrigin) => {
        const protocol = window.location.protocol;
        const hostname = window.location.hostname;
        const port =
          window.location.port || (protocol === "https:" ? "443" : "80");
        if (
          (protocol !== "http:" && protocol !== "https:") ||
          `${protocol}//${hostname}:${port}` !== expectedOrigin
        ) {
          throw new Error(
            "page origin changed before the authorized eval action"
          );
        }
        try {
          // eslint-disable-next-line no-new-func
          const v = new Function(`return (${code})`)();
          return { ok: true, value: serialise(v) };
        } catch (e) {
          return { ok: false, error: String(e && e.message ? e.message : e) };
        }
        function serialise(v) {
          if (v === null || v === undefined) return v;
          const t = typeof v;
          if (t === "string" || t === "number" || t === "boolean") return v;
          try { return JSON.parse(JSON.stringify(v)); } catch (_) { return String(v); }
        }
      },
      args: [expr, expected_origin],
    });
    if (!result || result.ok !== true) {
      throw new Error("eval execution failed");
    }
    return result;
  },
};

async function sendToContent(tabId, message) {
  let response;
  try {
    response = await chrome.tabs.sendMessage(
      tabId,
      {
        yuos_agent: true,
        ...message,
      },
      { frameId: 0 }
    );
  } catch (e) {
    if (
      e &&
      typeof e.message === "string" &&
      e.message.includes("Could not establish connection")
    ) {
      throw new Error(
        "content script not ready in tab (page is restricted or still loading)"
      );
    }
    throw e;
  }
  if (response?.cancelled) throw new CancelledAction();
  if (message.reviewed && !response) throw new Error("No response from the target page");
  if (response?.error) throw new Error(response.error);
  return response && response.result !== undefined ? response.result : response;
}

function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

const KEY_NAMES = {
  up: ["ArrowUp", "ArrowUp", 38],
  arrowup: ["ArrowUp", "ArrowUp", 38],
  down: ["ArrowDown", "ArrowDown", 40],
  arrowdown: ["ArrowDown", "ArrowDown", 40],
  left: ["ArrowLeft", "ArrowLeft", 37],
  arrowleft: ["ArrowLeft", "ArrowLeft", 37],
  right: ["ArrowRight", "ArrowRight", 39],
  arrowright: ["ArrowRight", "ArrowRight", 39],
  enter: ["Enter", "Enter", 13],
  return: ["Enter", "Enter", 13],
  esc: ["Escape", "Escape", 27],
  escape: ["Escape", "Escape", 27],
  space: [" ", "Space", 32],
  tab: ["Tab", "Tab", 9],
  backspace: ["Backspace", "Backspace", 8],
  delete: ["Delete", "Delete", 46],
  home: ["Home", "Home", 36],
  end: ["End", "End", 35],
  pageup: ["PageUp", "PageUp", 33],
  pagedown: ["PageDown", "PageDown", 34],
};

const KEY_SYMBOLS = {
  "-": ["Minus", 189, "-"], "_": ["Minus", 189, "_"],
  "=": ["Equal", 187, "="], "+": ["Equal", 187, "+"],
  "[": ["BracketLeft", 219, "["], "{": ["BracketLeft", 219, "{"],
  "]": ["BracketRight", 221, "]"], "}": ["BracketRight", 221, "}"],
  ";": ["Semicolon", 186, ";"], ":": ["Semicolon", 186, ":"],
  "'": ["Quote", 222, "'"], "\"": ["Quote", 222, "\""],
  ",": ["Comma", 188, ","], "<": ["Comma", 188, "<"],
  ".": ["Period", 190, "."], ">": ["Period", 190, ">"],
  "/": ["Slash", 191, "/"], "?": ["Slash", 191, "?"],
  "\\": ["Backslash", 220, "\\"], "|": ["Backslash", 220, "|"],
  "`": ["Backquote", 192, "`"], "~": ["Backquote", 192, "~"],
  "!": ["Digit1", 49, "1"], "@": ["Digit2", 50, "2"],
  "#": ["Digit3", 51, "3"], "$": ["Digit4", 52, "4"],
  "%": ["Digit5", 53, "5"], "^": ["Digit6", 54, "6"],
  "&": ["Digit7", 55, "7"], "*": ["Digit8", 56, "8"],
  "(": ["Digit9", 57, "9"], ")": ["Digit0", 48, "0"],
};

function characterKey(char) {
  if (/[a-z]/.test(char)) return { key: char, code: `Key${char.toUpperCase()}`, windowsVirtualKeyCode: char.toUpperCase().charCodeAt(0), text: char, unmodifiedText: char };
  if (/[A-Z]/.test(char)) return { key: char, code: `Key${char}`, windowsVirtualKeyCode: char.charCodeAt(0), text: char, unmodifiedText: char.toLowerCase(), modifiers: 8 };
  if (/[0-9]/.test(char)) return { key: char, code: `Digit${char}`, windowsVirtualKeyCode: char.charCodeAt(0), text: char, unmodifiedText: char };
  if (char === " ") return { key: " ", code: "Space", windowsVirtualKeyCode: 32, text: " ", unmodifiedText: " " };
  const symbol = KEY_SYMBOLS[char];
  if (symbol) {
    const shifted = char !== symbol[2];
    return {
      key: char,
      code: symbol[0],
      windowsVirtualKeyCode: symbol[1],
      text: char,
      unmodifiedText: symbol[2],
      modifiers: shifted ? 8 : 0,
    };
  }
  return null;
}

async function dispatchKey(send, key, modifiers = 0, text) {
  const spec = KEY_NAMES[String(key).toLowerCase()];
  let event;
  let unmodifiedText = text;
  if (spec) {
    event = { key: spec[0], code: spec[1], windowsVirtualKeyCode: spec[2] };
    if (spec[0] === "Enter") text = unmodifiedText = "\r";
    if (spec[0] === " ") text = unmodifiedText = " ";
  } else if (String(key).length === 1) {
    const character = characterKey(String(key));
    if (!character) throw new Error(`unsupported keyboard key: ${key}`);
    event = {
      key: character.key,
      code: character.code,
      windowsVirtualKeyCode: character.windowsVirtualKeyCode,
    };
    modifiers |= character.modifiers || 0;
    text = character.text;
    unmodifiedText = character.unmodifiedText;
  } else {
    throw new Error(`unsupported keyboard key: ${key}`);
  }
  await send("Input.dispatchKeyEvent", {
    type: "keyDown",
    ...event,
    modifiers,
    ...(text ? { text, unmodifiedText } : {}),
  });
  await send("Input.dispatchKeyEvent", {
    type: "keyUp",
    ...event,
    modifiers,
  });
  await sleep(5);
}

async function useKeyboard(request, content, prepared) {
  const { action, args } = request;
  const tabId = args.tab_id;
  request.check();
  await chrome.debugger.attach({ tabId }, "1.3");
  try {
    // CDP input follows focus, including between characters of the same fill.
    const send = async (method, params) => {
      // Enter can submit and Tab can move focus on keydown. The press was
      // delivered; never release it on a different document or control.
      const release = action === "press_key" && params.type === "keyUp"
        && ["Enter", "Tab", "Escape"].includes(params.key);
      let focused;
      try {
        focused = await content("checkFocus");
        request.check();
      } catch (error) {
        if (release && request.navigated && !paused && error instanceof CancelledAction) return;
        throw error;
      }
      if (!focused) {
        if (release) return;
        throw new CancelledAction();
      }
      return chrome.debugger.sendCommand({ tabId }, method, params);
    };
    if (action === "press_key") return await dispatchKey(send, args.key);
    const { single_line: singleLine, code_editor: codeEditor } = prepared;
    await send("Input.dispatchKeyEvent", {
      type: "keyDown", key: "a", code: "KeyA", windowsVirtualKeyCode: 65,
      modifiers: 2, commands: ["selectAll"],
    });
    await send("Input.dispatchKeyEvent", {
      type: "keyUp", key: "a", code: "KeyA", windowsVirtualKeyCode: 65, modifiers: 2,
    });

    const text = String(args.value ?? "").replace(/\r\n?/g, "\n");
    const closing = [];
    let previousWasNewline = false;
    for (let i = 0; i < text.length; i++) {
      const char = text[i];
      if (char === "\n") {
        const nextIsAutoClosingDelimiter = codeEditor && closing.at(-1) === text[i + 1];
        if (!singleLine && !nextIsAutoClosingDelimiter) {
          if (codeEditor) await dispatchKey(send, "Escape");
          await dispatchKey(send, "Enter");
          if (codeEditor) {
            await send("Input.dispatchKeyEvent", {
              type: "keyDown", key: "Home", code: "Home", windowsVirtualKeyCode: 36, modifiers: 8,
            });
            await send("Input.dispatchKeyEvent", {
              type: "keyUp", key: "Home", code: "Home", windowsVirtualKeyCode: 36, modifiers: 8,
            });
            await dispatchKey(send, "Delete");
          }
        }
        previousWasNewline = true;
        continue;
      }
      if (char === "\t" || char.charCodeAt(0) > 126) {
        await send("Input.insertText", { text: char });
        continue;
      }
      const pairs = { "(": ")", "[": "]", "{": "}", "\"": "\"", "'": "'" };
      if (codeEditor && closing.at(-1) === char) {
        if (previousWasNewline) await dispatchKey(send, "ArrowDown");
        await dispatchKey(send, "End");
        closing.pop();
        previousWasNewline = false;
        continue;
      }
      if (!characterKey(char)) throw new Error(`unsupported keyboard character: ${char}`);
      await dispatchKey(send, char);
      if (codeEditor && pairs[char]) closing.push(pairs[char]);
      previousWasNewline = false;
    }
    return { filled: true };
  } finally {
    await chrome.debugger.detach({ tabId });
  }
}

// ---------------------------------------------------------------------------
// Side panel & internal Browser AI controls
// ---------------------------------------------------------------------------

function configureSidePanel() {
  void chrome.sidePanel.setPanelBehavior({ openPanelOnActionClick: true }).catch((error) => {
    console.warn("[yuos-agent] cannot configure the side panel:", error);
  });
}

function closeRestoredSidePanel() {
  void chrome.sidePanel.setOptions({ enabled: false })
    .then(() => chrome.sidePanel.setOptions({ enabled: true }))
    .catch((error) => {
      console.warn("[yuos-agent] cannot close the restored side panel:", error);
    });
}

configureSidePanel();
chrome.runtime.onInstalled.addListener(configureSidePanel);
chrome.runtime.onStartup.addListener(configureSidePanel);
chrome.runtime.onStartup.addListener(closeRestoredSidePanel);

async function waitForLoad(tabId, timeoutMs = 15000) {
  await sleep(300);
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const tab = await chrome.tabs.get(tabId).catch(() => null);
    if (!tab || tab.status === "complete") break;
    await sleep(250);
  }
  await sleep(300);
}

async function tabContext(tab, withElements) {
  const context = { id: tab.id, title: tab.title || "", url: tab.url || "" };
  let expected;
  try {
    expected = originScope(tab.url);
  } catch (_) {
    return context;
  }
  try {
    const snap = await sendToContent(tab.id, { kind: "snapshot", snapshot_kind: "text", expected_origin: expected });
    context.text = (snap.text || "").slice(0, withElements ? 10000 : 6000);
    if (snap.selection) context.selection = snap.selection;
  } catch (_) {}
  if (!withElements) return context;
  try {
    const query = await sendToContent(tab.id, {
      kind: "query",
      selector: "a[href], button, input, textarea, select, [role='button'], [role='link']",
      expected_origin: expected,
    });
    context.elements = (query.matches || [])
      .filter((el) => el.visible && !el.secret)
      .slice(0, 80)
      .map((el) => ({ ref: el.ref, tag: el.tag, text: el.text, attrs: el.attrs }));
  } catch (_) {}
  return context;
}

// A pending action belongs to one side-panel document. Only the worker keeps
// the original arguments and full URLs; neither is accepted from a decision.
const PANEL_DOM_ACTIONS = ["click_element", "fill_input", "press_key", "select_option"];
const REVIEW_TIMEOUT_MS = 60_000;

function invalidateTabActions(tabId, change) {
  for (const request of pendingActions.values()) {
    if (!request.ids.includes(tabId) || (request.started && request.action === change)) continue;
    request.navigated = change === "navigation";
    request.invalidate();
  }
}

class CancelledAction extends Error {
  constructor() {
    super("Browser action cancelled. Do not retry.");
  }
}

async function actionTabs({ ids, args }) {
  const tabs = await Promise.all(ids.map((id) => chrome.tabs.get(id)));
  if (tabs.some((tab) => tab.incognito || tab.windowId !== args.windowId)) {
    throw new Error("tabs must be in the current non-private window");
  }
  if (tabs.some((tab) => tab.pendingUrl)) throw new Error("target tab is navigating");
  if (Number.isInteger(args.group_id)) {
    const group = await chrome.tabGroups.get(args.group_id);
    if (group.windowId !== args.windowId) throw new Error("tab group is outside the current browser window");
  }
  return tabs;
}

function displayOrigin(url) {
  try { return canonicalOrigin(url).origin; } catch { return ""; }
}

async function prepareAction(panel, requestId, action, args) {
  const multiple = action === "group_tabs" || action === "ungroup_tabs";
  const ids = multiple ? [...new Set(args.tab_ids)] : action === "open_tab" ? [] : [args.tab_id];
  if (!Number.isInteger(args.windowId) || !ids.every(Number.isInteger) || (multiple && !ids.length)) {
    throw new Error("a valid window and tab target are required");
  }
  const request = {
    requestId, action, args, ids, expires: Date.now() + REVIEW_TIMEOUT_MS,
    dispose() {
      clearTimeout(request.timer);
      if (pendingActions.get(panel) === request) pendingActions.delete(panel);
    },
    invalidate() {
      request.dispose();
      if (!request.executing) chrome.runtime.sendMessage({ cancelledAction: requestId }).catch(() => {});
    },
    check() {
      if (paused || pendingActions.get(panel) !== request || (!request.started && Date.now() >= request.expires)) {
        throw new CancelledAction();
      }
    },
  };
  pendingActions.get(panel)?.invalidate();
  pendingActions.set(panel, request);
  request.timer = setTimeout(request.invalidate, REVIEW_TIMEOUT_MS);
  await accessReady;
  request.check();
  const tabs = await actionTabs(request);
  let destination;
  if (action === "navigate_tab" || action === "open_tab") {
    const raw = String(args.url || "").trim();
    if (!raw) throw new Error("url is required");
    const url = new URL(/^https?:\/\//i.test(raw) ? raw : `https://${raw}`);
    destination = canonicalOrigin(url.href).origin;
    args.url = url.href;
  } else if (PANEL_DOM_ACTIONS.includes(action)) {
    const [tab] = tabs;
    request.element = await sendToContent(tab.id, {
      kind: "reviewAction", action, target: args.target, option: args.option,
      input_mode: args.input_mode, key: args.key,
      expected_origin: originScope(tab.url), expected_url: tab.url,
    });
    if (!request.element?.ref) throw new Error("could not resolve the target element");
    destination = displayOrigin(request.element.destination);
  }
  request.check();
  request.tabs = tabs;
  return { tabs: tabs.map(({ id, url }) => ({ id, origin: displayOrigin(url) })), destination, groupId: args.group_id };
}

async function handleInternalBrowserAction({ browserAction: action, args = {}, requestId, decision }, panel) {
  if (["get_context", "read_tab", "read_page", "wait", "scroll_page"].includes(action)) {
    return handlePanelRead(action, args);
  }
  if (!panel || !requestId) throw new CancelledAction();
  if (decision === "prepare") return prepareAction(panel, requestId, action, args);
  const request = pendingActions.get(panel);
  if (!request || request.action !== action || request.requestId !== requestId) throw new CancelledAction();
  if (decision === "cancel") {
    request.dispose();
    return;
  }
  if (decision !== "allow" || request.executing || !request.tabs) throw new CancelledAction();
  // Consume the decision before the first await. Replays cannot start another execution.
  request.executing = true;
  try {
    const [contexts, tabs] = await Promise.all([
      chrome.runtime.getContexts({ documentIds: [panel] }), actionTabs(request),
    ]).catch(() => { throw new CancelledAction(); });
    if (!contexts.length || tabs.some((tab, i) => tab.url !== request.tabs[i].url
      || tab.groupId !== request.tabs[i].groupId)) throw new CancelledAction();
    request.check();
    clearTimeout(request.timer);
    request.started = true;
    return await executePanelAction(request);
  } finally {
    request.dispose();
  }
}

async function handlePanelRead(action, args) {
  const windowId = args.windowId;
  const activeTab = Number.isInteger(Number(args.tab_id)) && args.tab_id !== undefined
    ? await chrome.tabs.get(Number(args.tab_id)).catch(() => null)
    : (await chrome.tabs.query(
      windowId !== undefined ? { active: true, windowId } : { active: true, currentWindow: true }
    ))[0];
  if (activeTab && windowId !== undefined && activeTab.windowId !== windowId) {
    throw new Error("tab is outside the current browser window");
  }

  if (action === "get_context" || action === "read_page") {
    const targetWindowId = activeTab?.windowId ?? windowId;
    const allTabs = (await chrome.tabs.query(targetWindowId !== undefined ? { windowId: targetWindowId } : {}))
      .filter((t) => !t.incognito)
      .map((t) => ({
        id: t.id, title: t.title || "", url: t.url || "", active: !!t.active,
        favicon: t.favIconUrl || "", groupId: t.groupId,
      }));
    const groups = await chrome.tabGroups.query(targetWindowId !== undefined ? { windowId: targetWindowId } : {});
    if (!activeTab?.id || !activeTab.url || activeTab.incognito) {
      return { active_tab: null, tabs: allTabs, groups };
    }
    return {
      active_tab: { ...(await tabContext(activeTab, true)), groupId: activeTab.groupId },
      tabs: allTabs,
      groups,
    };
  }

  if (action === "read_tab") {
    const target = await chrome.tabs.get(Number(args.tab_id));
    if (target.incognito) throw new Error("private tabs are not readable");
    return tabContext(target, false);
  }

  if (action === "wait") {
    await sleep(Math.min(Math.max(Number(args.seconds) || 1, 0), 10) * 1000);
    return { waited: true };
  }

  if (action === "scroll_page" && activeTab?.url) {
    return sendToContent(activeTab.id, {
      kind: "scroll",
      direction: args.direction || "down",
      expected_origin: originScope(activeTab.url),
    });
  }
  throw new Error("no active web page tab");
}

async function executePanelAction(request) {
  const { action, args, tabs: [activeTab] } = request;
  const { windowId } = args;
  if (action === "group_tabs") {
    const tabIds = request.ids;
    const groupId = await chrome.tabs.group({ tabIds });
    const title = String(args.title || "").trim();
    const update = {};
    if (title) update.title = title.slice(0, 100);
    if (["grey", "blue", "red", "yellow", "green", "pink", "purple", "cyan", "orange"].includes(args.color)) {
      update.color = args.color;
    }
    if (Object.keys(update).length) {
      request.check();
      await chrome.tabGroups.update(groupId, update);
    }
    return { group_id: groupId, tab_ids: tabIds, title: title || "" };
  }

  if (action === "ungroup_tabs") {
    const tabIds = request.ids;
    await chrome.tabs.ungroup(tabIds);
    return { tab_ids: tabIds, ungrouped: true };
  }

  if (action === "navigate_tab") {
    const url = args.url;
    const targetId = activeTab.id;
    await chrome.tabs.update(targetId, { url });
    await waitForLoad(targetId);
    return { navigated: targetId, url };
  }

  if (action === "open_tab") {
    const url = args.url;
    const created = await chrome.tabs.create({ url, active: true, windowId });
    if (Number.isInteger(args.group_id)) {
      request.check();
      await chrome.tabs.group({ tabIds: [created.id], groupId: args.group_id });
    }
    await waitForLoad(created.id);
    return { opened_tab_id: created.id, url };
  }

  if (action === "switch_tab") {
    await chrome.windows.update(windowId, { focused: true });
    request.check();
    await chrome.tabs.update(activeTab.id, { active: true });
    return { switched_to: activeTab.id, title: activeTab.title || "", url: activeTab.url || "" };
  }

  if (action === "close_tab") {
    const tabId = activeTab.id;
    await chrome.tabs.remove(tabId);
    return { closed_tab_id: tabId };
  }

  if (!activeTab?.id || !activeTab.url) {
    throw new Error("no active web page tab");
  }

  if (action === "go_back") {
    await chrome.tabs.goBack(activeTab.id);
    await waitForLoad(activeTab.id);
    return { went_back: true };
  }
  const expected = originScope(activeTab.url);
  const content = (kind, fields) => {
    request.check();
    return sendToContent(activeTab.id, {
      kind, action, target: args.target, reviewed: request.element, ...fields,
      input_mode: args.input_mode, key: args.key,
      expected_origin: expected, expected_url: activeTab.url,
    }).catch((error) => {
      request.check();
      throw error;
    });
  };

  if (action === "click_element") {
    const res = await content("smartClick");
    await waitForLoad(activeTab.id);
    return res;
  }

  if (action === "press_key") {
    if (args.input_mode === "keyboard") {
      const prepared = await content("prepareKey");
      await useKeyboard(request, content, prepared);
      await waitForLoad(activeTab.id);
      return { pressed: String(args.key || "Enter"), trusted: true };
    }
    const res = await content("pressKey");
    await waitForLoad(activeTab.id);
    return res;
  }

  if (action === "select_option") {
    return content("selectOption", { option: args.option });
  }

  if (action === "fill_input") {
    if (args.input_mode === "keyboard") {
      const prepared = await content("prepareFill");
      const result = await useKeyboard(request, content, prepared);
      return { ...result, target: prepared.target };
    }
    return content("smartFill", { value: args.value });
  }

  throw new Error(`unknown browser action: ${action}`);
}

function canonicalOrigin(rawUrl) {
  const parsed = new URL(rawUrl);
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new Error("tab is not on an HTTP or HTTPS origin");
  }
  const host = parsed.hostname.toLowerCase();
  const defaultPort = parsed.protocol === "https:" ? "443" : "80";
  const port = parsed.port && parsed.port !== defaultPort ? `:${parsed.port}` : "";
  return { origin: `${parsed.protocol}//${host}${port}`, host };
}

function callPasswordsHost(payload) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendNativeMessage(PASSWORDS_HOST, payload, (response) => {
      const err = chrome.runtime.lastError;
      if (err) {
        reject(new Error(err.message || "password host unavailable"));
        return;
      }
      if (!response || response.ok !== true) {
        reject(new Error((response && response.error) || "password host error"));
        return;
      }
      resolve(response.result);
    });
  });
}

async function handlePasswordMessage(msg, sender) {
  if (!sender.tab || sender.tab.id === undefined || sender.tab.incognito) {
    throw new Error("password autofill requires a non-incognito tab");
  }
  if (sender.frameId !== 0 && msg.yuos_passwords.endsWith("_pending")) {
    throw new Error("only the page itself can answer for a pending login");
  }
  // The frame's own site: an embedded login does not belong to the page around it.
  const { origin, host } = canonicalOrigin(sender.origin || "");
  const typedKey = `pwTyped:${sender.tab.id}`; // login being typed
  const pendingKey = `pwPending:${sender.tab.id}`; // finished login waiting for an answer

  switch (msg.yuos_passwords) {
    case "match": {
      return callPasswordsHost({ action: "match", origin });
    }
    case "fill": {
      if (typeof msg.name !== "string" || !msg.name) {
        throw new Error("missing credential name");
      }
      return callPasswordsHost({ action: "fill", origin, name: msg.name });
    }
    case "typed": {
      const { [typedKey]: typed } = await chrome.storage.session.get(typedKey);
      await chrome.storage.session.set({
        [typedKey]: {
          origin,
          host,
          // Two-step logins ask for the name first, often on an earlier page.
          username: msg.username?.trim() || (typed?.origin === origin && typed.username) || "",
          password: msg.password || "",
          title: msg.title?.trim().slice(0, 120) || host,
          expiresAt: Date.now() + PENDING_SAVE_TTL_MS,
        },
      });
      return {};
    }
    case "login_done": {
      await chrome.tabs.sendMessage(sender.tab.id, { yuos_passwords: "offer_save" }, { frameId: 0 });
      return {};
    }
    case "get_pending": {
      const { [typedKey]: typed, [pendingKey]: pending } =
        await chrome.storage.session.get([typedKey, pendingKey]);
      if (typed?.password) {
        await chrome.storage.session.set({ [pendingKey]: typed, [typedKey]: { ...typed, password: "" } });
      }
      const entry = typed?.password ? typed : pending;
      if (!entry || Date.now() > entry.expiresAt) {
        await chrome.storage.session.remove(pendingKey);
        return { pending: null };
      }
      if (!entry.username) {
        // A page that asks only for the password means the one account saved there.
        const { matches } = await callPasswordsHost({ action: "match", origin: entry.origin });
        if (matches.length === 1) entry.username = matches[0].username;
      }
      const check = await callPasswordsHost({
        action: "check_unchanged",
        origin: entry.origin,
        username: entry.username,
        password: entry.password,
      });
      if (check.unchanged) {
        await chrome.storage.session.remove(pendingKey);
        return { pending: null };
      }
      return {
        pending: {
          origin: entry.origin,
          host: entry.host,
          username: entry.username,
          title: entry.title,
          exists: Boolean(check.exists),
        },
      };
    }
    case "commit_pending": {
      const { [pendingKey]: entry } = await chrome.storage.session.get(pendingKey);
      if (!entry) throw new Error("no pending password to save");
      const username =
        typeof msg.username === "string" ? msg.username.trim() : entry.username;
      const saved = await callPasswordsHost({
        action: "save",
        origin: entry.origin,
        username,
        password: entry.password,
        title: entry.title,
      });
      await chrome.storage.session.remove(pendingKey).catch(() => {});
      return saved;
    }
    case "dismiss_pending": {
      await chrome.storage.session.remove(pendingKey).catch(() => {});
      return { dismissed: true };
    }
    default:
      throw new Error(`unknown password action: ${msg.yuos_passwords}`);
  }
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg?.yuos_passwords) {
    handlePasswordMessage(msg, sender)
      .then((result) => sendResponse({ ok: true, result }))
      .catch((err) => sendResponse({ ok: false, error: err?.message || String(err) }));
    return true;
  }
  if (sender.url !== chrome.runtime.getURL("popup.html")) return false;
  if (msg?.browserAction) {
    handleInternalBrowserAction(msg, sender.documentId)
      .then((result) => sendResponse({ ok: true, result }))
      .catch((err) => sendResponse({ ok: false, cancelled: err instanceof CancelledAction, error: err?.message || String(err) }));
    return true;
  }
  if (msg?.browserAccess !== "pause" && msg?.browserAccess !== "resume") {
    return false;
  }
  accessReady.then(async () => {
    await chrome.storage.session.set({ browserAccessPaused: msg.browserAccess === "pause" });
    sendResponse({ paused: msg.browserAccess === "pause" });
  }).catch(() => sendResponse({ paused, error: true }));
  return true;
});

function setBrowserAccess(value) {
  paused = value;
  if (paused) {
    for (const request of pendingActions.values()) request.invalidate();
    const connection = port;
    port = null;
    connection?.disconnect();
    clearTimeout(stableTimer);
    stableTimer = null;
    setState("paused");
  } else {
    reconnectIdx = 0;
    connect();
  }
}

const accessReady = chrome.storage.session.get("browserAccessPaused").then((stored) => {
  setBrowserAccess(Boolean(stored.browserAccessPaused));
});

function wakeBridge() {
  void accessReady.then(connect, () => {});
}

chrome.runtime.onStartup.addListener(wakeBridge);
chrome.runtime.onInstalled.addListener(wakeBridge);

chrome.storage.onChanged.addListener((changes, area) => {
  if (area === "session" && changes.browserAccessPaused) {
    setBrowserAccess(Boolean(changes.browserAccessPaused.newValue));
  }
});
chrome.windows.onRemoved.addListener((id) => {
  chrome.storage.session.remove(`browserChat:${id}`).catch(() => {});
});

void accessReady.catch((error) => {
  setState("error");
  console.warn("[yuos-agent] could not read browser access state:", error);
});
