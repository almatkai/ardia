#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const USAGE = `usage: node scripts/build-easel.mjs [--out <dir>] [--force]

Bundles packages/easel (Excalidraw) into an unpacked component extension.
--out    where to write it; default: target/gpui-easel
--force  build even when nothing changed`;

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const source = join(root, "packages", "easel");
const args = process.argv.slice(2);
if (args.includes("--help") || args.includes("-h")) {
  console.log(USAGE);
  process.exit(0);
}
const outAt = args.indexOf("--out");
if (outAt >= 0 && !args[outAt + 1]) {
  console.error(USAGE);
  process.exit(64);
}
const out = outAt >= 0 ? resolve(args[outAt + 1]) : join(root, "target", "gpui-easel");
const stamp = `${out}.fingerprint`;

const filesIn = (dir) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name));

function fingerprint() {
  const hash = createHash("sha256");
  const inputs = [
    fileURLToPath(import.meta.url),
    join(source, "package-lock.json"),
    join(source, "tsconfig.json"),
    ...filesIn(join(source, "src")),
    ...filesIn(join(source, "static")),
  ];
  for (const path of inputs.sort()) {
    hash.update(relative(root, path).replaceAll("\\", "/")).update("\0").update(readFileSync(path)).update("\0");
  }
  return hash.digest("hex");
}

const wanted = fingerprint();
if (!args.includes("--force") && existsSync(join(out, "manifest.json")) && existsSync(stamp) && readFileSync(stamp, "utf8") === wanted) {
  process.exit(0);
}

const installed = join(source, "node_modules", ".easel-lock");
const lock = createHash("sha256").update(readFileSync(join(source, "package-lock.json"))).digest("hex");
if (!existsSync(installed) || readFileSync(installed, "utf8") !== lock) {
  const npm = process.platform === "win32" ? "npm.cmd" : "npm";
  const run = spawnSync(npm, ["ci", "--ignore-scripts", "--no-audit", "--no-fund"], { cwd: source, stdio: "inherit", shell: process.platform === "win32" });
  if (run.status !== 0) {
    console.error("build-easel: npm ci failed");
    process.exit(run.status ?? 1);
  }
  writeFileSync(installed, lock);
}

const FALLBACK = /`https:\/\/esm\.sh\/.{0,200}?\/dist\/prod\/`/g;
const localFonts = {
  name: "local-fonts",
  setup(hooks) {
    let swapped = 0;
    hooks.onLoad({ filter: /@excalidraw[\\/]excalidraw[\\/]dist[\\/]prod[\\/][^\\/]+\.js$/ }, ({ path }) => {
      const contents = readFileSync(path, "utf8").replace(FALLBACK, () => {
        swapped += 1;
        return "window.EXCALIDRAW_ASSET_PATH";
      });
      return { contents, loader: "js" };
    });
    hooks.onEnd(() => (swapped > 0 ? null : { errors: [{ text: "Excalidraw's font CDN address wasn't found, so it can't be replaced" }] }));
  },
};

const { build } = createRequire(join(source, "package.json"))("esbuild");
rmSync(out, { recursive: true, force: true });
rmSync(stamp, { force: true });
mkdirSync(out, { recursive: true });
await build({
  absWorkingDir: source,
  entryPoints: { easel: "src/main.tsx" },
  outdir: out,
  bundle: true,
  splitting: true,
  format: "esm",
  target: "chrome140",
  minify: true,
  conditions: ["production"],
  define: { "process.env.NODE_ENV": '"production"', "process.env.IS_PREACT": '"false"' },
  jsx: "automatic",
  chunkNames: "chunks/[name]-[hash]",
  external: ["*.woff2"],
  plugins: [localFonts],
  legalComments: "linked",
  logLevel: "warning",
});
const excalidraw = join(source, "node_modules", "@excalidraw", "excalidraw", "dist", "prod");
cpSync(join(excalidraw, "fonts"), join(out, "fonts"), { recursive: true });
const styles = ["easel.css"].map((name) => readFileSync(join(source, "src", name), "utf8"));
writeFileSync(join(out, "easel.css"), [readFileSync(join(excalidraw, "index.css"), "utf8"), ...styles].join("\n"));
cpSync(join(source, "static"), out, { recursive: true });
cpSync(join(root, "third_party", "excalidraw", "LICENSE"), join(out, "LICENSE.txt"));
writeFileSync(stamp, wanted);
