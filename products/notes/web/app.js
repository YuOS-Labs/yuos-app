(function () {
  "use strict";

  const ZH = {
    "Notes": "备忘录", "All Notes": "所有备忘录", "Recently Deleted": "最近删除", "Folders": "文件夹",
    "New Folder": "新建文件夹", "Search": "搜索", "No Notes": "没有备忘录", "No Results": "没有结果",
    "New Note": "新备忘录", "Pinned": "置顶", "Today": "今天", "Yesterday": "昨天",
    "Previous 7 Days": "过去 7 天", "Previous 30 Days": "过去 30 天", "Sidebar": "边栏", "Back": "返回",
    "Format": "格式", "Checklist": "清单", "Table": "表格", "Photo": "图片", "Link": "链接", "More": "更多",
    "Minimize": "最小化", "Maximize": "最大化", "Close": "关闭",
    "Title": "标题", "Heading": "小标题", "Subheading": "副标题", "Body": "正文", "Monospaced": "等宽",
    "Bulleted List": "项目符号列表", "Numbered List": "编号列表", "Block Quote": "引用",
    "Bold": "粗体", "Italic": "斜体", "Underline": "下划线", "Strikethrough": "删除线",
    "Add Row": "添加行", "Add Column": "添加列", "Delete Row": "删除行", "Delete Column": "删除列", "Delete Table": "删除表格",
    "New Workspace": "新建 Workspace", "Pin Note": "置顶", "Unpin Note": "取消置顶", "Move to": "移到",
    "Open in New Window": "在新窗口中打开", "Delete": "删除", "Recover": "恢复", "Delete Permanently": "永久删除",
    "Rename": "重新命名", "Cancel": "取消", "Paste a link": "粘贴链接", "Remove Link": "移除链接",
    "This note will be deleted permanently.": "此备忘录将被永久删除。",
    "This note was also edited elsewhere. Both versions are kept.": "此备忘录也在别处被编辑，两个版本都已保留。",
  };
  const zh = navigator.language.toLowerCase().startsWith("zh");
  const t = (text) => (zh && ZH[text]) || text;
  const count = (n) => (zh ? `${n} 个备忘录` : `${n} ${n === 1 ? "note" : "notes"}`);

  const api = window.YuOsApp;
  const call = (name, args = {}) => api.call(`yuos-notes.${name}`, args);
  const $ = (selector) => document.querySelector(selector);
  const app = $("#app");
  const native = api.window;
  const solo = new URLSearchParams(location.search).get("note");

  let library = { version: 0, folders: [], notes: [] };
  let spaces = [];
  let place = { kind: "all", id: "" };
  let results = null;
  let open = null;
  let format = {};
  let saving = Promise.resolve();
  let saveTimer = 0;
  const thumbs = new Map();

  function h(tag, props = {}, ...children) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(props)) {
      if (value === undefined || value === false || (key.startsWith("on") && !value)) continue;
      if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
      else if (key === "class") node.className = value;
      else node.setAttribute(key, value === true ? "" : value);
    }
    node.append(...children.filter((child) => child !== null && child !== undefined && child !== false));
    return node;
  }

  function icon(name, className = "") {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
    use.setAttribute("href", `#i-${name}`);
    svg.setAttribute("class", className);
    svg.append(use);
    return svg;
  }

  let toastTimer = 0;
  function toast(message) {
    $("#toast").textContent = message;
    $("#toast").classList.add("on");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => $("#toast").classList.remove("on"), 3500);
  }
  const fail = (error) => toast(error.message || String(error));
  const attempt = (work) => (...args) => Promise.resolve(work(...args)).catch(fail);

  // ---- Library ----------------------------------------------------------

  const live = () => library.notes.filter((note) => !note.deleted);
  const spacesOf = (id) => spaces.filter((space) => space.notes.includes(id));

  function shown() {
    if (results) return results;
    if (place.kind === "trash") return library.notes.filter((note) => note.deleted).sort((a, b) => b.deleted.localeCompare(a.deleted));
    if (place.kind === "folder") return live().filter((note) => note.folder === place.id);
    if (place.kind === "space") {
      const ids = spaces.find((space) => space.id === place.id)?.notes ?? [];
      return live().filter((note) => ids.includes(note.id));
    }
    return live();
  }

  function placeName() {
    if (place.kind === "trash") return t("Recently Deleted");
    if (place.kind === "space") return spaces.find((space) => space.id === place.id)?.name ?? "";
    if (place.kind === "folder") return library.folders.find((folder) => folder.id === place.id)?.name ?? t("Notes");
    return t("All Notes");
  }

  /** Puts a changed note into the library without waiting for the next refresh. */
  function merge({ content, ...note }) {
    library.notes = [note, ...library.notes.filter((other) => other.id !== note.id)]
      .sort((a, b) => b.pinned - a.pinned || b.updated.localeCompare(a.updated));
    draw();
  }

  async function refresh() {
    const next = await call("list", { version: library.version });
    if (next.unchanged) return;
    library = next;
    if (place.kind === "folder" && place.id && !library.folders.some((folder) => folder.id === place.id)) {
      place = { kind: "all", id: "" };
    }
    const current = open && library.notes.find((note) => note.id === open.id);
    if (open && (!current || !!current.deleted !== open.readOnly)) await show(solo ? null : shown()[0]?.id);
    else if (open && current.revision > open.revision && !open.dirty) {
      const { note } = await call("read", { id: open.id });
      if (note.id === open?.id && !open.dirty) {
        open.revision = note.revision;
        editor.set(note.content, { keep: true, readOnly: open.readOnly });
      }
    }
    draw();
  }

  async function refreshSpaces() {
    spaces = (await call("workspaces")).workspaces;
    if (place.kind === "space" && !spaces.some((space) => space.id === place.id)) place = { kind: "all", id: "" };
    draw();
  }

  // ---- The open note ----------------------------------------------------

  const editor = window.NotesEditor.create($("#editor"), {
    change() {
      open.dirty = true;
      clearTimeout(saveTimer);
      saveTimer = setTimeout(save, 400);
    },
    state(state) {
      format = state;
      $('[data-do="format"]').classList.toggle("on", !!document.querySelector(".menu.formats"));
      $('[data-do="check"]').classList.toggle("on", state.list === "check");
      $('[data-do="table"]').classList.toggle("on", state.table);
      $('[data-do="link"]').classList.toggle("on", state.link);
    },
    openLink: (href) => (native ? native.open(href) : window.open(href, "_blank", "noopener")),
    loadImage: async (id) => `data:image/jpeg;base64,${(await call("image", { id })).data}`,
    saveImage: async (picture) => (await call("image_add", picture)).id,
    fail,
  });

  /** Writes the open note; saves run one after another so revisions stay in order. */
  function save() {
    clearTimeout(saveTimer);
    if (!open?.dirty) return saving;
    const target = open;
    const content = editor.get();
    target.dirty = false;
    target.blank = !content.trim();
    saving = saving.then(async () => {
      const { note, conflict } = await call("update", { id: target.id, content, revision: target.revision });
      Object.assign(target, { id: note.id, revision: note.revision });
      merge(note);
      if (conflict) toast(t("This note was also edited elsewhere. Both versions are kept."));
    }).catch((error) => {
      target.dirty = true;
      fail(error);
    });
    return saving;
  }

  async function show(id, { focus = false } = {}) {
    if (id && id === open?.id) return;
    const last = open;
    const saved = save();
    open = null;
    if (last?.blank) {
      saved.then(() => call("delete", { id: last.id, permanent: true })).then(refresh).catch(fail);
      library.notes = library.notes.filter((note) => note.id !== last.id);
    }
    if (!id) {
      app.classList.add("empty");
      app.classList.remove("reading");
      draw();
      return;
    }
    await saved;
    const { note } = await call("read", { id });
    open = { id, revision: note.revision, readOnly: !!note.deleted, dirty: false, blank: !note.content.trim() };
    editor.set(note.content, { readOnly: open.readOnly });
    app.classList.remove("empty");
    app.classList.toggle("trash", open.readOnly);
    $("#paper").scrollTop = 0;
    draw();
    if (focus) editor.focus();
  }

  async function compose() {
    if (open?.blank && !open.readOnly) {
      app.classList.add("reading");
      editor.focus();
      return;
    }
    clearSearch();
    if (place.kind === "trash") place = { kind: "all", id: "" };
    const { note } = await call("create", { folder: place.kind === "folder" ? place.id : "" });
    if (place.kind === "space") await link(note.id, place.id, true);
    merge(note);
    app.classList.add("reading");
    await show(note.id, { focus: true });
  }

  async function link(id, space, linked) {
    const { workspace } = await call("workspace_set", { id, workspace: space, linked });
    spaces = spaces.map((other) => (other.id === workspace.id ? workspace : other));
    draw();
  }

  async function change(id, changes) {
    await save();
    merge((await call("update", { id, ...changes })).note);
  }

  async function remove(note) {
    if (note.deleted && !(await ask(t("This note will be deleted permanently."), t("Delete")))) return;
    const rows = shown();
    const next = rows[rows.findIndex((row) => row.id === note.id) + 1] ?? rows[rows.length - 2];
    await save();
    await call("delete", { id: note.id, permanent: !!note.deleted });
    if (open?.id === note.id) {
      open = null;
      if (solo) {
        native.act("close");
        return;
      }
      await show(next?.id);
    }
    await refresh();
  }

  // ---- Drawing ----------------------------------------------------------

  const day = (date) => new Date(date.getFullYear(), date.getMonth(), date.getDate());

  function group(note) {
    if (note.pinned) return t("Pinned");
    const date = new Date(note.updated);
    const now = new Date();
    const days = Math.round((day(now) - day(date)) / 864e5);
    if (days <= 0) return t("Today");
    if (days === 1) return t("Yesterday");
    if (days <= 7) return t("Previous 7 Days");
    if (days <= 30) return t("Previous 30 Days");
    if (date.getFullYear() === now.getFullYear()) return date.toLocaleDateString(navigator.language, { month: "long" });
    return String(date.getFullYear()) + (zh ? "年" : "");
  }

  function when(value) {
    const date = new Date(value);
    const days = Math.round((day(new Date()) - day(date)) / 864e5);
    if (days <= 0) return date.toLocaleTimeString(navigator.language, { hour: "numeric", minute: "2-digit" });
    if (days === 1) return t("Yesterday");
    if (days <= 7) return date.toLocaleDateString(navigator.language, { weekday: "long" });
    return date.toLocaleDateString(navigator.language, { year: "2-digit", month: "numeric", day: "numeric" });
  }

  function marked(text) {
    const words = results ? $("#search input").value.trim().split(/\s+/).filter(Boolean) : [];
    if (!words.length) return [text];
    const pattern = new RegExp(`(${words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "gi");
    return text.split(pattern).map((part, i) => (i % 2 ? h("mark", {}, part) : part));
  }

  function thumb(id) {
    const image = h("img", { alt: "" });
    if (!thumbs.has(id)) thumbs.set(id, call("image", { id, thumb: true }));
    thumbs.get(id).then(({ data }) => { image.src = `data:image/jpeg;base64,${data}`; }, () => image.remove());
    return image;
  }

  function row(note) {
    const everywhere = place.kind !== "folder" || results;
    const folder = library.folders.find((other) => other.id === note.folder)?.name;
    return h("div", {
      class: note.id === open?.id ? "row on" : "row", draggable: !note.deleted && "true",
      onclick: attempt(() => {
        app.classList.add("reading");
        return show(note.id);
      }),
      ondblclick: () => native?.note(note.id),
      oncontextmenu: (event) => noteMenu(event, note),
      ondragstart: (event) => {
        event.dataTransfer.setData("application/x-yuos-note", note.id);
        event.dataTransfer.effectAllowed = "move";
      },
    },
    h("div", {},
      h("b", {}, ...marked(note.title || t("New Note"))),
      h("p", {}, h("time", {}, when(note.deleted || note.updated)), ...marked(note.snippet)),
      everywhere && folder && h("p", {}, icon("folder"), folder)),
    note.image && thumb(note.image));
  }

  function drawRows() {
    const rows = $("#rows");
    const notes = shown();
    const top = rows.scrollTop;
    const content = [];
    let heading = null;
    for (const note of notes) {
      const next = results || place.kind === "trash" ? null : group(note);
      if (next !== heading) content.push(h("h2", {}, (heading = next)));
      content.push(row(note));
    }
    if (!notes.length) content.push(h("div", { class: "none" }, results ? t("No Results") : t("No Notes")));
    rows.replaceChildren(...content);
    rows.scrollTop = top;
  }

  function placeButton(kind, id, name, symbol, total, { menu, drop } = {}) {
    return h("button", {
      class: !results && place.kind === kind && place.id === id ? "place on" : "place",
      onclick: attempt(() => go({ kind, id })),
      oncontextmenu: menu && ((event) => menu(event)),
      ondragover: drop && ((event) => {
        if (!event.dataTransfer.types.includes("application/x-yuos-note")) return;
        event.preventDefault();
        event.currentTarget.classList.add("drop");
      }),
      ondragleave: drop && ((event) => event.currentTarget.classList.remove("drop")),
      ondrop: drop && attempt((event) => {
        event.preventDefault();
        event.currentTarget.classList.remove("drop");
        return drop(event.dataTransfer.getData("application/x-yuos-note"));
      }),
    }, icon(symbol), h("span", {}, name), h("small", {}, total || ""));
  }

  function drawPlaces() {
    if ($("#places input")) return;
    const notes = live();
    const inFolder = (id) => notes.filter((note) => note.folder === id).length;
    const folder = (id, name) => placeButton("folder", id, name, "folder", inFolder(id), {
      menu: id && ((event) => folderMenu(event, { id, name })),
      drop: (note) => change(note, { folder: id }),
    });
    const deleted = library.notes.length - notes.length;
    $("#places").replaceChildren(
      placeButton("all", "", t("All Notes"), "notes", notes.length),
      h("h2", {}, t("Folders")),
      folder("", t("Notes")),
      ...library.folders.map(({ id, name }) => folder(id, name)),
      ...(deleted ? [placeButton("trash", "", t("Recently Deleted"), "trash", deleted)] : []),
      ...(spaces.length ? [h("h2", {}, "Workspaces")] : []),
      ...spaces.map((space) => placeButton(
        "space", space.id, space.name, "space", notes.filter((note) => space.notes.includes(note.id)).length,
        { drop: (note) => link(note, space.id, true) },
      )),
    );
  }

  function draw() {
    const note = open && library.notes.find((other) => other.id === open.id);
    drawPlaces();
    drawRows();
    $("#where").replaceChildren(h("b", {}, results ? t("Search") : placeName()), h("small", {}, count(shown().length)));
    if (!note) return;
    const linked = spacesOf(note.id);
    $("#space").classList.toggle("on", linked.length > 0);
    $("#space span").textContent = linked.map((space) => space.name).join(", ");
    $("#stamp").textContent = new Date(note.updated)
      .toLocaleString(navigator.language, { dateStyle: "long", timeStyle: "short" });
    document.title = note.title || t("New Note");
  }

  async function go(next) {
    clearSearch();
    place = next;
    app.classList.remove("over", "reading");
    $("#rows").scrollTop = 0;
    draw();
    if (!shown().some((note) => note.id === open?.id)) await show(innerWidth > 620 ? shown()[0]?.id : null);
  }

  // ---- Menus ------------------------------------------------------------

  function menu(anchor, className, ...content) {
    document.querySelectorAll(".menu").forEach((other) => other.remove());
    const box = h("div", { class: `menu ${className}`, popover: "auto" }, ...content);
    box.addEventListener("toggle", (event) => {
      if (event.newState !== "closed") return;
      box.remove();
      $('[data-do="format"]').classList.remove("on");
    });
    // The editor keeps its selection while a menu is used.
    box.addEventListener("mousedown", (event) => event.target.closest("input") || event.preventDefault());
    document.body.append(box);
    box.showPopover();
    const at = anchor instanceof Event
      ? { left: anchor.clientX, bottom: anchor.clientY }
      : anchor.getBoundingClientRect();
    box.style.left = `${Math.max(8, Math.min(at.left, innerWidth - box.offsetWidth - 8))}px`;
    box.style.top = `${Math.max(8, Math.min(at.bottom + 4, innerHeight - box.offsetHeight - 8))}px`;
    return box;
  }

  function entry(label, action, { symbol, className = "", on, stay } = {}) {
    return h("button", {
      class: `${className}${on ? " on" : ""}`,
      onclick: attempt((event) => {
        if (!stay) event.currentTarget.closest(".menu").hidePopover();
        return action(event);
      }),
    }, symbol && icon(symbol), h("span", {}, label), on !== undefined && icon("done", "tick"));
  }

  function field(placeholder, symbol, submit) {
    return h("label", { class: "field" }, icon(symbol), h("input", {
      placeholder,
      onkeydown: attempt(async (event) => {
        const value = event.target.value.trim();
        if (event.key !== "Enter" || event.isComposing || !value) return;
        event.target.value = "";
        await submit(value, event.target);
      }),
    }));
  }

  function formatMenu(anchor) {
    const style = (name, label, on) => entry(label, () => editor.exec(name), { className: `s-${name}`, on });
    const mark = (name, label, text) => h("button", {
      class: format[name] ? "on" : "", title: label, "aria-label": label,
      onclick: (event) => {
        editor.exec(name);
        event.currentTarget.classList.toggle("on", format[name]);
      },
    }, text);
    const plain = !format.list;
    menu(anchor, "formats",
      h("div", { class: "marks" },
        mark("bold", t("Bold"), h("strong", {}, "B")), mark("italic", t("Italic"), h("em", {}, "I")),
        mark("underline", t("Underline"), h("u", {}, "U")), mark("strike", t("Strikethrough"), h("s", {}, "S"))),
      style("title", t("Title"), format.block === "title"),
      style("heading", t("Heading"), format.block === "heading"),
      style("subheading", t("Subheading"), format.block === "subheading"),
      style("body", t("Body"), plain && format.block === "body"),
      style("mono", t("Monospaced"), format.block === "mono"),
      style("quote", t("Block Quote"), format.block === "quote"),
      h("hr"),
      style("bullet", t("Bulleted List"), format.list === "bullet"),
      style("ordered", t("Numbered List"), format.list === "ordered"));
    $('[data-do="format"]').classList.add("on");
  }

  function tableMenu(anchor) {
    menu(anchor, "",
      entry(t("Add Row"), () => editor.exec("rowAdd")), entry(t("Add Column"), () => editor.exec("columnAdd")),
      h("hr"),
      entry(t("Delete Row"), () => editor.exec("rowDelete")), entry(t("Delete Column"), () => editor.exec("columnDelete")),
      entry(t("Delete Table"), () => editor.exec("tableDelete"), { className: "danger" }));
  }

  function linkMenu(anchor) {
    const box = menu(anchor, "",
      field(t("Paste a link"), "link", (value, input) => {
        input.closest(".menu").hidePopover();
        editor.exec("link", /^[a-z][a-z+.-]*:/i.test(value) ? value : `https://${value}`);
      }),
      format.link && entry(t("Remove Link"), () => editor.exec("link"), { symbol: "close" }));
    box.querySelector("input").focus();
  }

  function spaceMenu(anchor, id) {
    const items = () => spaces.map((space) => entry(space.name, async () => {
      await link(id, space.id, !spaces.find((other) => other.id === space.id).notes.includes(id));
      list.replaceChildren(...items());
    }, { symbol: "space", on: space.notes.includes(id), stay: true }));
    const list = h("div", {}, ...items());
    menu(anchor, "", list, spaces.length > 0 && h("hr"), field(t("New Workspace"), "plus", async (name) => {
      const { workspace } = await call("workspace_create", { name });
      spaces = [...spaces, workspace].sort((a, b) => a.name.localeCompare(b.name));
      await link(id, workspace.id, true);
      list.replaceChildren(...items());
    }));
  }

  function moveMenu(anchor, note) {
    const folder = (id, name) => entry(name, () => change(note.id, { folder: id }), { symbol: "folder", on: note.folder === id });
    menu(anchor, "", folder("", t("Notes")), ...library.folders.map(({ id, name }) => folder(id, name)));
  }

  function noteMenu(anchor, note) {
    if (anchor instanceof Event) anchor.preventDefault();
    // Menus opened from this one appear in the same spot.
    const again = anchor instanceof Event ? new MouseEvent("click", anchor) : anchor;
    if (note.deleted) {
      menu(anchor, "",
        entry(t("Recover"), async () => {
          await call("restore", { id: note.id });
          await refresh();
        }, { symbol: "back" }),
        entry(t("Delete Permanently"), () => remove(note), { symbol: "trash", className: "danger" }));
      return;
    }
    menu(anchor, "",
      entry(note.pinned ? t("Unpin Note") : t("Pin Note"), () => change(note.id, { pinned: !note.pinned }), { symbol: "pin" }),
      library.folders.length > 0 && entry(t("Move to"), () => moveMenu(again, note), { symbol: "folder" }),
      entry("Workspace", () => spaceMenu(again, note.id), { symbol: "space" }),
      native && !solo && entry(t("Open in New Window"), () => native.note(note.id), { symbol: "window" }),
      h("hr"),
      entry(t("Delete"), () => remove(note), { symbol: "trash", className: "danger" }));
  }

  function folderMenu(event, folder) {
    event.preventDefault();
    const button = event.currentTarget;
    menu(event, "",
      entry(t("Rename"), () => nameFolder(button, folder), { symbol: "compose" }),
      entry(t("Delete"), async () => {
        await save();
        await call("folder_delete", { id: folder.id });
        await refresh();
      }, { symbol: "trash", className: "danger" }));
  }

  /** Types a folder's name in place: over its row, or in a new one. */
  function nameFolder(button, folder) {
    const input = h("input", { value: folder?.name ?? t("New Folder"), spellcheck: "false" });
    const line = h("div", { class: "place" }, icon("folder"), input);
    if (button) button.replaceWith(line);
    else $("#places h2").after(line);
    input.select();
    let done = false;
    const finish = attempt(async (keep) => {
      if (done) return;
      done = true;
      const name = input.value.trim();
      line.remove();
      if (keep && name && name !== folder?.name) {
        const saved = await call("folder_save", { name, id: folder?.id ?? "" }).finally(draw);
        if (!folder) place = { kind: "folder", id: saved.folder.id };
        await refresh();
        if (!folder) await go(place);
      } else draw();
    });
    input.addEventListener("blur", () => finish(true));
    input.addEventListener("keydown", (event) => {
      if (event.isComposing) return;
      if (event.key === "Enter") finish(true);
      if (event.key === "Escape") finish(false);
    });
  }

  function ask(question, action) {
    return new Promise((resolve) => {
      const dialog = h("dialog", { class: "ask" }, h("p", {}, question), h("div", {},
        h("button", { onclick: () => dialog.close() }, t("Cancel")),
        h("button", { class: "danger", onclick: () => dialog.close("yes") }, action)));
      dialog.addEventListener("close", () => {
        dialog.remove();
        resolve(dialog.returnValue === "yes");
      });
      document.body.append(dialog);
      dialog.showModal();
    });
  }

  // ---- Search -----------------------------------------------------------

  let searchTimer = 0;
  function clearSearch() {
    clearTimeout(searchTimer);
    $("#search input").value = "";
    results = null;
  }

  const search = attempt(async () => {
    const query = $("#search input").value.trim();
    await save();
    const found = query ? (await call("search", { query })).notes : null;
    if (query !== $("#search input").value.trim()) return;
    results = found;
    draw();
  });

  $("#search input").addEventListener("input", (event) => {
    if (event.isComposing) return;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(search, 150);
  });
  $("#search input").addEventListener("compositionend", search);

  // ---- Buttons and keys -------------------------------------------------

  const actions = {
    new: compose,
    folder: () => nameFolder(),
    side: () => app.classList.toggle(innerWidth <= 900 ? "over" : "folded"),
    back: () => {
      app.classList.remove("reading");
      return save();
    },
    format: formatMenu,
    check: () => editor.exec("check"),
    table: (button) => (format.table ? tableMenu(button) : editor.exec("table")),
    image: () => $("#file").click(),
    link: linkMenu,
    space: (button) => spaceMenu(button, open.id),
    more: (button) => noteMenu(button, library.notes.find((note) => note.id === open.id)),
    minimize: () => native.act("minimize"),
    maximize: () => native.act("maximize"),
    close: () => save().then(() => native.act("close")),
  };
  const labels = {
    new: "New Note", folder: "New Folder", side: "Sidebar", back: "Back", format: "Format", check: "Checklist",
    table: "Table", image: "Photo", link: "Link", more: "More", minimize: "Minimize", maximize: "Maximize", close: "Close",
  };
  document.querySelectorAll("[data-do]").forEach((button) => {
    const label = button.dataset.do === "space" ? "Workspace" : t(labels[button.dataset.do]);
    button.title = label;
    button.setAttribute("aria-label", label);
    button.addEventListener("mousedown", (event) => event.preventDefault());
    button.addEventListener("click", attempt(() => actions[button.dataset.do](button)));
  });
  $("#search input").placeholder = t("Search");
  $("#file").addEventListener("change", (event) => {
    editor.addImages([...event.target.files]);
    event.target.value = "";
  });
  $("#paper").addEventListener("mousedown", (event) => {
    if (event.target.id !== "paper" && event.target.id !== "editor") return;
    event.preventDefault();
    editor.focus();
  });

  document.addEventListener("keydown", attempt((event) => {
    const key = event.key.toLowerCase();
    if (event.ctrlKey && !event.shiftKey && !event.altKey) {
      if (key === "n") return event.preventDefault(), compose();
      if (key === "f") return event.preventDefault(), $("#search input").focus();
      if (key === "k" && open && !open.readOnly) return event.preventDefault(), linkMenu($('[data-do="link"]'));
    }
    if (key === "escape" && event.target.matches("#search input")) {
      clearSearch();
      draw();
      $("#rows").focus();
    }
    if (event.target.id !== "rows" || !open) return undefined;
    const rows = shown();
    const at = rows.findIndex((note) => note.id === open.id);
    if (key === "delete" || key === "backspace") return remove(rows[at]);
    if (key === "enter") return event.preventDefault(), editor.focus();
    if (key !== "arrowdown" && key !== "arrowup") return undefined;
    event.preventDefault();
    const next = rows[at + (key === "arrowdown" ? 1 : -1)];
    return next && show(next.id).then(() => $(".row.on").scrollIntoView({ block: "nearest" }));
  }));

  if (native) {
    app.classList.add("native");
    document.querySelectorAll(".bar").forEach((bar) => {
      const empty = (event) => !event.button && !event.target.closest("button, input");
      bar.addEventListener("mousedown", (event) => empty(event) && event.detail === 1 && native.act("move"));
      bar.addEventListener("dblclick", (event) => empty(event) && native.act("maximize"));
    });
  }

  // ---- Start ------------------------------------------------------------

  api.ready.then(attempt(async () => {
    app.classList.toggle("solo", !!solo);
    app.classList.add("empty");
    refreshSpaces().catch(() => {});
    await refresh();
    const first = solo ?? native?.first ?? (innerWidth > 620 ? shown()[0]?.id : null);
    if (first) await show(first);
    setInterval(() => document.hidden || refresh().catch(() => {}), native ? 1500 : 5000);
    window.addEventListener("focus", () => refreshSpaces().catch(() => {}));
    window.addEventListener("pagehide", save);
  }));
}());
