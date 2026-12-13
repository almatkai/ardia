# Arc Spaces & Boosts (fork plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` first: **no code comments**, no attribution lines in commits, never touch live user data, launch test builds only as hidden instances.

**Goal:** Bring two Arc behaviours into the `almatkai/ardia` fork: (1) Arc's Space ↔ Profile model, where a space can be assigned to, or moved to, a named login profile at any time, and (2) Boosts: per-site CSS, JS, font/colour tweaks and Zap.

**Architecture:** Boosts ship as a **plugin** (`extras/plugins/boosts/`). It is built only on the public Plugins v3 host modules (`ardia/scripts`, `ardia/storage`, `ardia/tabs`, `ardia/chrome`, `ardia/cdp`), so it touches **zero upstream files**, and syncing with `ardia-browser/ardia` stays conflict-free. Spaces need core changes in `crates/ardia-state` and `crates/ardia-ui`. They are kept small and placed in **new files** wherever possible, so upstream merges rarely conflict.

**Tech Stack:** Rust, GPUI (`crates/`), TypeScript plugins on Plugins v3 (`spec/plugins-v3.md`), `node --test` for plugin logic.

**Spec:** this file plus the research notes below. Product references: `spec/dia-parity.md` (§5 Profiles & Spaces, lines ~355–362) and `spec/plugins-v3.md` (Host modules, Chrome slots).

---

## Where things stand (research, 2026-12-13, upstream `cbba76a8ce`)

### Spaces
Ardia already has Arc Spaces under the name **profile**:
- `crates/ardia-state/src/profiles.rs:175` `Profile`: name, colour, icon, theme, pinned/Top Apps, tabs (`Tab.profile_id`).
- `Profile.data_id: Option<String>` chooses the engine (Chromium) profile, which holds cookies, logins, extensions and history. Several Ardia profiles can share one `data_id`. That is exactly Arc's *Space → Profile* relation. `engine_profile()` is at `profiles.rs:313`.
- Already done:
  - Switching: ⌃1–9 (`shortcuts.rs:~450`), swipe (`window/profile_pager.rs`), footer dots (`sidebar/footer.rs:409`), ⌥⌘←/→.
  - Moving tabs and groups between profiles: `MoveTabsToProfile`, `MoveGroupToProfile`.
  - Share data at creation time: `ShareProfileData`, used from `profiles/create.rs` and `profiles/layer.rs:228`.
  - Share tabs across windows: `share_tabs_across_windows`, off by default, marked 🧪.
- **Missing compared with Arc:**
  1. A login profile (the `data_id` group) has **no name of its own** and can't be managed. In Arc you see "Profile: Work" and pick it per space.
  2. **A space can't change its login profile later.** `share_profile_data` (`actions/profile_ops.rs:460`) only rewrites `data_id` and never moves the space's open tabs to the new engine profile. It's only safe at creation, and you can't go back to a profile of its own.
  3. **No space name in the sidebar.** The fork already has this on `origin/fix/sidebar-space-name` (commit `c561e2877f`, `sidebar/space_title.rs`, +97 lines), not yet merged.
  4. **Nothing in the switcher shows which login profile a space uses.**

### Boosts
- The plugin `ardia/scripts` host module (`crates/ardia-app/src/plugins/v3/host/scripts.rs`) offers:
  - `registerScript({id, matches, excludeMatches, code, runAt, world, allFrames})`
  - `registerStyle({id, matches, excludeMatches, css, allFrames})`
  - `updateStyle(id, css)`, `unregisterScript(id)`, `unregisterStyle(id)`, `list()`

  Injection runs through a synthesized extension on Chromium and through `plugin_scripts.rs` on WebKit, at document start, with live CSS updates.
- `capabilities.scripts: true` allows **any** http(s) match pattern (`capabilities.rs:45` `details` returns `Some(vec![])`, and `scripts.rs:42` `allowed` accepts any pattern when the declared list is empty).
- Code limit per item: `MAX_SOURCE_BYTES` (`scripts.rs`).
- A plugin can contribute `docks` (a right-hand panel UI written in TSX with `ardia/widgets`: `TextInput`, `VirtualList`, `Modal`), `commands`, `shortcuts`, and `ardia/storage` (key-value storage, up to 64 MB).
- Zap today is uBlock's element picker (⇧⌘H, `content_blocker/mod.rs:1520`), which saves rules as uBlock filters. Boosts get **their own** Zap, so it works with the blocker off and lives inside the Boost.
- Reference plugin to copy: `extras/plugins/kitchen-sink/`. Its pure logic is in `src/sink.ts` and tested by `test/sink.test.ts` (`node --test`). The entry point is `src/main.ts`, and `src/panel.tsx` uses `updateStyle` live.
- Installing a local plugin: copy or symlink it to `~/.config/ardia/plugins/<id>`, then Settings › Plugins › turn it on.

