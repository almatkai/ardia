import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const packer = join(root, "scripts/release/ardios-plugin-pack.py");
const pinTool = join(root, "scripts/release/official-plugins.py");
const release = "https://github.com/almatkai/ardia/releases/download/demo-v0.1.0";

function python(script, args) {
  return spawnSync("python3", ["-I", script, ...args], {
    encoding: "utf8",
    env: { ...process.env, COPYFILE_DISABLE: "1" },
  });
}

function write(base, files) {
  for (const [path, text] of Object.entries(files)) {
    const file = join(base, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
}

function demo(manifest = {}) {
  const scratch = mkdtempSync(join(tmpdir(), "ardios-pack-"));
  const folder = join(scratch, "demo");
  write(folder, {
    "plugin.json": JSON.stringify({ manifest: 3, id: "demo", name: "Demo", version: "0.1.0", main: "src/main.ts", ...manifest }),
    "src/main.ts": "export {};\n",
    "src/panel.tsx": "export default () => null;\n",
    "src/x.test.ts": "throw new Error();\n",
    "test/a.test.ts": "throw new Error();\n",
    "mock/m.sh": "exit 1\n",
    ".DS_Store": "junk",
    "node_modules/n.js": "junk",
  });
  return { scratch, folder };
}

function pack(folder, out) {
  const result = python(packer, [folder, out]);
  assert.equal(result.status, 0, result.stderr);
  const [path, sha] = result.stdout.trim().split(" ");
  return { path, sha };
}

function pinFile(scratch, extra = {}) {
  const pin = join(scratch, "pin.json");
  writeFileSync(
    pin,
    JSON.stringify({
      version: 1,
      plugins: [
        {
          manifest: 3,
          name: "demo",
          title: "Demo",
          blurb: "A demo.",
          icon: "sparkles",
          version: "0.1.0",
          release,
          installsOff: true,
          artifacts: { any: { file: "demo-plugin-0.1.0-any.tar.gz", sha256: null } },
          ...extra,
        },
      ],
    }),
  );
  return pin;
}

test("packing the same folder twice gives the same archive", () => {
  const { scratch, folder } = demo();
  const first = pack(folder, join(scratch, "one"));
  const second = pack(folder, join(scratch, "two"));
  assert.match(first.path, /demo-plugin-0\.1\.0-any\.tar\.gz$/);
  assert.equal(first.sha, second.sha);
  const listing = spawnSync("tar", ["-tzf", first.path], { encoding: "utf8" });
  assert.equal(listing.status, 0, listing.stderr);
  assert.deepEqual(listing.stdout.trim().split("\n"), [
    "demo/",
    "demo/plugin.json",
    "demo/src/",
    "demo/src/main.ts",
    "demo/src/panel.tsx",
  ]);
});

test("a plugin that declares programs is refused", () => {
  const { scratch, folder } = demo({ contributes: { programs: [{ name: "x", path: "bin/x" }] } });
  const result = python(packer, [folder, join(scratch, "out")]);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /programs/);
});

test("a packed plugin pins as any from a local folder", () => {
  const { scratch, folder } = demo();
  const out = join(scratch, "out");
  const { sha } = pack(folder, out);
  const pin = pinFile(scratch);
  const result = python(pinTool, ["--pin", pin, "--from", out, "pin-artifact", "demo", "any", "0.1.0", release]);
  assert.equal(result.status, 0, result.stderr);
  const pinned = JSON.parse(readFileSync(pin, "utf8")).plugins[0].artifacts.any;
  assert.equal(pinned.sha256, sha);
});

test("the any layout check refuses programs", () => {
  const scratch = mkdtempSync(join(tmpdir(), "ardios-pack-"));
  const out = join(scratch, "out");
  mkdirSync(out);
  write(join(scratch, "src/demo"), {
    "plugin.json": JSON.stringify({
      manifest: 3,
      id: "demo",
      name: "Demo",
      version: "0.1.0",
      contributes: { programs: [{ name: "x", path: "bin/x" }] },
    }),
  });
  const tar = spawnSync("tar", ["-czf", join(out, "demo-plugin-0.1.0-any.tar.gz"), "-C", join(scratch, "src"), "demo"], {
    encoding: "utf8",
    env: { ...process.env, COPYFILE_DISABLE: "1" },
  });
  assert.equal(tar.status, 0, tar.stderr);
  const result = python(pinTool, ["--pin", pinFile(scratch), "--from", out, "pin-artifact", "demo", "any", "0.1.0", release]);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /needs a build for each computer/);
});

test("installsOff must be true", () => {
  const scratch = mkdtempSync(join(tmpdir(), "ardios-pack-"));
  const result = python(pinTool, ["--pin", pinFile(scratch, { installsOff: false }), "check"]);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /installsOff must be true or left out/);
});

test("the shipped Ardios catalog passes the pin checks", () => {
  const result = python(pinTool, ["--pin", join(root, "apps/browser/ardios-plugins.json"), "check"]);
  assert.equal(result.status, 0, result.stderr);
});

test("the Agent packs as any and its entry passes the pin checks", () => {
  const scratch = mkdtempSync(join(tmpdir(), "ardios-pack-"));
  const { path } = pack(join(root, "extras/plugins/agent"), join(scratch, "out"));
  assert.match(path, /agent-plugin-0\.1\.0-any\.tar\.gz$/);
  const listing = spawnSync("tar", ["-tzf", path], { encoding: "utf8" });
  assert.equal(listing.status, 0, listing.stderr);
  const names = listing.stdout.trim().split("\n");
  assert.ok(names.includes("agent/plugin.json"));
  assert.ok(names.includes("agent/src/toolbar.tsx"));
  assert.ok(!names.some((name) => name.startsWith("agent/test/") || name.startsWith("agent/mock/")), names.join("\n"));
  const catalog = JSON.parse(readFileSync(join(root, "apps/browser/ardios-plugins.json"), "utf8"));
  const agent = catalog.plugins.find((plugin) => plugin.name === "agent");
  assert.ok(agent, "the Ardios catalog lists the Agent");
  assert.equal(agent.installsOff, true);
  assert.deepEqual(Object.keys(agent.artifacts), ["any"]);
  assert.equal(agent.artifacts.any.file, "agent-plugin-0.1.0-any.tar.gz");
  const result = python(pinTool, ["--pin", join(root, "apps/browser/ardios-plugins.json"), "check"]);
  assert.equal(result.status, 0, result.stderr);
});

test("an out folder inside the plugin is refused, so an old archive can't ship inside the new one", () => {
  const { folder } = demo();
  const result = python(packer, [folder, join(folder, "dist")]);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /outside the plugin folder/);
});

test("CI verifies the Ardios pins against their releases", () => {
  const workflow = readFileSync(join(root, ".github/workflows/checks.yml"), "utf8");
  const verify = workflow.slice(workflow.indexOf("Verify pinned official plugin artifacts"));
  assert.match(verify.slice(0, 2000), /ardios-plugins\.json/);
});
