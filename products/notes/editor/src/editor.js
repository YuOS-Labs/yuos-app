import { EditorState, Plugin, TextSelection } from "prosemirror-state";
import { EditorView } from "prosemirror-view";
import { baseKeymap, setBlockType, toggleMark, wrapIn, lift, chainCommands } from "prosemirror-commands";
import { keymap } from "prosemirror-keymap";
import { history, redo, undo, redoDepth, undoDepth } from "prosemirror-history";
import { InputRule, inputRules, textblockTypeInputRule, wrappingInputRule } from "prosemirror-inputrules";
import { liftListItem, sinkListItem, splitListItem, wrapInList } from "prosemirror-schema-list";
import {
  addColumnAfter, addRowAfter, deleteColumn, deleteRow, deleteTable, goToNextCell, isInTable, tableEditing,
} from "prosemirror-tables";
import { parse, schema, serialize } from "./markdown.js";

const { nodes, marks } = schema;
const URL_TEXT = /^https?:\/\/\S+$/;
const HEADINGS = ["title", "heading", "subheading"];
// One App call carries at most 1 MiB, and base64 adds a third.
const MAX_IMAGE_BYTES = 640 * 1024;

function ancestor(state, type) {
  const { $from } = state.selection;
  for (let depth = $from.depth; depth > 0; depth--) {
    if ($from.node(depth).type === type) return { node: $from.node(depth), pos: $from.before(depth), depth };
  }
  return null;
}

function currentList(state) {
  const item = ancestor(state, nodes.list_item);
  if (!item) return null;
  const { $from } = state.selection;
  const list = $from.node(item.depth - 1);
  let kind = list.type === nodes.ordered_list ? "ordered" : "bullet";
  if (item.node.attrs.checked !== null) kind = "check";
  return { kind, list, pos: $from.before(item.depth - 1) };
}

function leaveList(view) {
  while (currentList(view.state) && liftListItem(nodes.list_item)(view.state, view.dispatch));
}

function setBlock(view, name) {
  leaveList(view);
  if (name === "quote") {
    if (ancestor(view.state, nodes.blockquote)) lift(view.state, view.dispatch);
    else wrapIn(nodes.blockquote)(view.state, view.dispatch);
  } else if (HEADINGS.includes(name)) {
    setBlockType(nodes.heading, { level: HEADINGS.indexOf(name) + 1 })(view.state, view.dispatch);
  } else setBlockType(name === "mono" ? nodes.code_block : nodes.paragraph)(view.state, view.dispatch);
}

function toggleList(view, kind) {
  const current = currentList(view.state);
  if (current?.kind === kind) {
    leaveList(view);
    return;
  }
  const type = kind === "ordered" ? nodes.ordered_list : nodes.bullet_list;
  if (!current) {
    setBlockType(nodes.paragraph)(view.state, view.dispatch);
    wrapInList(type)(view.state, view.dispatch);
  }
  const target = currentList(view.state);
  if (!target) return;
  const tr = view.state.tr.setNodeMarkup(target.pos, type);
  target.list.forEach((item, offset) => {
    tr.setNodeMarkup(target.pos + 1 + offset, null, { checked: kind === "check" ? false : null });
  });
  view.dispatch(tr);
}

function setLink(view, href) {
  const { state } = view;
  const { from, to, empty, $from } = state.selection;
  if (!href) {
    toggleMark(marks.link)(state, view.dispatch);
    return;
  }
  const mark = marks.link.create({ href });
  view.dispatch(empty
    ? state.tr.insert(from, schema.text(href, mark.addToSet($from.marks())))
    : state.tr.removeMark(from, to, marks.link).addMark(from, to, mark));
}

