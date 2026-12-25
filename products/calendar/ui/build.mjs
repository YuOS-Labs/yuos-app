// node build.mjs [--watch]  -> ../web/app.{js,css}, the font and the bundled licenses
import { context } from "esbuild";
import { copyFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";

const at = (path) => new URL(path, import.meta.url);
const watch = process.argv.includes("--watch");

const bundle = await context({
  entryPoints: [{ in: at("src/main.tsx").pathname, out: "app" }],
  outdir: at("../web").pathname,
  bundle: true,
  minify: !watch,
  jsx: "automatic",
  target: ["chrome116", "safari17"],
  define: { "process.env.NODE_ENV": '"production"' },
  external: ["*.woff2"],
  logLevel: "info",
});

copyFileSync(at("node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2"), at("../web/geist.woff2"));

const lock = JSON.parse(readFileSync(at("package-lock.json"), "utf8"));
const licenses = Object.entries(lock.packages)
  .filter(([path, info]) => path && !info.dev && existsSync(at(`${path}/`)))
  .map(([path, info]) => {
    const file = readdirSync(at(`${path}/`)).find((name) => /^licen[sc]e/i.test(name));
    if (!file) throw new Error(`${path} has no license file`);
    return `${path.replace("node_modules/", "")} ${info.version}\n\n${readFileSync(at(`${path}/${file}`), "utf8").trim()}\n`;
  });
writeFileSync(at("../web/licenses.txt"), licenses.join(`\n${"-".repeat(72)}\n\n`));

if (watch) await bundle.watch();
else {
  await bundle.rebuild();
  await bundle.dispose();
}
