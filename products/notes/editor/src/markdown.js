// Notes are stored as Markdown. The editor's schema only holds what Markdown can say,
// so a note survives any number of round trips and stays readable to the Agent.
import { Schema } from "prosemirror-model";
import { tableNodes } from "prosemirror-tables";
import { MarkdownParser, MarkdownSerializer, defaultMarkdownSerializer } from "prosemirror-markdown";
import MarkdownIt from "markdown-it";
import ins from "markdown-it-ins";

const tables = tableNodes({ tableGroup: "block", cellContent: "paragraph", cellAttributes: {} });

export const schema = new Schema({
  nodes: {
    doc: { content: "block+" },
    paragraph: { group: "block", content: "inline*", parseDOM: [{ tag: "p" }], toDOM: () => ["p", 0] },
    heading: {
      group: "block", content: "inline*", defining: true, attrs: { level: { default: 1 } },
      parseDOM: [1, 2, 3, 4, 5, 6].map((n) => ({ tag: `h${n}`, attrs: { level: Math.min(n, 3) } })),
      toDOM: (node) => [`h${node.attrs.level}`, 0],
    },
    blockquote: {
      group: "block", content: "block+", defining: true,
      parseDOM: [{ tag: "blockquote" }], toDOM: () => ["blockquote", 0],
    },
    code_block: {
      group: "block", content: "text*", marks: "", code: true, defining: true,
      parseDOM: [{ tag: "pre", preserveWhitespace: "full" }], toDOM: () => ["pre", ["code", 0]],
    },
    horizontal_rule: { group: "block", parseDOM: [{ tag: "hr" }], toDOM: () => ["hr"] },
    bullet_list: { group: "block", content: "list_item+", parseDOM: [{ tag: "ul" }], toDOM: () => ["ul", 0] },
    ordered_list: {
      group: "block", content: "list_item+", attrs: { order: { default: 1 } },
      parseDOM: [{ tag: "ol", getAttrs: (dom) => ({ order: dom.start || 1 }) }],
      toDOM: (node) => ["ol", { start: node.attrs.order }, 0],
    },
    list_item: {
      content: "paragraph block*", defining: true,
      // null for an ordinary item, true or false for a checklist item.
      attrs: { checked: { default: null } },
      parseDOM: [{
        tag: "li",
        getAttrs: (dom) => ({ checked: dom.dataset.checked ? dom.dataset.checked === "true" : null }),
      }],
      toDOM: (node) => ["li", node.attrs.checked === null ? {} : { "data-checked": String(node.attrs.checked) }, 0],
    },
    table: tables.table,
    table_row: { ...tables.table_row, content: "table_cell+" },
    table_cell: { ...tables.table_cell, parseDOM: [{ tag: "td" }, { tag: "th" }] },
    text: { group: "inline" },
    image: {
      group: "inline", inline: true, draggable: true, attrs: { src: {}, alt: { default: "" } },
      parseDOM: [{ tag: "img[data-src]", getAttrs: (dom) => ({ src: dom.dataset.src, alt: dom.alt }) }],
      toDOM: (node) => ["img", { "data-src": node.attrs.src, alt: node.attrs.alt }],
    },
    hard_break: {
      group: "inline", inline: true, selectable: false,
      parseDOM: [{ tag: "br" }], toDOM: () => ["br"],
    },
  },
  marks: {
    link: {
      inclusive: false, attrs: { href: {} },
      parseDOM: [{ tag: "a[href]", getAttrs: (dom) => ({ href: dom.getAttribute("href") }) }],
      toDOM: (mark) => ["a", { href: mark.attrs.href, title: mark.attrs.href }, 0],
    },
    strong: {
      parseDOM: [{ tag: "strong" }, { tag: "b" }, { style: "font-weight", getAttrs: (v) => /^(bold|[6-9]00)$/.test(v) && null }],
      toDOM: () => ["strong", 0],
    },
    em: { parseDOM: [{ tag: "em" }, { tag: "i" }, { style: "font-style=italic" }], toDOM: () => ["em", 0] },
    underline: { parseDOM: [{ tag: "u" }, { tag: "ins" }], toDOM: () => ["u", 0] },
    strike: { parseDOM: [{ tag: "s" }, { tag: "del" }, { tag: "strike" }], toDOM: () => ["s", 0] },
    code: { code: true, parseDOM: [{ tag: "code" }], toDOM: () => ["code", 0] },
  },
});

const md = new MarkdownIt({ html: false, linkify: true }).use(ins).disable(["code", "lheading", "reference"]);
md.linkify.set({ fuzzyLink: false, fuzzyEmail: false });

