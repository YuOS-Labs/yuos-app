// Yu OS Password Manager — autofill dropdown and save/update prompt.
//
// Injected into every frame, because many sites keep their login in an iframe.
// The UI lives in closed Shadow DOM so page JS/CSS cannot read or break it.

(() => {
  let cachedMatches = null;
  let cachedAt = 0;
  let dropdownHost = null;
  let saveBannerHost = null;
  let typedField = null; // password field the user last typed in
  let typedFieldTimer = 0;
  const revealed = new WeakSet(); // password fields the page switched to plain text
  const localized = (name) => chrome.i18n.getMessage(name);

  function sendPw(payload) {
    return new Promise((resolve) => {
      try {
        chrome.runtime.sendMessage(payload, (resp) => {
          if (chrome.runtime.lastError || !resp || !resp.ok) {
            const error = chrome.runtime.lastError?.message || resp?.error;
            if (error) console.warn("[Yu AI passwords] request failed:", error);
            resolve(null);
          } else {
            resolve(resp.result);
          }
        });
      } catch (_) {
        resolve(null);
      }
    });
  }

  function setNativeValue(input, value) {
    const desc =
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ||
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(input), "value");
    if (desc && desc.set) desc.set.call(input, value);
    else input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function isVisible(el) {
    const rect = el.getBoundingClientRect();
    return rect.width >= 20 && rect.height >= 12
      && window.getComputedStyle(el).visibility !== "hidden";
  }

  function isVisibleInput(el) {
    return el instanceof HTMLInputElement && !el.disabled && !el.readOnly && isVisible(el);
  }

  function describe(el) {
    return `${el.type} ${el.name} ${el.id} ${el.autocomplete} ${el.placeholder}`.toLowerCase();
  }

  function isPasswordInput(el) {
    // Card codes and one-digit PIN boxes are masked too, but are not logins.
    return isVisibleInput(el) && (el.type === "password" || revealed.has(el))
      && el.maxLength !== 1 && !/one-time-code|cc-csc|cvv|cvc/.test(describe(el));
  }

  function isUsernameCandidate(el) {
    // Sign-ups often ask for a texted code between the name and the password.
    return ["text", "email", "tel"].includes(el.type) && !revealed.has(el)
      && el.getAttribute("role") !== "searchbox"
      && !/search|\bquery|captcha|otp|验证码|(?<!(?:user|account)[_-]?)code/.test(describe(el));
  }

  function looksLikeUsername(el) {
    return isUsernameCandidate(el)
      && /user|mail|login|account|phone|id|用户|账号|帐号|邮箱|手机/.test(describe(el));
  }

  // By the time the password is typed, two-step logins have locked the name, or
  // moved it to a hidden field marked for password managers.
  function holdsUsername(el) {
    return el.value && (isVisible(el) || /username|email/.test(el.autocomplete));
  }

  function loginScopeFor(el) {
    return el.form || el.closest("form, [role='dialog'], main, section") || el.getRootNode();
  }

  function findPasswordInputNear(el) {
    if (isPasswordInput(el)) return el;
    return Array.from(loginScopeFor(el).querySelectorAll("input")).find(isPasswordInput) || null;
  }

  function findUsernameInputNear(pwInput, usable = isVisibleInput) {
    const inputs = Array.from(loginScopeFor(pwInput).querySelectorAll("input"))
      .filter((el) => el === pwInput || (isUsernameCandidate(el) && usable(el)));
    const pwIdx = inputs.indexOf(pwInput);
    const candidates = pwIdx > 0 ? inputs.slice(0, pwIdx) : inputs.filter((el) => el !== pwInput);
    return candidates.findLast(looksLikeUsername) || candidates.at(-1) || null;
  }

  function removeDropdown() {
    if (dropdownHost) {
      dropdownHost.remove();
      dropdownHost = null;
    }
  }

  async function fetchMatches(force = false) {
    const now = Date.now();
    if (!force && cachedMatches !== null && now - cachedAt < 5000) {
      return cachedMatches;
    }
    const res = await sendPw({ yuos_passwords: "match" });
    cachedMatches = Array.isArray(res?.matches) ? res.matches : [];
    cachedAt = Date.now();
    return cachedMatches;
  }

  async function showAutofillFor(input) {
    const pwInput = findPasswordInputNear(input);
    if (!pwInput) return;
    if (input !== pwInput && input !== findUsernameInputNear(pwInput)) return;

    const matches = await fetchMatches();
    if (!matches.length) return;
    if (input.getRootNode().activeElement !== input) return;

    removeDropdown();

    const rect = input.getBoundingClientRect();
    const host = document.createElement("div");
    host.style.cssText = [
      "position:fixed",
      `left:${Math.max(8, Math.min(rect.left, window.innerWidth - 280))}px`,
      `top:${Math.min(rect.bottom + 4, window.innerHeight - 160)}px`,
      `min-width:${Math.max(240, Math.min(rect.width, 360))}px`,
      "max-width:360px",
      "z-index:2147483647",
    ].join(";");

    const shadow = host.attachShadow({ mode: "closed" });
    const style = document.createElement("style");
    style.textContent = `
      :host { all: initial; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif; }
      .menu {
        background: #ffffff; color: #18181b; border: 1px solid rgba(0,0,0,0.12);
        border-radius: 10px; box-shadow: 0 10px 30px rgba(0,0,0,0.16);
        padding: 4px; overflow: hidden;
      }
      @media (prefers-color-scheme: dark) {
        .menu { background: #1f2024; color: #f4f4f5; border-color: rgba(255,255,255,0.14); }
        .item:hover { background: rgba(255,255,255,0.08); }
        .sub { color: #a1a1aa; }
      }
      .item {
        display: flex; align-items: center; gap: 10px; width: 100%;
        border: none; background: transparent; color: inherit; cursor: pointer;
        padding: 8px 10px; border-radius: 7px; text-align: left; font: inherit;
      }
      .item:hover { background: rgba(0,0,0,0.06); }
      .icon {
        width: 24px; height: 24px; border-radius: 6px; flex: 0 0 24px;
        background: rgba(59,130,246,0.14); color: #2563eb;
        display: flex; align-items: center; justify-content: center; font-size: 13px;
      }
      .meta { min-width: 0; flex: 1; }
      .user { font-size: 13px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
      .sub { font-size: 11px; color: #71717a; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    `;
    const menu = document.createElement("div");
    menu.className = "menu";

    for (const item of matches) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "item";
      const icon = document.createElement("span");
      icon.className = "icon";
      icon.textContent = "🔑";
      const meta = document.createElement("span");
      meta.className = "meta";
      const userEl = document.createElement("div");
      userEl.className = "user";
      userEl.textContent = item.username || item.title || item.name;
      const subEl = document.createElement("div");
      subEl.className = "sub";
      subEl.textContent = item.title || item.origin || window.location.hostname;
      meta.append(userEl, subEl);
      btn.append(icon, meta);
      btn.addEventListener("mousedown", (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        void (async () => {
          const filled = await sendPw({ yuos_passwords: "fill", name: item.name });
          if (filled) {
            const userInput = findUsernameInputNear(pwInput);
            if (userInput && filled.username) setNativeValue(userInput, filled.username);
            if (filled.password) setNativeValue(pwInput, filled.password);
          }
          removeDropdown();
        })();
      });
      menu.appendChild(btn);
    }

    shadow.append(style, menu);
    document.documentElement.appendChild(host);
    dropdownHost = host;
  }

  function removeSaveBanner() {
    if (saveBannerHost) {
      saveBannerHost.remove();
      saveBannerHost = null;
    }
  }

  function showSaveBanner(pending) {
    if (!pending) return;
    removeSaveBanner();

    const host = document.createElement("div");
    host.style.cssText = "position:fixed;top:14px;right:14px;z-index:2147483647;width:300px;";
    const shadow = host.attachShadow({ mode: "closed" });
    const style = document.createElement("style");
    style.textContent = `
      :host { all: initial; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif; }
      .card {
        background: #ffffff; color: #18181b; border: 1px solid rgba(0,0,0,0.12);
        border-radius: 12px; box-shadow: 0 12px 34px rgba(0,0,0,0.18);
        padding: 14px; display: flex; flex-direction: column; gap: 10px;
      }
      @media (prefers-color-scheme: dark) {
        .card { background: #1f2024; color: #f4f4f5; border-color: rgba(255,255,255,0.14); }
        .host { color: #a1a1aa; }
        input { background: #2a2b30; color: #f4f4f5; border-color: rgba(255,255,255,0.16); }
        .secondary { background: #2a2b30; color: #e4e4e7; }
      }
      .head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
      .title { font-size: 13.5px; font-weight: 600; }
      .host { font-size: 11.5px; color: #71717a; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
      input {
        width: 100%; box-sizing: border-box; padding: 7px 9px; font-size: 12.5px;
        border: 1px solid rgba(0,0,0,0.16); border-radius: 7px; outline: none;
        background: #fafafa; color: inherit;
      }
      input:focus { border-color: #2563eb; }
      .actions { display: flex; justify-content: flex-end; gap: 8px; }
      button {
        border: none; border-radius: 7px; padding: 6px 13px; font-size: 12.5px;
        font-weight: 500; cursor: pointer;
      }
      .primary { background: #2563eb; color: #ffffff; }
      .primary:hover { background: #1d4ed8; }
      .secondary { background: #f4f4f5; color: #27272a; }
      .secondary:hover { opacity: 0.9; }
    `;

    const card = document.createElement("div");
    card.className = "card";
    const head = document.createElement("div");
    head.className = "head";
    const title = document.createElement("div");
    title.className = "title";
    title.textContent = localized(pending.exists ? "updatePassword" : "savePassword");
    const site = document.createElement("div");
    site.className = "host";
    site.textContent = pending.host || pending.origin;
    head.append(title, site);

    const userField = document.createElement("input");
    userField.type = "text";
    userField.placeholder = localized("usernameOrEmail");
    userField.value = pending.username || "";

    const actions = document.createElement("div");
    actions.className = "actions";
    const dismissBtn = document.createElement("button");
    dismissBtn.type = "button";
    dismissBtn.className = "secondary";
    dismissBtn.textContent = localized("notNow");
    const saveBtn = document.createElement("button");
    saveBtn.type = "button";
    saveBtn.className = "primary";
    saveBtn.textContent = localized(pending.exists ? "update" : "save");

    dismissBtn.addEventListener("click", () => {
      void sendPw({ yuos_passwords: "dismiss_pending" });
      removeSaveBanner();
    });
    saveBtn.addEventListener("click", () => {
      saveBtn.disabled = true;
      saveBtn.textContent = localized("saving");
      void (async () => {
        const saved = await sendPw({
          yuos_passwords: "commit_pending",
          username: userField.value,
        });
        if (saved) {
          cachedMatches = null;
          saveBtn.textContent = localized("saved");
          setTimeout(removeSaveBanner, 800);
        } else {
          saveBtn.disabled = false;
          saveBtn.textContent = localized("tryAgain");
        }
      })();
    });

    actions.append(dismissBtn, saveBtn);
    card.append(head, userField, actions);
    shadow.append(style, card);
    document.documentElement.appendChild(host);
    saveBannerHost = host;
  }

  // However a login is submitted, its password field is gone once it succeeds:
  // the page is left, or the form is removed or hidden. So the background keeps
  // what is typed as it is typed, and it is offered for saving at that point.
  function watchTypedField(input) {
    if (input === typedField) return;
    typedField = input;
    clearInterval(typedFieldTimer);
    typedFieldTimer = setInterval(() => {
      if (!isVisible(typedField)) loginDone();
    }, 500);
  }

  function loginDone() {
    if (!typedField) return;
    clearInterval(typedFieldTimer);
    typedField = null;
    void sendPw({ yuos_passwords: "login_done" });
  }

  async function offerSave() {
    const res = await sendPw({ yuos_passwords: "get_pending" });
    if (res?.pending) showSaveBanner(res.pending);
  }

  new MutationObserver((records) => {
    for (const { target, oldValue } of records) {
      if (oldValue === "password") revealed.add(target);
    }
  }).observe(document, { subtree: true, attributeFilter: ["type"], attributeOldValue: true });

  // Inside open shadow roots the event target is the host; the path has the input.
  document.addEventListener("input", (ev) => {
    const input = ev.composedPath()[0];
    // Autofilled values are saved already, so only what the user types counts.
    if (!ev.isTrusted || !(input instanceof HTMLInputElement)) return;
    if (input === typedField || isPasswordInput(input)) watchTypedField(input);
    else if (!looksLikeUsername(input)) return;
    void sendPw({
      yuos_passwords: "typed",
      username: typedField ? findUsernameInputNear(typedField, holdsUsername)?.value : input.value,
      password: typedField?.value,
      title: document.title,
    });
  }, true);

  document.addEventListener("focusin", (ev) => {
    const input = ev.composedPath()[0];
    if (input instanceof HTMLInputElement) void showAutofillFor(input);
  }, true);

  document.addEventListener("focusout", removeDropdown, true);

  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") removeDropdown();
  });

  window.addEventListener("pagehide", () => {
    loginDone();
    // The next page asks again by itself; one restored by Back must not.
    removeSaveBanner();
  });

  // Only the page itself asks, because an iframe with a login goes away with it.
  if (window === window.top) {
    chrome.runtime.onMessage.addListener((msg) => {
      if (msg?.yuos_passwords === "offer_save") void offerSave();
    });
    void offerSave();
  }
})();