## Decisions (change here if wrong)

1. **Wording stays "Profile" in the UI.** Ardia's profile already *is* an Arc space, and renaming every label would touch i18n files in all languages, which conflicts on every upstream sync. Arc's "Profile" concept appears as **"Login profile"** (the `data_id` group).
2. **Boosts are per site** (registrable domain plus subdomains, `https://*.<site>/*` and `https://<site>/*`), stored **locally only** (not synced) in the plugin's global `ardia/storage`. They apply in every space, as in Arc.
3. **JS boosts run in the `ISOLATED` world by default.** A per-boost "Run in page" switch selects `MAIN`. JS stays off until the user turns it on for that site, so pasted code never runs by surprise.
4. **Zap** stores CSS selectors in the Boost and hides them with `display:none !important` through the Boost's style.
5. **Fork hygiene:** every change goes on a `feat/*` branch, and `main` stays an exact mirror of upstream. Sync with `git fetch upstream && git merge --ff-only upstream/main && git push origin main`, then rebase the feature branches.
6. **B4 host constraints:** `ardia/chrome` exposes dock registration but no dock-open/show API (`host/chrome.rs:129–147`, `v3/ui.rs:211–236`). `boosts.edit` therefore notifies the user to open Boost in the right dock rail; the panel follows `ardia/tabs.active()`, `activeChanged` and `updated`. Use `mod-alt-shift-b` (⇧⌥⌘B): `shortcuts.rs:432–443` gets stock keys from `commands.rs`, where `commands.rs:685` reserves `mod-alt-b` for Manage Bookmarks.

## Global Constraints

- No code comments in any language (`AGENTS.md` › Hard Rules; enforced by `node apps/browser/src/conventions.test.mjs`).
- No `Co-Authored-By` or "Generated with" lines in commits or PRs (`AGENTS.md`).
- Prefer new files over editing upstream files. When an upstream file must change, keep the diff minimal.
- Rust checks: `scripts/agent/run scripts/gpui-checks.sh --touched fmt lint clippy test`.
- Plugin checks: `node --test extras/plugins/boosts/test/*.test.ts` and `node apps/browser/src/conventions.test.mjs`.
- Never launch Ardia against the live profile. Use `open -g -n --env ARDIA_BACKGROUND=1 --env ARDIA_DATA_DIR=~/ardia-scratch-<name> …`.
- Telemetry: none in the Boosts plugin. Never log URLs or user code.

## Review Focus

1. **A boost's JS throws or loops.** The page must still load, and turning off the boost or the plugin must remove it at the next navigation. Covered by the Task B3 test that turning a site off unregisters both ids.
2. **Sites with subdomains and ports** (`mail.google.com`, `localhost:3000`, `http://` sites, IP addresses). `siteOf` and `matchesFor` must give patterns `ardia/scripts` accepts, and must never produce an invalid pattern that makes registration fail for every boost. Covered by Task B1 tests.
3. **Code larger than the host limit, or invalid CSS.** Saving must show the host's error in the panel and keep the user's text, never drop it. Covered by the Task B3 test for registration errors.
4. **A space switches to another login profile while it has open tabs**, including tabs in a split, pinned tabs and a Top App shared with another space. The tabs must reload in the new engine profile and stay in the space. Covered by Task S2 tests.
5. **Deleting the last space that uses a login profile.** The login profile's name entry must go away, and no dangling `data_id` may stay in the picker. Covered by the Task S1 test.

---

## Part B: Boosts plugin (`extras/plugins/boosts/`)

Build Boosts first: it's self-contained and conflict-free.

### Task B1: Boost model and pure helpers

**Files:**
- Create: `extras/plugins/boosts/plugin.json`, `extras/plugins/boosts/src/boost.ts`, `extras/plugins/boosts/test/boost.test.ts`, `extras/plugins/boosts/README.md`