function insertTable(view) {
  const row = () => nodes.table_row.create(null, [nodes.table_cell.createAndFill(), nodes.table_cell.createAndFill()]);
  const { state } = view;
  const { $from } = state.selection;
  const blank = $from.depth === 1 && $from.parent.type === nodes.paragraph && !$from.parent.childCount;
  const at = blank ? $from.before(1) : $from.after(1);
  const table = nodes.table.create(null, [row(), row()]);
  const tr = blank ? state.tr.replaceWith(at, $from.after(1), table) : state.tr.insert(at, table);
  view.dispatch(tr.setSelection(TextSelection.near(tr.doc.resolve(at + 3))).scrollIntoView());
}

const splitItem = (state, dispatch) => {
  const item = ancestor(state, nodes.list_item);
  if (!item) return false;
  if (!state.selection.$from.parent.childCount) return liftListItem(nodes.list_item)(state, dispatch);
  return splitListItem(nodes.list_item, { checked: item.node.attrs.checked === null ? null : false })(state, dispatch);
};

const atStart = (state) => state.selection.empty && state.selection.$from.parentOffset === 0;
const liftAtStart = (state, dispatch) => atStart(state) && liftListItem(nodes.list_item)(state, dispatch);
const plainAtStart = (state, dispatch) =>
  atStart(state)
  && [nodes.heading, nodes.code_block].includes(state.selection.$from.parent.type)
  && setBlockType(nodes.paragraph)(state, dispatch);

const breakLine = (state, dispatch) => {
  dispatch?.(state.tr.replaceSelectionWith(nodes.hard_break.create()).scrollIntoView());
  return true;
};