md.core.ruler.before("inline", "blank_line", (state) => {
  for (const token of state.tokens) if (token.content === "\u00a0") token.content = "";
});
md.core.ruler.before("inline", "checklist", (state) => {
  state.tokens.forEach((token, i) => {
    const paragraph = state.tokens[i + 1];
    const inline = state.tokens[i + 2];
    if (token.type !== "list_item_open" || paragraph?.type !== "paragraph_open") return;
    const box = /^\[([ xX])\](?:\s+|$)/.exec(inline.content);
    if (!box) return;
    token.meta = { checked: box[1] !== " " };
    inline.content = inline.content.slice(box[0].length);
  });
});
md.core.ruler.after("inline", "cells", (state) => {
  state.tokens = state.tokens.flatMap((token) => {
    if (/^t[hd]_open$/.test(token.type)) return [token, new state.Token("paragraph_open", "p", 1)];
    if (/^t[hd]_close$/.test(token.type)) return [new state.Token("paragraph_close", "p", -1), token];
    return [token];
  });
});
md.inline.ruler.before("html_inline", "br", (state, silent) => {
  const tag = /^<br\s*\/?>/i.exec(state.src.slice(state.pos, state.pos + 8));
  if (!tag) return false;
  if (!silent) state.push("hardbreak", "br", 0);
  state.pos += tag[0].length;
  return true;
});

const parser = new MarkdownParser(schema, md, {
  paragraph: { block: "paragraph" },
  heading: { block: "heading", getAttrs: (token) => ({ level: Math.min(+token.tag.slice(1), 3) }) },
  blockquote: { block: "blockquote" },
  fence: { block: "code_block", noCloseToken: true },
  hr: { node: "horizontal_rule" },
  bullet_list: { block: "bullet_list" },
  ordered_list: { block: "ordered_list", getAttrs: (token) => ({ order: +token.attrGet("start") || 1 }) },
  list_item: { block: "list_item", getAttrs: (token) => ({ checked: token.meta?.checked ?? null }) },
  table: { block: "table" },
  thead: { ignore: true },
  tbody: { ignore: true },
  tr: { block: "table_row" },
  th: { block: "table_cell" },
  td: { block: "table_cell" },
  image: { node: "image", getAttrs: (token) => ({ src: token.attrGet("src"), alt: token.content }) },
  hardbreak: { node: "hard_break" },
  softbreak: { node: "hard_break" },
  link: { mark: "link", getAttrs: (token) => ({ href: token.attrGet("href") }) },
  strong: { mark: "strong" },
  em: { mark: "em" },
  ins: { mark: "underline" },
  s: { mark: "strike" },
  code_inline: { mark: "code", noCloseToken: true },
});

const base = defaultMarkdownSerializer;
const serializer = new MarkdownSerializer({
  ...base.nodes,
  // Markdown drops blank lines and leading spaces: a blank line is kept as a
  // no-break space, and the first leading space as an entity.
  paragraph(state, node, parent) {
    const lead = /^[ \t]/.exec(node.firstChild?.text ?? "");
    if (!node.childCount && parent.type === schema.nodes.doc) state.write("\u00a0");
    if (lead) state.write(`&#${lead[0].charCodeAt(0)};`);
    state.renderInline(lead ? node.cut(1) : node);
    state.closeBlock(node);
  },
  bullet_list(state, node) {
    state.renderList(node, "  ", (i) => {
      const { checked } = node.child(i).attrs;
      if (checked === null) return "- ";
      return checked ? "- [x] " : "- [ ] ";
    });
  },
  ordered_list(state, node) {
    // Only a list that starts at 1 may follow a line of text directly.
    if (node.attrs.order !== 1) state.flushClose(2);
    base.nodes.ordered_list(state, node);
  },
  table(state, node) {
    node.forEach((row, _, i) => {
      const cells = [];
      row.forEach((cell) => {
        cells.push(serializer.serialize(cell).replace(/\\\n/g, "<br>").replace(/\|/g, "\\|"));
      });
      state.write(`| ${cells.join(" | ")} |`);
      state.ensureNewLine();
      if (i) return;
      state.write(`|${" --- |".repeat(row.childCount)}`);
      state.ensureNewLine();
    });
    state.closeBlock(node);
  },
  text(state, node, parent, index) {
    const afterBreak = index && parent.child(index - 1).type === schema.nodes.hard_break;
    if (afterBreak && !state.inAutolink) state.text(state.esc(node.text, true), false);
    else base.nodes.text(state, node, parent, index);
  },
}, {
  ...base.marks,
  underline: { open: "++", close: "++", mixable: true, expelEnclosingWhitespace: true },
  strike: { open: "~~", close: "~~", mixable: true, expelEnclosingWhitespace: true },
}, {
  tightLists: true,
  // Entities, "++", a literal <br> and "1)" would otherwise come back as markup.
  escapeExtraCharacters: /&(?=#?\w+;)|\+(?=\+)|<(?=br)|(?<=^\d{1,9})\)(?=\s|$)/g,
});

export function parse(markdown) {
  if (!markdown.trim()) return schema.node("doc", null, [schema.node("heading", { level: 1 })]);
  return parser.parse(markdown);
}

export function serialize(doc) {
  return serializer.serialize(doc).replace(/(\n*\u00a0)+$/, "").replace(/^#+ $/, "");
}