**Interfaces:**
- Produces (in `src/boost.ts`):
  - `type Boost = { site: string; enabled: boolean; css: string; js: string; jsEnabled: boolean; jsWorld: "ISOLATED" | "MAIN"; zaps: string[]; look: Look; updatedAt: number }`
  - `type Look = { font: string | null; accent: string | null; background: string | null; text: string | null; invert: boolean }`
  - `emptyBoost(site: string, now: number): Boost`
  - `siteOf(url: string): string | null`: lowercase host without `www.` and without port. Returns `null` for non-http(s), `localhost`, and IP hosts unless a port or `localhost` is present, in which case it returns `host:port`.
  - `matchesFor(site: string): string[]`: for a normal site, `["https://<site>/*", "https://*.<site>/*", "http://<site>/*", "http://*.<site>/*"]`. For `localhost:3000`, `["http://localhost/*"]`, because match patterns ignore ports.
  - `styleIdFor(site)` and `scriptIdFor(site)`: `boost-s-<slug>` and `boost-j-<slug>`, where the slug is `[a-z0-9-]` and at most 54 characters, so the id stays within 64 characters. Hash collisions are handled with a short FNV-1a suffix.
  - `compileCss(boost: Boost): string`: the user CSS, then the Look rules, then the zap rules.
  - `lookCss(look: Look): string` and `zapCss(zaps: string[]): string`
  - `isActive(boost: Boost, globalOn: boolean): boolean`

- [ ] **Step 1: Write the failing tests** in `test/boost.test.ts`:
  - `siteOf("https://www.Mail.Google.com/x")` returns `"mail.google.com"`; `siteOf("http://localhost:3000/")` returns `"localhost:3000"`; `siteOf("ardia://settings")` returns `null`; `siteOf("not a url")` returns `null`.
  - `matchesFor("github.com")` equals the 4 patterns above, in order; `matchesFor("localhost:3000")` equals `["http://localhost/*"]`.
  - `styleIdFor("a".repeat(200)).length <= 64` and matches `/^[A-Za-z0-9_-]+$/`; two different 200-character sites give different ids.
  - `zapCss(["#ad", ".promo > div"])` equals `"#ad { display: none !important; }\n.promo > div { display: none !important; }\n"` (one rule per selector, so one bad selector never disables the others), and `zapCss([])` equals `""`.
  - `lookCss({font:"Inter",accent:null,background:"#101010",text:null,invert:false})` contains `font-family: "Inter"` and `background-color: #101010 !important`.
  - `lookCss` with `invert:true` contains `filter: invert(1) hue-rotate(180deg)` on `html`, and the same filter on `img, video, picture, canvas` to undo it there.
  - `compileCss` puts the user CSS before the look and zap rules.
  - `isActive({...b, enabled:true}, false)` is `false`.
- [ ] **Step 2:** `node --test extras/plugins/boosts/test/boost.test.ts` fails (module missing).
- [ ] **Step 3:** Implement `src/boost.ts`. Use `new URL()` for parsing; reject IPv4 and IPv6 hosts without a port. Write `plugin.json` with `"manifest": 3`, `"id": "boosts"`, `"main": "src/main.ts"`, and capabilities `{"scripts": true, "storage": true, "tabs": true, "chrome": true, "cdp": true}`. The `contributes` entries are added in later tasks.
- [ ] **Step 4:** The tests pass.
- [ ] **Step 5:** Commit `Boosts plugin: site model and CSS compiler`.

### Task B2: Boost store

**Files:**
- Create: `extras/plugins/boosts/src/store.ts`, `extras/plugins/boosts/test/store.test.ts`

**Interfaces:**
- Consumes: `Boost`, `emptyBoost` from B1.
- Produces:
  - `type Kv = { get(key: string): unknown; set(key: string, value: unknown): void; remove(key: string): void; keys(): string[] }`. This is the global `ardia/storage` store, injected so tests use an in-memory fake.
  - `class BoostStore { constructor(kv: Kv, now: () => number); all(): Boost[]; get(site: string): Boost | null; put(boost: Boost): void; remove(site: string): void; globalOn(): boolean; setGlobalOn(on: boolean): void; exportJson(): string; importJson(text: string): { added: number; skipped: number } }`
  - Storage keys: `boost:<site>` for each boost and `settings:globalOn`, which defaults to `true`. A stored record that doesn't parse, or has missing fields, is skipped by `all()` and doesn't throw.

- [ ] **Step 1: Failing tests:**
  - put/get round-trip;
  - `remove` clears the key;
  - a corrupt record (`kv.set("boost:x", 42)`) is skipped by `all()`;
  - `globalOn()` defaults to `true` and persists `false`;
  - `exportJson` → `importJson` into an empty store gives the same `all()`;
  - `importJson("garbage")` gives `{added:0, skipped:0}` and doesn't throw.
- [ ] **Step 2:** The tests fail.
- [ ] **Step 3:** Implement. Validate each field's type on read and fill missing `look` fields from `emptyBoost`.
- [ ] **Step 4:** The tests pass.
- [ ] **Step 5:** Commit `Boosts plugin: persistent store with import/export`.

