// The phone shows the editor in a web view (an iframe in its browser build) and
// exchanges JSON messages with it. The editor's own requests are answered by id.
import { create } from "./editor.js";

const post = (message) => {
  const text = JSON.stringify(message);
  if (window.ReactNativeWebView) window.ReactNativeWebView.postMessage(text);
  else window.parent.postMessage(text, "*");
};

const waiting = new Map();
let sequence = 0;
const ask = (type, value) => new Promise((resolve, reject) => {
  const id = ++sequence;
  waiting.set(id, { resolve, reject });
  post({ type, id, value });
});

const editor = create(document.body, {
  change: () => post({ type: "change", value: editor.get() }),
  state: (value) => post({ type: "state", value }),
  openLink: (value) => post({ type: "link", value }),
  fail: (error) => post({ type: "fail", value: String(error?.message ?? error) }),
  loadImage: (id) => ask("loadImage", id),
  saveImage: (picture) => ask("saveImage", picture),
});

window.receive = (message) => {
  if (message.type === "set") {
    editor.set(message.value, message);
    if (message.focus) editor.focus();
  } else if (message.type === "theme") document.documentElement.dataset.theme = message.value;
  else if (message.type === "exec") editor.exec(message.name, message.arg);
  else if (message.type === "image") {
    fetch(message.value).then((response) => response.blob()).then((file) => editor.addImages([file]));
  } else if (message.type === "blur") document.activeElement.blur();
  else if (message.type === "answer") {
    const { resolve, reject } = waiting.get(message.id);
    waiting.delete(message.id);
    if (message.error) reject(new Error(message.error));
    else resolve(message.value);
  }
};
window.addEventListener("message", (event) => {
  if (typeof event.data === "string") window.receive(JSON.parse(event.data));
});
document.addEventListener("focusin", () => post({ type: "focus", value: true }));
document.addEventListener("focusout", () => post({ type: "focus", value: false }));
post({ type: "ready" });
