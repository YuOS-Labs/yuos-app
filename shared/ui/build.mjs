// node build.mjs PRODUCT... [--watch]
// Builds products/PRODUCT/ui/main.tsx beside the index.html of its page, with the font and the bundled licenses.
import { context } from "esbuild";
import { copyFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";

const at = (path) => new URL(path, import.meta.url).pathname;
const watch = process.argv.includes("--watch");
const products = process.argv.slice(2).filter((argument) => !argument.startsWith("--"));

const lock = JSON.parse(readFileSync(at("package-lock.json"), "utf8"));
const licenses = Object.entries(lock.packages)
  .filter(([path, info]) => path && !info.dev && existsSync(at(`${path}/`)))
  .map(([path, info]) => {
    const file = readdirSync(at(`${path}/`)).find((name) => /^licen[sc]e/i.test(name));
    if (!file) throw new Error(`${path} has no license file`);
    return `${path.replace("node_modules/", "")} ${info.version}\n\n${readFileSync(at(`${path}/${file}`), "utf8").trim()}\n`;
  })
  .join(`\n${"-".repeat(72)}\n\n`);

for (const product of products) {
  const root = at(`../../products/${product}`);
  // A page that only makes sense in its window lies with the window's program.
  const page = [`${root}/web`, `${root}/native/yuos-${product}/web`].find((folder) => existsSync(`${folder}/index.html`));
  if (!page) throw new Error(`${product} has no index.html`);
  const bundle = await context({
    entryPoints: [{ in: `${root}/ui/main.tsx`, out: "app" }],
    outdir: page,
    bundle: true,
    minify: !watch,
    jsx: "automatic",
    target: ["chrome116", "safari17"],
    alias: { "@yuos/ui": at("kit.tsx") },
    nodePaths: [at("node_modules")],
    define: { "process.env.NODE_ENV": '"production"' },
    external: ["*.woff2"],
    logLevel: "info",
  });
  copyFileSync(at("node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2"), `${page}/geist.woff2`);
  writeFileSync(`${page}/licenses.txt`, licenses);
  if (watch) await bundle.watch();
  else {
    await bundle.rebuild();
    await bundle.dispose();
  }
}