### Task B3: Applying boosts to pages

**Files:**
- Create: `extras/plugins/boosts/src/apply.ts`, `extras/plugins/boosts/src/main.ts`, `extras/plugins/boosts/test/apply.test.ts`

**Interfaces:**
- Consumes: B1 helpers, `BoostStore`.
- Produces:
  - `type ScriptsApi = { registerStyle(spec): void; updateStyle(id: string, css: string): void; unregisterStyle(id: string): boolean; registerScript(spec): void; unregisterScript(id: string): boolean; list(): { scripts: {id:string}[]; styles: {id:string}[] } }`. This mirrors `ardia/scripts`. Read the exact `list()` shape from `host/scripts.rs`.
  - `class Applier { constructor(api: ScriptsApi); sync(boosts: Boost[], globalOn: boolean): SyncReport; applyOne(boost: Boost, globalOn: boolean): SyncReport }`
  - `type SyncReport = { applied: string[]; removed: string[]; errors: { site: string; message: string }[] }`
  - Rules:
    - An active boost with non-empty `compileCss` registers its style, or updates it if the id already exists.
    - An active boost with `jsEnabled` and non-empty `js` registers its script at `runAt: "document_idle"` in its `jsWorld`. A changed script is unregistered and then registered again, because the host has no update call for scripts.
    - An inactive boost, or empty CSS/JS, unregisters that id.
    - `sync` also unregisters every `boost-` id the host lists that no boost owns.
    - A throw from the API becomes an `errors` entry, and the other boosts still apply.

  - `ardia/storage` calls are **async** (Promises) while `BoostStore` is synchronous: add `loadKv(storage: { get(key): Promise<unknown>; set(key, value): Promise<void>; remove(key): Promise<boolean>; keys(): Promise<string[]> }): Promise<Kv>` in `src/kv.ts`. It reads every key once into a `Map`, then serves reads from memory and writes through in the background (errors are swallowed into an `onError` callback). `ardia/scripts` functions are synchronous.

