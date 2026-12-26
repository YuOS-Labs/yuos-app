// node emoji.mjs  -> emoji.json: [emoji, group, English words, Chinese words] of every emoji that Noto Color Emoji has, from emojibase
import { readFileSync, writeFileSync } from "node:fs";

const read = (path) => JSON.parse(readFileSync(new URL(`../../../shared/ui/node_modules/emojibase-data/${path}`, import.meta.url), "utf8"));
const words = ({ label, tags = [] }) => [...new Set([label, ...tags])].join(" ");
const chinese = new Map(read("zh/data.json").map((emoji) => [emoji.hexcode, words(emoji)]));
const all = read("en/data.json").filter(({ group, version }) => group !== undefined && group !== 2 && version < 17).sort((a, b) => a.order - b.order);
writeFileSync(new URL("emoji.json", import.meta.url), `[\n${all.map((emoji) => JSON.stringify([emoji.emoji, emoji.group, words(emoji), chinese.get(emoji.hexcode) ?? ""])).join(",\n")}\n]\n`);
