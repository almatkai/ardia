# Agent, part 2: Ardios's own plugin catalog — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ardios builds offer first-party plugins pinned to releases of `almatkai/ardia` in Settings › Plugins, next to upstream's official ones, and a plugin can be marked to install turned off.

**Architecture:** A second catalog file, `apps/browser/ardios-plugins.json`, with the same schema as upstream's `official-plugins.json`, is compiled in next to it. `folders::bundled_pin()` returns upstream's entries, then Ardios's entries whose names upstream doesn't use. A JS-only plugin ships one archive for every computer under a new artifact key `any`. A new catalog flag `installsOff` keeps a fresh install turned off. Packing and pinning reuse `scripts/release/official-plugins.py` (`--pin`, `--from`, `pin-artifact`), plus a small deterministic packer.

**Tech Stack:** Rust (ardia-app plugin catalog and install), Python 3 (release tooling), Node test runner (release tests).

**Spec:** `docs/fork/2026-12-23-ardia-agent.md`, section "Getting it into Ardios". The owner's decision on 2026-12-23: Ardios's own first-party catalog, installed off until turned on.

**Branch:** `feat/ardios-plugin-catalog` from `origin/release/ardios-0.2.0`. Draft PR to `release/ardios-0.2.0`, marked "not for 0.2.0", like PR #42. No issue, because issues are off on the fork.

## Global Constraints

- Upstream's `apps/browser/official-plugins.json` and `official-plugins-history.json` stay byte-for-byte unchanged.
- The Ardios catalog ships empty (`{"version":1,"plugins":[]}`). The Agent's entry arrives with plan 3, so this plan changes nothing on screen.
- An upstream entry always wins a name clash. An Ardios entry with an upstream name is dropped, and a test fails if the bundled files clash.
- A platform's own artifact key wins over `any`.
- `any` archives must not declare `contributes.programs`, because programs need a build per computer.
- `installsOff` is `true` or left out, just like `preselected`.
- Old receipts and installs keep working: `Receipt` and `PinEntry` gain no required stored fields.
- No comments in code. US English.
- Publishing a plugin release is a public deploy, so it happens only when the owner asks. This plan writes the tools and the steps, and publishes nothing.
- Rust tests on this Mac need `--features gpui_macos/runtime_shaders,gpui_platform/runtime_shaders`.

## Review Focus

- An Ardios entry named like an upstream one (`cli`) never replaces upstream's pin or its trust history. Tested in Task 1.
- A catalog entry whose `any` archive has no SHA-256 yet is not offered, rather than offered with no checksum. Tested in Task 1.
- Reinstalling or updating an `installsOff` plugin that the owner already turned on keeps it on, because only a fresh install stays off. Tested in Task 2.
- Packing the same folder twice gives the same SHA-256, so the pinned hash matches what's uploaded. Tested in Task 3.
- Dev-only files (`test/`, `mock/`, `*.test.ts`, dotfiles, `node_modules`) never reach the archive. Tested in Task 3.

---

### Task 1: The app reads the Ardios catalog and `any` archives

**Files:**
- Create: `apps/browser/ardios-plugins.json` (`{"version": 1, "plugins": []}` plus a trailing newline)
- Modify: `crates/ardia-app/src/plugins/folders.rs`:
  - add `ARDIOS_PIN_TEXT` with `include_str!` of the new file;
  - `bundled_pin()` merges the two catalogs;
  - `parse_pin_for` falls back to `artifacts.any`;
  - `PinEntry.installs_off`.
- Modify: every `PinEntry { … }` literal gets `installs_off: false`. Find them with `grep -rn "PinEntry {" crates`.
- Test: `crates/ardia-app/src/plugins/folders/tests.rs`

**Interfaces:**
- Produces:
  - `PinEntry.installs_off: bool`, read from the catalog's `"installsOff": true`.
  - `pub fn merge_pins(upstream: Vec<PinEntry>, ardios: Vec<PinEntry>) -> Vec<PinEntry>`: upstream order first, then the Ardios entries whose names upstream doesn't use.
  - `pub const ARDIOS_PIN_TEXT: &str`.
  - `bundled_pin() == merge_pins(parse_pin(PIN_TEXT), parse_pin(ARDIOS_PIN_TEXT))`.