- [ ] **Step 1: Failing tests** with a recording fake `ScriptsApi`, plus `test/kv.test.ts` (loads existing keys; `set` is visible immediately and reaches the backing store; a rejected backing `set` calls `onError` and doesn't throw):
  - turning a site on registers style and script with `matchesFor(site)`;
  - editing CSS calls `updateStyle`, not register;
  - turning the site off unregisters both ids;
  - `globalOn=false` unregisters every boost id;
  - an orphan `boost-s-old` in `list()` is removed;
  - a fake that throws on one site reports that site in `errors` and still applies the next site;
  - JS with `jsEnabled:false` is never registered.
- [ ] **Step 2:** The tests fail.
- [ ] **Step 3:** Implement `apply.ts`. Then write `main.ts`: build `BoostStore` on the global `ardia/storage` store, call `applier.sync(store.all(), store.globalOn())` at start, and export a module-level `refresh()` that the panel calls after every save.
- [ ] **Step 4:** The tests pass.
- [ ] **Step 5:** Manual check in a hidden scratch instance:
  - symlink `extras/plugins/boosts` into the scratch data dir's plugin folder (or `~/.config/ardia/plugins/boosts` for a scratch-only run) and turn it on;
  - put a boost for `example.com` with `css: "h1{color:red}"` by calling the store from the Plugin Inspector console;
  - load `https://example.com` and confirm the heading is red.
- [ ] **Step 6:** Commit `Boosts plugin: register boosts as page styles and scripts`.

### Task B4a: Multi-line plugin TextInput (small core change)

The B4 Step 0 spike was done on 2026-12-13. The native primitive supports multi-line text (`TextInput::multiline()` builder, `crates/ardia-ui/src/primitives/text_input.rs:1647`), but the plugin widget `TextInputWidget` (`crates/ardia-ui/src/shell_widgets.rs:~405`) only exposes `{ value?: string; placeholder?: string }` and documents itself as single-line. The input limit is `MAX_INPUT_BYTES` = 64 KiB.

**Files:**
- Modify: `crates/ardia-ui/src/shell_widgets.rs` (`TextInputWidget`, `ShellInput::new`). Keep the diff minimal; it's a candidate to upstream.
- Test: next to the existing shell widget tests (find them with `rg -n 'shell-text-input|TextInputWidget' crates/ardia-ui`).

**Interfaces:**
- Produces: the props type `"{ value?: string; placeholder?: string; multiline?: boolean; minLines?: number }"`.
  - `multiline: true` builds the primitive with `.multiline()`, wraps long lines, and renders it with `multiline_text_field`-style sizing, growing from `minLines` (default 6, clamped to 1–40).
  - Enter inserts a newline, ⌘↩ emits `submit`, and `change` fires as today.
  - Because the primitive's options are fixed at construction, the keyed state must include the multiline flag in its key, so toggling the prop rebuilds the input.
  - The doc string says single-line by default, multi-line with `multiline`.

- [x] **Step 1:** Failing GPUI test: a `TextInput` mounted with `multiline: true`, then typing `a`, Enter, `b`, emits `change` with `"a\nb"`. A test with no `multiline` prop keeps Enter emitting `submit` (today's behaviour).
- [x] **Step 2:** The baseline binary built by `scripts/agent/run --local -- scripts/gpui-checks.sh --crates ardia-ui test` fails the new multiline regression; the default single-line test passes. The full crate test command passes after implementation.
- [x] **Step 3:** Implement.
- [x] **Step 4:** The tests pass. Then run `scripts/agent/run scripts/gpui-checks.sh --touched fmt lint clippy test`.
- [x] **Step 5:** Commit `Plugins: multi-line TextInput widget`.

### Task B4: Boost panel (editor) and commands

**Files:**
- Create: `extras/plugins/boosts/src/panel.tsx`, `extras/plugins/boosts/src/panelModel.ts`, `extras/plugins/boosts/test/panelModel.test.ts`
- Modify: `extras/plugins/boosts/plugin.json`, adding:
  - `contributes.docks`: `[{id:"boosts.panel", title:"Boost", edge:"right", view:"src/panel.tsx"}]`
  - `contributes.commands`: `boosts.edit` "Boost This Site", `boosts.toggleSite` "Turn Boost On/Off for This Site", `boosts.toggleAll` "Turn All Boosts On/Off", `boosts.zap` "Zap Element"
  - `contributes.shortcuts`: `boosts.edit` → `mod-alt-shift-b` (⇧⌥⌘B). Before choosing, check that `mod-alt-b` doesn't collide with a stock shortcut in `crates/ardia-state/src/shortcuts.rs`, and pick a free chord if it does.

**Interfaces:**
- Consumes: `BoostStore`, `Applier`, `siteOf`, and `ardia/tabs.active()` for the current tab URL.
- Produces in `panelModel.ts`, a pure reducer so the TSX stays thin:
  - `type PanelState = { site: string | null; draft: Boost | null; dirty: boolean; error: string | null; tab: "css" | "js" | "look" | "zaps" }`
  - `type PanelAction = { kind: "open"; site: string | null; existing: Boost | null; now: number } | { kind: "edit"; patch: Partial<Boost> } | { kind: "saved" } | { kind: "failed"; message: string } | { kind: "tab"; tab: PanelState["tab"] }`
  - `reducePanel(state: PanelState, action: PanelAction): PanelState`
- UI layout, top to bottom:
  1. The site name with an On/Off switch for that site.
  2. Tabs: CSS · JS · Look · Zaps.
  3. CSS and JS tabs: a multi-line `TextInput`. The JS tab adds "Run JavaScript on this site" and "Run in page (MAIN world)".
  4. Look tab: a font name field, accent, background and text colour fields (hex), and an Invert switch.
  5. Zaps tab: a list of selectors, each with a remove button, plus a "Zap an element…" button.
  6. A footer with Save, Delete Boost, and the error line.
  7. On a page with no site (`siteOf` returns `null`), the panel says Boosts work on websites only.
- Commands:
  - `boosts.edit` directs the user to the Boost dock for the active tab's site; the current public host has no dock-open API (Decision 6).
  - `boosts.toggleSite` flips `enabled` and applies.
  - `boosts.toggleAll` flips `globalOn`, syncs, and shows a notification ("Boosts off") through `ardia/chrome.notify`.

- [x] **Step 0 (spike, no commit; resolved by B4a):** confirm `ardia/widgets` `TextInput` supports multi-line text. Read `crates/ardia-shell/src/widgets.rs` and the `TextInput` props there. If it's single-line only, stop and record it in this plan under Decisions. The fallback is an "Open in editor" button: write `<storage>/boosts/<slug>.css|.js` through `ardia/storage.writeFile`, open it with `ardia/process` (`open -t`), and watch it with `ardia/fs.watch`, so the user edits in their own editor and saves apply live.
- [x] **Step 1: Failing reducer tests:**
  - `open` with no existing boost gives an `emptyBoost` draft and `dirty:false`;
  - `edit` sets `dirty:true`;
  - `saved` clears `dirty` and `error`;
  - `failed` keeps the draft and sets `error`;
  - `open` with `site:null` gives a `null` draft.
- [x] **Step 2:** The tests fail.
- [x] **Step 3:** Implement `panelModel.ts`, then `panel.tsx` (copy the patterns from `kitchen-sink/src/panel.tsx`), and the command handlers in `main.ts` (`command.on`, as in `kitchen-sink/src/main.ts`).
- [x] **Step 4:** All 45 plugin tests pass; the TSX bundle and mocked-host panel smoke check also pass.
- [ ] **Manual check:** In a hidden instance, ⇧⌥⌘B on github.com, open Boost from the right dock rail, type CSS, Save, and confirm the page changes without a reload. Visual verification remains owed before landing.
- [x] **Step 5:** Commit `Boosts plugin: editor panel and commands`.

### Task B5: Zap (pick an element to hide)

**Files:**
- Create: `extras/plugins/boosts/src/zap.ts`, `extras/plugins/boosts/src/zapPicker.js` (the page-side picker), `extras/plugins/boosts/test/zap.test.ts`

**Interfaces:**
- Consumes: `ardia/cdp` (`attach(tabId)`, `send`, `detach`, the `event` stream) and `BoostStore`.
- Produces:
  - `selectorFor(path: PickedNode[]): string`, where `type PickedNode = { tag: string; id: string | null; classes: string[]; nth: number }`. It prefers `#id` when the id isn't auto-generated (matches `/^[A-Za-z][\w-]{0,40}$/` and holds no run of 5+ digits), then `tag.class1.class2` with up to 2 stable classes, then `:nth-of-type`. It walks up until the selector is unique, which the picker reports as `count === 1`, at most 5 levels.
  - `startZap(tabId: number, onPicked: (selector: string) => void): Promise<() => void>`. It attaches CDP, evaluates `zapPicker.js` with `Runtime.evaluate`, receives the pick through `Runtime.addBinding("ardiaBoostZap")`, and returns a cancel function. Esc cancels.
- Picker behaviour: a hover outline of 2 px in the accent colour, with the candidate selector in a small label; click picks; Esc cancels. While the picker is active the page sees no click.

- [x] **Step 1: Failing tests for `selectorFor`:**
  - a stable id gives `#main`;
  - an auto-generated id like `ember12345` falls through to classes;
  - classes are capped at 2;
  - an `nth` fallback gives `div:nth-of-type(3)`;
  - a 6-level path is cut to 5.
- [x] **Step 2:** The tests fail.
- [x] **Step 3:** Implement `zap.ts`, `zapPicker.js`, and wire "Zap an element…" plus the `boosts.zap` command so a pick is added to `boost.zaps`, saved and applied.
- [ ] **Step 4:** The tests pass. Manual check: zap a banner on a test site, reload, and it stays hidden; remove it in the Zaps tab and it comes back.
- [x] **Step 5:** Commit `Boosts plugin: zap elements into the site's boost`.

### Task B6: Boost management and install docs

**Files:**
- Modify: `extras/plugins/boosts/src/panel.tsx`, adding an "All Boosts" view with a searchable `VirtualList` of sites, each with an On/Off switch, Edit and Delete, plus Export…/Import… through `ardia/storage` files.
- Modify: `extras/plugins/boosts/README.md`, covering install (symlink), what each tab does, the JS safety note, and Export/Import.

- [x] **Step 1:** Add a store-level test: `importJson` skips entries whose `site` fails `siteOf`-style validation and counts them in `skipped`.
- [x] **Step 2:** Implement the list view and Export/Import.
- [x] **Step 3:** Run `node --test extras/plugins/boosts/test/*.test.ts` and `node apps/browser/src/conventions.test.mjs`; both pass.
- [x] **Step 4:** Commit `Boosts plugin: manage all boosts, export and import`.

---

## Part S: Arc Spaces ↔ login profiles (core)

> **Superseded.** The owner wants profiles that hold spaces, not login-profile labels. Spaces work lives in `docs/fork/2026-12-13-profiles-and-spaces.md` on branch `feat/profiles-spaces`. Tasks S0–S4 below are kept for history only; do not implement them.

### Task S0: Land the space title row

**Files:** the fork branch `origin/fix/sidebar-space-name` (`crates/ardia-ui/src/sidebar/space_title.rs`, plus 6 lines in `sidebar/mod.rs`).

- [ ] **Step 1:** `git rebase main fix/sidebar-space-name`, resolving conflicts if any.
- [ ] **Step 2:** `scripts/agent/run scripts/gpui-checks.sh --crates ardia-ui fmt lint clippy test` passes.
- [ ] **Step 3:** Merge into `feat/arc-spaces-boosts` with `git merge --no-ff fix/sidebar-space-name`.

### Task S1: Named login profiles

**Files:**
- Create: `crates/ardia-state/src/login_profiles.rs`, `crates/ardia-state/tests/login_profiles.rs`
- Modify:
  - `crates/ardia-state/src/lib.rs` (one `mod` line)
  - `crates/ardia-state/src/settings.rs`: one `settings!` entry, `login_profile_names: "loginProfileNames" => IndexMap<String, String> = IndexMap::new(), <validator>, synced;`. Copy the validator style from `adaptiveDarkModeSites`.
  - `crates/ardia-app/src/config_settings.rs` and `crates/ardia-app/src/control_ops/setting_schemas.json`: allowlist entries, as `spec/config.md:35-60` requires.

**Interfaces:**
- Produces (in `login_profiles.rs`):
  - `pub struct LoginProfile { pub data_id: String, pub name: String, pub spaces: Vec<ProfileId> }`
  - `pub fn login_profiles(state: &BrowserState) -> Vec<LoginProfile>`: groups `state.profiles` by `engine_profile()` in `profile_order`. A group's name is `loginProfileNames[data_id]`, falling back to the name of the first space in it.
  - `pub fn prune_login_names(names: &IndexMap<String, String>, state: &BrowserState) -> IndexMap<String, String>`: drops names for `data_id`s no space uses any more.
  - `Action::RenameLoginProfile { data_id: String, name: String }`, added in `actions/action.rs` with its handler in a new `actions/login_profile_ops.rs`. The name is trimmed; an empty name removes the entry; at most 64 characters.
  - `DeleteProfile`'s handler calls `prune_login_names` afterwards.

- [ ] **Step 1: Failing tests** using the `tests/common` `World` harness (`World::new()`, `w.act(...)`, `check_invariants`):
  - two spaces sharing data give one `LoginProfile` with both spaces, named after the first space;
  - `RenameLoginProfile` changes the name;
  - an empty name falls back;
  - deleting the last space of a group prunes its name.
- [ ] **Step 2:** `scripts/agent/run scripts/gpui-checks.sh --crates ardia-state test` fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** The tests pass and `check_invariants` stays green.
- [ ] **Step 5:** Commit `State: name the login profile a group of spaces shares`.

### Task S2: Move a space to another login profile after creation

**Files:**
- Create: `crates/ardia-state/tests/space_login_move.rs`
- Modify:
  - `crates/ardia-state/src/actions/action.rs`: add `Action::SetSpaceLogin { profile: ProfileId, login: SpaceLogin }`, with `pub enum SpaceLogin { Own, SharedWith(String) }`, where the `String` is a `data_id`.
  - `crates/ardia-state/src/actions/login_profile_ops.rs`: the handler.

**Interfaces:**
- Consumes: `LoginProfile` from S1, and the existing tab reload machinery that moving a tab to another profile uses (`actions/profile_moves.rs`). **Read it first** to find how a tab is re-created in another engine profile, and how a shared Top App is skipped when the data is the same.
- Behaviour:
  - `Own` sets `data_id = None`, so the space uses its own id as its engine profile.
  - `SharedWith(id)` sets `data_id = Some(id)`.
  - If the engine profile actually changes, every tab of that space in every window (pinned, Top Apps, split panes and unpinned) is marked for reload in the new engine profile, through the same output `profile_moves` uses. The tabs keep their space, order, group and pin.
  - If the engine profile is unchanged, the action does nothing.
  - A `SharedWith` id that no space uses is refused with `ActionError::NoProfile`.

- [ ] **Step 1: Failing tests:**
  - a space with 2 unpinned tabs, 1 pinned tab and a split moves from `Own` to `SharedWith(other)`: its `engine_profile()` changes, all 4 tabs are reported for reload, and their `profile_id`, order and pin are unchanged;
  - setting the same login again reports no reload;
  - moving back to `Own` restores the space's own engine profile;
  - an unknown id is refused;
  - `check_invariants` passes after each step.
- [ ] **Step 2:** The tests fail.
- [ ] **Step 3:** Implement. Keep the state-level `ShareProfileData` as it is, for backwards compatibility with the CLI and import.
- [ ] **Step 4:** The tests pass. Then run `crates/ardia-state` and `crates/ardia-app` tests: `scripts/agent/run scripts/gpui-checks.sh --crates ardia-state,ardia-app test`.
- [ ] **Step 5:** Commit `State: move a space to another login profile with its tabs`.

### Task S3: Login profile picker in the space's settings

**Files:**
- Create: `crates/ardia-ui/src/profiles/login_picker.rs`, `crates/ardia-ui/src/tests/login_picker.rs`
- Modify: the space or profile edit surface. Find where Settings › Profiles edits one profile (`crates/ardia-ui/src/settings/extras.rs:~1217` holds the "share data" code) and add one row, "Login profile". Also `crates/ardia-ui/src/settings/keyword_phrases.json` (search words "login profile", "cookies", "arc profile").

**Interfaces:**
- Consumes: `login_profiles()`, `Action::SetSpaceLogin`, `Action::RenameLoginProfile`.
- UI:
  1. A popup menu listing each login profile by name, with the spaces using it in secondary text ("Work, Side Projects"), plus "Its own" and "Rename…".
  2. Picking a different entry shows a confirmation in Dia's data-loss warning style ("Its open tabs will reload and sign in with that profile's accounts") and then dispatches `SetSpaceLogin`.
  3. "Rename…" opens a text field sheet that dispatches `RenameLoginProfile`.

- [ ] **Step 1: Failing GPUI test** (copy the setup from `crates/ardia-ui/src/tests/settings_profiles.rs`):
  - the row shows the current login profile's name;
  - choosing another entry and confirming dispatches `SetSpaceLogin` with the right id;
  - cancelling dispatches nothing.
- [ ] **Step 2:** The test fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** The tests pass. Record a before/after video in a hidden instance (`AGENTS.md` › Verify on the real path).
- [ ] **Step 5:** Commit `Settings: pick or rename a space's login profile`.

### Task S4: Show the login profile in the space switcher

**Files:**
- Modify: `crates/ardia-ui/src/sidebar/footer.rs`, the tooltip of a space dot only. Create `crates/ardia-ui/src/sidebar/login_badge.rs` for the label logic.

**Interfaces:**
- Produces: `pub fn switcher_label(space: &Profile, login: &LoginProfile, total_logins: usize) -> String`. It returns `"Work"` when there is only one login profile, and otherwise `"Work · Login: Personal"`.

- [ ] **Step 1: Failing unit test** for `switcher_label`, covering the 1-login and 2-login cases.
- [ ] **Step 2:** The test fails.
- [ ] **Step 3:** Implement, and use it in the footer tooltip.
- [ ] **Step 4:** The tests pass. Then run `scripts/agent/run scripts/gpui-checks.sh --touched fmt lint clippy test`.
- [ ] **Step 5:** Commit `Sidebar: name the login profile in the space switcher tooltip`.

---

## Later (not in this plan)
- Arc-style "Space" wording as an option. It touches i18n across all languages, so it can only be done with an upstream-friendly approach.
- Syncing boosts across Macs, which would need Ardia Sync support for plugin storage.
- Boost gallery and sharing.
- A plugin API to open its own dock panel (`ardia/chrome` has none), so ⇧⌥⌘B can open the Boost panel directly instead of showing a notice. Small core change; offer it upstream.

## Status log

- 2026-12-13: B6 implemented test-first; 77 plugin tests, 23 conventions tests, TSX bundling and 4 bundled-panel fake-host smoke tests pass. All Boosts uses mapped controls with search, recent-first order and a 200-row cap; On/Off and Delete use refresh. Downloads export avoids existing names; imports count replacements, validate sites/zaps and always disable JS. README updated; manual hidden-app verification skipped as requested.
- 2026-12-13: B5 implemented test-first; 64 plugin tests and 23 conventions tests pass. Picker uses an isolated main-frame world, with a notified main-world fallback on isolation refusal (both paths fake-host tested); payloads are bounded and identifiers CSS-escaped. Off boosts stay off to avoid reactivating opted-in JS; picks are saved with explicit guidance. Hidden-app reload/removal verification remains owed, so B5 Step 4's manual portion is unchecked.
- 2026-12-13: Part S superseded by the profiles-and-spaces plan; P0 and P1 done on `feat/profiles-spaces` (`1540f26096`, `aaac312e92`).
- 2026-12-13: B4a (`5dbeb7d1d2`) and B4 done; 45 plugin tests, 23 conventions tests and both GPUI runs pass (runtime shaders; lint uses CI-pinned ast-grep 0.51.3). Shortcut ⇧⌥⌘B; `boosts.edit` gives dock guidance because no public dock-open API exists. Hidden-app visual verification remains owed.
- 2026-12-13: B3 done (Pi, `7476cdc93b`); manual app check still owed. B4 spike: plugin TextInput is single-line, so Task B4a added.
- 2026-12-13: B1, B2 done (Codex, `a269150373`, `cd4cda4198`); zap rules split per selector after review.
- 2026-12-13: Plan written. Branch `feat/arc-spaces-boosts` cut from `main` = upstream `cbba76a8ce`.
