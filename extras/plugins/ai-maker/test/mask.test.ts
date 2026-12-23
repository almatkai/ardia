import { test } from "node:test";
import assert from "node:assert/strict";

import { BULLET, keyHint, masked, maskedEdit, sizeLabel } from "../src/mask.ts";

const dots = (count: number) => BULLET.repeat(count);

test("a key field shows only bullets and edits keep the hidden characters", () => {
  assert.equal(masked("sk-abc"), dots(6));
  assert.equal(maskedEdit("", "sk-new"), "sk-new");
  assert.equal(maskedEdit("abcdef", `${dots(6)}Z`), "abcdefZ");
  assert.equal(maskedEdit("abcdef", `Z${dots(6)}`), "Zabcdef");
  assert.equal(maskedEdit("abcdef", `${dots(2)}X${dots(4)}`), "abXcdef");
  assert.equal(maskedEdit("abcdef", dots(4)), "abcd");
  assert.equal(maskedEdit("abcdef", ""), "");
  assert.equal(maskedEdit("abcdef", "pasted-key"), "pasted-key");
});

test("a saved key is described without revealing it", () => {
  const key = "sk-ant-api03-SECRETSECRETSECRET-wxyz";
  const hint = keyHint(key);
  assert.equal(hint, `Key saved (sk-ant-${dots(8)}wxyz)`);
  assert.ok(!hint.includes("SECRET"));
  assert.equal(keyHint("short"), `Key saved (${dots(8)})`);
  assert.equal(keyHint(null), "No key saved");
  assert.equal(keyHint("  "), "No key saved");
  assert.equal(keyHint("AIzaSyD-abcdefghijklmnop1234"), `Key saved (AIza${dots(8)}1234)`);
  assert.equal(keyHint("plainsecretvalue9876"), `Key saved (${dots(8)}9876)`);
});

test("sizes read naturally", () => {
  assert.equal(sizeLabel(12), "12 B");
  assert.equal(sizeLabel(1536), "1.5 KB");
  assert.equal(sizeLabel(200 * 1024), "200 KB");
  assert.equal(sizeLabel(3 * 1024 * 1024), "3.0 MB");
});