- [ ] **Step 1: Write the failing tests**
  - `a_plugin_with_one_archive_for_every_computer_is_offered_on_each_platform`. A catalog has plugin `demo` with only `artifacts.any {file: "demo-plugin-0.1.0-any.tar.gz", sha256: <64 hex>}` and `release: "https://github.com/almatkai/ardia/releases/download/demo-v0.1.0"`.
    - For each of `macos-arm64`, `windows-x64` and `linux-arm64`, `parse_pin_for` yields `demo` with that SHA and url `…/demo-v0.1.0/demo-plugin-0.1.0-any.tar.gz`.
    - When the same plugin also has `artifacts.windows-x64` with another SHA, `windows-x64` gets that SHA.
  - `an_any_archive_without_a_sha_is_not_offered`: the same catalog with `sha256: null` yields no `demo`.
  - `installs_off_is_read_from_the_catalog`: `"installsOff": true` gives `installs_off == true`; leaving it out gives `false`.
  - `an_ardios_entry_never_replaces_an_upstream_one`:
    - `merge_pins(upstream=[cli sha A], ardios=[cli sha B, agent])` gives `[cli sha A, agent]`;
    - the `cli` entry keeps upstream's `trusted` list.
  - `the_bundled_ardios_catalog_parses_and_shares_no_name_with_upstream`:
    - `ARDIOS_PIN_TEXT` is JSON with `version == 1`;
    - no name in `parse_pin(ARDIOS_PIN_TEXT)` appears in `parse_pin(PIN_TEXT)`.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p ardia-app --features gpui_macos/runtime_shaders,gpui_platform/runtime_shaders --lib plugins::folders`
Expected: FAIL to compile (`installs_off`, `merge_pins` and `ARDIOS_PIN_TEXT` don't exist yet).

- [ ] **Step 3: Implement** the constant, `merge_pins`, the `any` fallback (`artifacts.get(platform).or_else(|| artifacts.get("any"))`), the `installs_off` field, and the new file.

- [ ] **Step 4: Run** the folders tests and then all of `plugins::`. Expected: all pass.

- [ ] **Step 5: Commit**: `feat(plugins): read Ardios's own plugin catalog next to upstream's`.

### Task 2: An `installsOff` plugin installs turned off

**Files:**
- Modify: `crates/ardia-app/src/plugins/v3/manager_catalog.rs` (new method)
- Modify: `crates/ardia-app/src/coordinator/ui_host.rs:1667`. Pass `manager.turns_on_after_install(&name, fresh)` instead of `fresh`.
- Modify: `spec/plugins-v3.md`, the paragraph that says "Installing an official plugin turns it on". Add that Ardios builds also read `apps/browser/ardios-plugins.json`, and that an entry with `installsOff` installs turned off.
- Test: `crates/ardia-app/src/plugins/v3/official_tests.rs`

**Interfaces:**
- Consumes: `PinEntry.installs_off` (Task 1).
- Produces: `pub fn turns_on_after_install(&self, name: &str, fresh: bool) -> bool` on `Manager`. It returns `fresh && entry(&self.official_catalog(), name).is_some_and(|entry| !entry.installs_off)`.

- [ ] **Step 1: Write the failing tests**
  - `a_fresh_install_turns_on_unless_its_entry_says_installs_off`:
    - catalog `[cli (installs_off false), agent (installs_off true)]`;
    - `turns_on_after_install("cli", true)` is true;
    - `("agent", true)` is false;
    - `("cli", false)` is false;
    - `("missing", true)` is false.
  - `an_installs_off_plugin_installs_and_stays_off_until_turned_on`:
    - Archive `agent/plugin.json`: manifest 3, id `agent`, version `0.1.0`, `main: "main.ts"`, no capabilities. Plus `agent/main.ts` containing `export {};`.
    - Serve it with the `Served` transport through `set_official_transport`, under a catalog entry with `installs_off: true`.
    - `futures::executor::block_on(crate::plugins::v3::deliver_official_in_background(&manager, "agent", manager.turns_on_after_install("agent", true)))` is `Ok(Ok(false))`.
    - `official_receipt("agent")` is `Some`, and `official_detail("agent").enabled` is false.
    - Then `turn_on_installed_official("agent", None)` is true and the detail reads enabled.
    - Delivering it again with `fresh = false` keeps it enabled.

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p ardia-app --features gpui_macos/runtime_shaders,gpui_platform/runtime_shaders --lib installs_off`
Expected: FAIL to compile (`turns_on_after_install` doesn't exist).

- [ ] **Step 3: Implement** the method and the `ui_host` call, then update the spec paragraph.

- [ ] **Step 4: Run** `--lib plugins::v3::official`. Expected: all pass.

- [ ] **Step 5: Commit**: `feat(plugins): let a catalog plugin install turned off`.

### Task 3: Pack, pin and publish a first-party plugin

**Files:**
- Modify: `scripts/release/official-plugins.py`:
  - `ARTIFACTS["any"] = "the plugin folder for every computer, for plugins with no programs"`;
  - `"any"` joins `PLUGIN_FOLDERS`;
  - `layout_problem` for `any` refuses a manifest with `contributes.programs`, with the message `declares programs in {top}/plugin.json, so it needs a build for each computer, not any`;
  - `problems_of` refuses an `installsOff` that isn't `true`, with the message `{where}.installsOff must be true or left out`.
- Create: `scripts/release/ardios-plugin-pack.py` with the usage `ardios-plugin-pack.py <plugin folder> <out folder>`:
  - It reads `plugin.json` and refuses unless it's manifest 3 with an `id` matching the `NAME` regex of `official-plugins.py`, a `version` matching its `VERSION`, and no `contributes.programs`.
  - It writes `<out>/<id>-plugin-<version>-any.tar.gz`, with every entry under `<id>/`.
  - The archive is deterministic: entries sorted, mtime 0, uid and gid 0, empty uname and gname, mode 0644 for files and 0755 for folders, gzip mtime 0.
  - It skips dotfiles and dot-folders, `node_modules`, the top-level `test`, `tests` and `mock` folders, and `*.test.ts` / `*.test.tsx`.
  - It prints `<path> <sha256>`.
  - It has a `--help` header.
- Create: `scripts/release/ardios-plugin-pack.test.mjs`
- Modify: `.agents/skills/ardios-release-train/SKILL.md`, new section "First-party Ardios plugins". The steps:
  1. Add the entry to `apps/browser/ardios-plugins.json` with `"artifacts": {"any": {"file": "<id>-plugin-<version>-any.tar.gz", "sha256": null}}`, `release` set to `https://github.com/almatkai/ardia/releases/download/<id>-v<version>`, and `installsOff` set for AI plugins.
  2. Pack: `scripts/release/ardios-plugin-pack.py extras/plugins/<id> <out>`.
  3. Only when the owner asks: `gh release create <id>-v<version> -R almatkai/ardia --latest=false --title "<Title> <version>" <archive>`.
  4. Pin: `scripts/release/official-plugins.py --pin apps/browser/ardios-plugins.json pin-artifact <id> any <version> <release url>`. This downloads the uploaded file and checks its layout and SHA.
  5. Commit the pin to the open release branch. The next Ardios build offers Install.

**Interfaces:**
- Consumes: the catalog schema from Task 1 (`any`, `installsOff`).
- Produces: the packer CLI above and its output name `<id>-plugin-<version>-any.tar.gz`, which `pin-artifact … any …` expects.

- [ ] **Step 1: Write the failing tests** in `ardios-plugin-pack.test.mjs` (node:test). Each test uses a scratch folder from `mkdtempSync` in `os.tmpdir()`.
  - `packing the same folder twice gives the same archive`. The fixture `demo/` holds:
    - `plugin.json`: manifest 3, id `demo`, version `0.1.0`, main `src/main.ts`;
    - `src/main.ts`, `src/panel.tsx`, `src/x.test.ts`;
    - `test/a.test.ts`, `mock/m.sh`, `.DS_Store`, `node_modules/n.js`.

    Pack it into two out folders. The SHA-256 values are equal, and the tar listing is exactly `demo/`, `demo/plugin.json`, `demo/src/`, `demo/src/main.ts`, `demo/src/panel.tsx`.
  - `a plugin that declares programs is refused`: `contributes.programs` gives a non-zero exit, and stderr names `programs`.
  - `a packed plugin pins as any from a local folder`:
    - write a temporary pin with the `demo` entry (`sha256: null`, `installsOff: true`);
    - run `official-plugins.py --pin <tmp pin> --from <out> pin-artifact demo any 0.1.0 https://github.com/almatkai/ardia/releases/download/demo-v0.1.0`;
    - it exits 0, and the pin now holds the packer's SHA.
  - `the any layout check refuses programs`: a hand-made archive whose `demo/plugin.json` declares programs fails `pin-artifact` with "needs a build for each computer".
  - `installsOff must be true`: a pin with `"installsOff": false` fails `check` with `installsOff must be true or left out`.
  - `the shipped Ardios catalog passes the pin checks`: `official-plugins.py --pin apps/browser/ardios-plugins.json check` exits 0.

- [ ] **Step 2: Run them and see them fail**

Run: `node --test scripts/release/ardios-plugin-pack.test.mjs`
Expected: FAIL (the packer is missing, and `any` is not a known artifact).

- [ ] **Step 3: Implement** the packer and the `official-plugins.py` changes, then add the skill section.

- [ ] **Step 4: Run** `node --test scripts/release/ardios-plugin-pack.test.mjs scripts/release/official-plugins.test.mjs` and `node apps/browser/src/conventions.test.mjs`. Expected: all pass (conventions: only the known base failures, if any).

- [ ] **Step 5: Commit**: `feat(release): pack and pin first-party Ardios plugins`.

### Task 4: Open the PR

- [ ] **Step 1:** Run `cargo fmt` and clippy on `ardia-app`, reporting only findings in touched files. Then run the tests from Tasks 1–3, and do a fail-on-revert run: remove the `any` fallback and confirm `a_plugin_with_one_archive_for_every_computer_is_offered_on_each_platform` fails.
- [ ] **Step 2:** Push, then `gh pr create -R almatkai/ardia --base release/ardios-0.2.0 --draft` with the title `feat(plugins): Ardios's own plugin catalog`. The body covers:
  - what and why;
  - "Not for 0.2.0 (owner's call); retarget when the next train opens";
  - the bug questions don't apply, because this is a feature;
  - proof is test output, and there's no on-screen change while the catalog is empty.

  No attribution lines. Link the PR in T3.
