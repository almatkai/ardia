import { test } from "node:test";
import assert from "node:assert/strict";

import { BundleError, balancedObject, extractBundleJson, fencedBlocks, parseBundle } from "../src/protocol.ts";

const bundle = { name: "Copy Title", summary: "Copies the title.", files: [{ path: "manifest.json", content: "{\n  \"manifest_version\": 3\n}\n" }] };

test("a bundle in a json fence parses, with prose around it", () => {
  const answer = `Here you go:\n\n\`\`\`json\n${JSON.stringify(bundle, null, 2)}\n\`\`\`\n\nEnjoy!`;
  assert.deepEqual(parseBundle(answer), bundle);
});

test("file content that holds its own code fences doesn't end the json fence early", () => {
  const readme = { path: "README.md", content: "# Title\n\n```js\nconsole.log(1)\n```\n" };
  const withFence = { ...bundle, files: [...bundle.files, readme] };
  const answer = `\`\`\`json\n${JSON.stringify(withFence, null, 2)}\n\`\`\``;
  assert.deepEqual(parseBundle(answer).files[1], readme);
});

test("a bare JSON answer and a bundle buried in prose both parse", () => {
  assert.deepEqual(parseBundle(JSON.stringify(bundle)), bundle);
  const prose = `Sure! I {think} this works: ${JSON.stringify(bundle)} Let me know.`;
  assert.deepEqual(parseBundle(prose), bundle);
});

test("the first fenced block that is a bundle wins over other fences", () => {
  const answer = `\`\`\`js\nconst x = {files: 1}\n\`\`\`\n\`\`\`json\n{"not": "a bundle"}\n\`\`\`\n\`\`\`json\n${JSON.stringify(bundle)}\n\`\`\``;
  assert.equal(fencedBlocks(answer).length, 2);
  assert.deepEqual(parseBundle(answer), bundle);
});

test("braces inside strings don't confuse the balanced scan", () => {
  const tricky = { ...bundle, summary: "Uses } and { and \\\" quotes" };
  const text = `noise ${JSON.stringify(tricky)} trailing }`;
  const found = balancedObject(text, (candidate) => candidate.startsWith('{"name"'));
  assert.equal(found, JSON.stringify(tricky));
});

test("clear errors for empty answers, broken JSON, missing bundles and bad files", () => {
  assert.throws(() => parseBundle("   "), /empty answer/);
  assert.throws(() => parseBundle("I can't help with that."), /didn't answer with a file bundle/);
  assert.throws(() => parseBundle('```json\n{"name": "x", "files": [\n```'), (error: unknown) => error instanceof BundleError && /doesn't parse/.test(error.message));
  assert.throws(() => parseBundle('{"name":"x","files":[{"path":"a.js"}]}'), /a\.js in the bundle has no text content/);
  assert.throws(() => parseBundle('{"name":"x","files":[{"content":"x"}]}'), /File 1 in the bundle has no path/);
  assert.throws(() => parseBundle('{"name":"x","files":["a.js"]}'), /isn't an object/);
  assert.throws(() => extractBundleJson("x".repeat(9 * 1024 * 1024)), /over 8 MB/);
});

test("name and summary are cleaned and bounded", () => {
  const parsed = parseBundle(JSON.stringify({ name: `  A\nB${"x".repeat(200)}`, summary: 7, files: [] }));
  assert.equal(parsed.name.length, 80);
  assert.ok(parsed.name.startsWith("A B"));
  assert.equal(parsed.summary, "");
  assert.deepEqual(parsed.files, []);
});
