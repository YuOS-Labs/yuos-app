// node build.mjs                    -> ../web/editor.{js,css} and the bundled licenses
// node build.mjs --phone <file.ts>  -> also the editor as one page for the phone's web view
import { build } from "esbuild";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";

const at = (path) => new URL(path, import.meta.url);
const bundle = async (entry) => (await build({
  entryPoints: [at(entry).pathname], bundle: true, minify: true, format: "iife", globalName: "NotesEditor",
  target: ["chrome116", "safari16.4"], charset: "ascii", write: false,
})).outputFiles[0].text;

const css = readFileSync(at("src/editor.css"), "utf8");
writeFileSync(at("../web/editor.js"), await bundle("src/editor.js"));
writeFileSync(at("../web/editor.css"), css);

const lock = JSON.parse(readFileSync(at("package-lock.json"), "utf8"));
const licenses = Object.entries(lock.packages)
  .filter(([path, info]) => path && !info.dev && existsSync(at(`${path}/`)))
  .map(([path, info]) => {
    const file = readdirSync(at(`${path}/`)).find((name) => /^licen[sc]e/i.test(name));
    if (!file) throw new Error(`${path} has no license file`);
    return `${path.replace("node_modules/", "")} ${info.version}\n\n${readFileSync(at(`${path}/${file}`), "utf8").trim()}\n`;
  });
writeFileSync(at("../web/editor-licenses.txt"), licenses.join(`\n${"-".repeat(72)}\n\n`));

const phone = process.argv.indexOf("--phone");
if (phone > 0) {
  const script = (await bundle("src/phone.js")).replaceAll("</script", "<\\/script");
  const html = readFileSync(at("src/phone.html"), "utf8")
    .replace("/*css*/", () => css).replace("/*js*/", () => script);
  writeFileSync(
    process.argv[phone + 1],
    `// Built in yuos-app: products/notes/editor/build.mjs --phone <this file>\nexport default ${JSON.stringify(html)};\n`,
  );
}