const typing = inputRules({
  rules: [
    textblockTypeInputRule(/^(#{1,3})\s$/, nodes.heading, (match) => ({ level: match[1].length })),
    textblockTypeInputRule(/^```$/, nodes.code_block),
    wrappingInputRule(/^\s*>\s$/, nodes.blockquote),
    wrappingInputRule(/^\s*(\d+)\.\s$/, nodes.ordered_list, (match) => ({ order: +match[1] })),
    new InputRule(/^\s*(\[ ?\]|\[x\]|[-*+])\s$/, (state, match, start, end) => {
      const checked = match[1][0] === "[" ? match[1] === "[x]" : null;
      const item = ancestor(state, nodes.list_item);
      if (item && checked === null) return null;
      const tr = state.tr.delete(start, end);
      if (item) return tr.setNodeMarkup(item.pos, null, { checked });
      tr.setBlockType(start, start, nodes.paragraph);
      return tr.wrap(tr.doc.resolve(start).blockRange(), [
        { type: nodes.bullet_list }, { type: nodes.list_item, attrs: { checked } },
      ]);
    }),
    new InputRule(/(https?:\/\/\S+)\s$/, (state, match, start, end) => {
      const to = start + match[1].length;
      if (state.doc.rangeHasMark(start, to, marks.link)) return null;
      return state.tr.addMark(start, to, marks.link.create({ href: match[1] })).insertText(match[0].slice(-1), end);
    }),
  ],
});

// Leaves somewhere to type below a table, quote or code block that ends the note.
const trailingLine = new Plugin({
  appendTransaction(_transactions, _before, state) {
    const last = state.doc.lastChild.type;
    if ([nodes.paragraph, nodes.heading, nodes.bullet_list, nodes.ordered_list].includes(last)) return null;
    return state.tr.insert(state.doc.content.size, nodes.paragraph.create());
  },
});

function itemView(node, view, getPos) {
  const dom = document.createElement("li");
  if (node.attrs.checked === null) {
    return { dom, contentDOM: dom, update: (next) => next.type === nodes.list_item && next.attrs.checked === null };
  }
  const box = document.createElement("span");
  const contentDOM = document.createElement("div");
  box.className = "note-check";
  box.contentEditable = "false";
  box.setAttribute("role", "checkbox");
  dom.append(box, contentDOM);
  const show = (checked) => {
    dom.dataset.checked = checked;
    box.setAttribute("aria-checked", checked);
  };
  show(node.attrs.checked);
  box.addEventListener("mousedown", (event) => event.preventDefault());
  box.addEventListener("click", () => {
    if (view.editable) {
      view.dispatch(view.state.tr.setNodeMarkup(getPos(), null, { checked: dom.dataset.checked !== "true" }));
    }
  });
  return {
    dom,
    contentDOM,
    update(next) {
      if (next.type !== nodes.list_item || next.attrs.checked === null) return false;
      show(next.attrs.checked);
      return true;
    },
    ignoreMutation: (mutation) => !contentDOM.contains(mutation.target),
  };
}

function jpeg(bitmap, width, height, crop, quality) {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));
  const context = canvas.getContext("2d");
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(bitmap, crop.x, crop.y, crop.width, crop.height, 0, 0, canvas.width, canvas.height);
  const url = canvas.toDataURL("image/jpeg", quality);
  return url.slice(url.indexOf(",") + 1);
}

async function picture(file) {
  const bitmap = await createImageBitmap(file);
  const { width, height } = bitmap;
  const edge = Math.min(width, height);
  const thumb = jpeg(bitmap, 128, 128, { x: (width - edge) / 2, y: (height - edge) / 2, width: edge, height: edge }, 0.8);
  for (let side = 1600, quality = 0.85; ; side *= 0.75, quality = Math.max(0.6, quality - 0.1)) {
    const scale = Math.min(1, side / Math.max(width, height));
    const data = jpeg(bitmap, width * scale, height * scale, { x: 0, y: 0, width, height }, quality);
    if (data.length * 0.75 <= MAX_IMAGE_BYTES) return { data, thumb };
  }
}

/**
 * host: { change(), state(state), openLink(href), fail(error),
 *         loadImage(id) -> data URL, saveImage({ data, thumb } as base64 JPEG) -> id }
 */
export function create(mount, host) {
  let editable = true;
  const images = new Map();

  function imageView(node) {
    const dom = document.createElement("img");
    dom.alt = node.attrs.alt;
    dom.dataset.src = node.attrs.src;
    const id = /^image:(.+)$/.exec(node.attrs.src)?.[1];
    if (id) {
      if (!images.has(id)) images.set(id, host.loadImage(id));
      images.get(id).then((url) => { dom.src = url; }, () => images.delete(id));
    }
    return { dom };
  }

  function insertImage(id) {
    const image = nodes.image.create({ src: `image:${id}` });
    view.dispatch(view.state.tr.replaceSelectionWith(image, false).scrollIntoView());
  }

  async function addImages(files) {
    try {
      for (const file of files) insertImage(await host.saveImage(await picture(file)));
    } catch (error) {
      host.fail(error);
    }
  }

  const imageFiles = (transfer) => [...(transfer?.files ?? [])].filter((file) => file.type.startsWith("image/"));
  const run = (name) => () => {
    exec(name);
    return true;
  };

  const plugins = [
    typing,
    keymap({
      "Mod-z": undo, "Mod-y": redo, "Shift-Mod-z": redo,
      "Mod-b": toggleMark(marks.strong), "Mod-i": toggleMark(marks.em), "Mod-u": toggleMark(marks.underline),
      "Shift-Mod-x": toggleMark(marks.strike),
      "Shift-Mod-t": run("title"), "Shift-Mod-h": run("heading"), "Shift-Mod-j": run("subheading"),
      "Shift-Mod-b": run("body"), "Shift-Mod-m": run("mono"),
      "Shift-Mod-l": run("check"), "Shift-Mod-7": run("bullet"), "Shift-Mod-9": run("ordered"),
      Enter: chainCommands(
        (state, dispatch) => isInTable(state) && breakLine(state, dispatch),
        splitItem,
      ),
      "Shift-Enter": breakLine,
      Backspace: chainCommands(liftAtStart, plainAtStart),
      Tab: chainCommands(
        goToNextCell(1),
        (state, dispatch) => isInTable(state) && addRowAfter(state, dispatch)
          && goToNextCell(1)(view.state, view.dispatch),
        sinkListItem(nodes.list_item),
        (state, dispatch) => {
          if (!ancestor(state, nodes.list_item)) dispatch(state.tr.insertText("\t"));
          return true;
        },
      ),
      "Shift-Tab": chainCommands(goToNextCell(-1), liftListItem(nodes.list_item), () => true),
    }),
    keymap(baseKeymap),
    history(),
    tableEditing(),
    trailingLine,
  ];

  const load = (markdown) => EditorState.create({ doc: parse(markdown), plugins });

  const view = new EditorView(mount, {
    state: load(""),
    attributes: { class: "note", spellcheck: "false" },
    editable: () => editable,
    nodeViews: { list_item: itemView, image: imageView },
    dispatchTransaction(tr) {
      view.updateState(view.state.apply(tr));
      if (tr.docChanged) host.change();
      report();
    },
    handleClick(_view, _pos, event) {
      const link = event.target.closest("a");
      if (!link || event.button) return false;
      host.openLink(link.getAttribute("href"));
      return true;
    },
    handlePaste(_view, event) {
      const files = imageFiles(event.clipboardData);
      const text = event.clipboardData?.getData("text/plain").trim() ?? "";
      if (files.length) addImages(files);
      else if (URL_TEXT.test(text)) setLink(view, text);
      else return false;
      return true;
    },
    handleDrop(_view, event) {
      const files = imageFiles(event.dataTransfer);
      if (!files.length) return false;
      const at = view.posAtCoords({ left: event.clientX, top: event.clientY });
      if (at) view.dispatch(view.state.tr.setSelection(TextSelection.near(view.state.doc.resolve(at.pos))));
      addImages(files);
      return true;
    },
  });

  function active(mark) {
    const { from, to, empty, $from } = view.state.selection;
    if (empty) return !!mark.isInSet(view.state.storedMarks ?? $from.marks());
    return view.state.doc.rangeHasMark(from, to, mark);
  }

  function block(state) {
    const { parent } = state.selection.$from;
    if (parent.type === nodes.heading) return HEADINGS[parent.attrs.level - 1];
    if (parent.type === nodes.code_block) return "mono";
    return ancestor(state, nodes.blockquote) ? "quote" : "body";
  }

  function report() {
    const { state } = view;
    host.state({
      block: block(state),
      list: currentList(state)?.kind ?? null,
      bold: active(marks.strong),
      italic: active(marks.em),
      underline: active(marks.underline),
      strike: active(marks.strike),
      link: active(marks.link),
      table: isInTable(state),
      undo: undoDepth(state) > 0,
      redo: redoDepth(state) > 0,
    });
  }

  const commands = {
    bold: toggleMark(marks.strong), italic: toggleMark(marks.em),
    underline: toggleMark(marks.underline), strike: toggleMark(marks.strike),
    indent: sinkListItem(nodes.list_item), outdent: liftListItem(nodes.list_item),
    undo, redo,
    rowAdd: addRowAfter, columnAdd: addColumnAfter,
    rowDelete: deleteRow, columnDelete: deleteColumn, tableDelete: deleteTable,
  };

  function exec(name, arg) {
    if (commands[name]) commands[name](view.state, view.dispatch, view);
    else if (["bullet", "ordered", "check"].includes(name)) toggleList(view, name);
    else if (name === "table") insertTable(view);
    else if (name === "link") setLink(view, arg);
    else setBlock(view, name);
    view.focus();
  }

  return {
    exec,
    addImages,
    focus: () => view.focus(),
    get: () => serialize(view.state.doc),
    /** Shows a note; `keep` leaves the caret in place when the open note changed elsewhere. */
    set(markdown, { keep = false, readOnly = false } = {}) {
      editable = !readOnly;
      let state = load(markdown);
      const at = keep
        ? Math.min(view.state.selection.from, state.doc.content.size)
        : state.doc.firstChild.nodeSize - 1;
      state = state.apply(state.tr.setSelection(TextSelection.near(state.doc.resolve(at), -1)));
      view.updateState(state);
      report();
    },
  };
}

export { parse, serialize };
