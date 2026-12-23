# Agent, part 1: per-panel dock visibility — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A plugin can show, hide and toggle its own dock panel, and can declare a panel that starts hidden; hiding one panel leaves the other panels on that edge in place, and a rail with no visible panel draws nothing.

**Architecture:** Per-window visibility overrides live in `ardia_state::docks::Docks` and change only through a new `DockOp::SetVisible`. The UI's panel filter (`chrome_slots::shown_dock_handles_in`) drops panels that aren't visible, so the existing rail planner collapses an emptied rail. The plugin host exposes `showDock` / `hideDock` / `toggleDock` / `dockShown` on `ardia/chrome`: it asks the UI thread who owns the panel (thread-local slot table) and then dispatches `Action::Dock` for the focused window.

**Tech Stack:** Rust (ardia-state serde types, ardia-ui GPUI, ardia-app plugin host on QuickJS).

**Spec:** `docs/fork/2026-12-23-ardia-agent.md` (section "Opening and closing"; the owner's decision: hiding the Agent hides only its panel).

**Branch:** `feat/dock-panel-visibility` from `origin/release/ardios-0.2.0`, draft PR to `release/ardios-0.2.0` marked "not for 0.2.0" (the owner's decision; it is retargeted when the next train opens). Close a new issue "Plugins can't show or hide their own dock panel".

## Global Constraints

- No comments in code (`node apps/browser/src/conventions.test.mjs`); US English copy.
- Old `session.json` files keep loading: every new serde field is `#[serde(default)]`, skipped when empty, and junk deserializes to empty (`json::lenient` pattern used by the other `Docks` fields).
- Visibility overrides are bounded per window: at most `MAX_REMOVED_PANELS` entries, oldest dropped first.
- A plugin may change only panels it registered; any other id is refused with `"that dock panel belongs to another plugin"` and an unknown id with `"there's no dock panel <id>"`.
- Private windows: the host picks the window with `focused_window(state, ctx.effective.private_windows)`, same as `ardia/browser`.
- Rust checks: `cargo fmt`, clippy clean on touched files, tests via `--features gpui_macos/runtime_shaders,gpui_platform/runtime_shaders` on this Mac.

## Review Focus

- A panel hidden in one window stays shown in another window (state is per window) — test in Task 1.
- Hiding the active panel of a rail makes another visible panel active instead of leaving the rail on a hidden one — test in Task 2.
- Showing a panel whose rail the user collapsed opens the rail and selects the panel — test in Task 1.
- A plugin that restarts (disable, enable) doesn't reset the owner's choice: a panel the owner hid stays hidden even though it does not start hidden — test in Task 3.
- `toggleDock` on a panel that starts hidden and has no override shows it (first press opens) — test in Task 3.

---

### Task 1: Visibility in dock state

**Files:**
- Modify: `crates/ardia-state/src/docks.rs`
- Test: `crates/ardia-state/src/docks.rs` (`mod tests`)

**Interfaces:**
- Produces:
  - `Docks.visibility: Vec<(String, bool)>` serialized as `"visibility": [["agent.panel", true], …]`, bounded by `MAX_REMOVED_PANELS`, newest last.
  - `DockOp::SetVisible { edge: DockEdge, panel: String, visible: bool }` (`edge` is the panel's home edge, used when the panel isn't listed on any rail yet).
  - `Docks::is_visible(&self, panel: &str, starts_hidden: bool) -> bool`: the override if one exists, else `!starts_hidden`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn hiding_a_panel_keeps_it_listed_and_showing_selects_it_in_an_open_rail() {
    let mut docks = Docks::default();
    docks.apply(DockOp::Activate { edge: DockEdge::Right, panel: "boosts".into() });
    docks.apply(DockOp::AddPanel { edge: DockEdge::Right, panel: "agent".into() });
    docks.apply(DockOp::Collapse { edge: DockEdge::Right });
    assert!(docks.apply(DockOp::SetVisible { edge: DockEdge::Right, panel: "agent".into(), visible: false }));
    assert!(!docks.is_visible("agent", false));
    assert_eq!(docks.right.panels, vec!["boosts".to_owned(), "agent".to_owned()]);
    assert!(docks.apply(DockOp::SetVisible { edge: DockEdge::Right, panel: "agent".into(), visible: true }));
    assert!(docks.is_visible("agent", true));
    assert_eq!(docks.right.active.as_deref(), Some("agent"));
    assert!(!docks.right.collapsed);
}

#[test]
fn a_panel_that_starts_hidden_stays_hidden_until_shown_and_follows_a_moved_edge() {
    let mut docks = Docks::default();
    assert!(!docks.is_visible("agent", true));
    docks.apply(DockOp::MovePanel { panel: "agent".into(), edge: DockEdge::Left, index: 0 });
    docks.apply(DockOp::SetVisible { edge: DockEdge::Right, panel: "agent".into(), visible: true });
    assert_eq!(docks.left.active.as_deref(), Some("agent"));
    assert!(docks.right.panels.is_empty());
}

#[test]
fn visibility_round_trips_drops_junk_and_stays_bounded() {
    let parsed: Docks = serde_json::from_str(r#"{"visibility":[["agent",true],["x","no"],7,["boosts",false]]}"#).unwrap();
    assert!(parsed.is_visible("agent", true));
    assert!(!parsed.is_visible("boosts", false));
    assert!(parsed.is_visible("x", false));
    let mut docks = Docks::default();
    for n in 0..(MAX_REMOVED_PANELS + 3) {
        docks.apply(DockOp::SetVisible { edge: DockEdge::Right, panel: format!("p{n}"), visible: false });
    }
    assert_eq!(docks.visibility.len(), MAX_REMOVED_PANELS);
    assert!(docks.is_visible("p0", false));
    assert_eq!(Docks::default(), serde_json::from_str::<Docks>(&serde_json::to_string(&Docks::default()).unwrap()).unwrap());
}

#[test]
fn visibility_is_per_window_state() {
    let mut a = Docks::default();
    let b = Docks::default();
    a.apply(DockOp::SetVisible { edge: DockEdge::Right, panel: "agent".into(), visible: false });
    assert!(!a.is_visible("agent", false));
    assert!(b.is_visible("agent", false));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p ardia-state docks::tests`
Expected: compile errors for `SetVisible`, `is_visible`, `visibility`.

- [ ] **Step 3: Implement** the field (with a lenient deserializer that keeps only `[string, bool]` pairs with valid panel ids, dedupes by id keeping the last, and caps at `MAX_REMOVED_PANELS`), `is_visible`, and `SetVisible` in `apply`: write the override (move it to the end, drop the oldest past the cap); when `visible` is true, run the same steps `Activate` runs on `self.edge_of(&panel).unwrap_or(edge)`. Include `visibility` in `is_empty`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p ardia-state docks::tests`
Expected: all pass, including the existing dock tests.

- [ ] **Step 5: Commit** `feat(docks): remember per-panel visibility for each window`

### Task 2: Rails draw only visible panels

**Files:**
- Modify: `crates/ardia-ui/src/chrome_slots.rs` (`DockPanel`, `shown_dock_handles_in`), every `DockPanel { … }` literal the compiler points at
- Test: `crates/ardia-ui/tests/integration/chrome_extensibility.rs`

**Interfaces:**
- Consumes: `Docks::is_visible`, `DockOp::SetVisible` (Task 1).
- Produces: `DockPanel.starts_hidden: bool`; `chrome_slots::dock_panel_info(id: &str) -> Option<DockPanelInfo>` with `pub struct DockPanelInfo { pub edge: DockEdge, pub owner: SharedString, pub starts_hidden: bool }` (home edge of the registered panel; UI thread only, like the other table reads).

- [ ] **Step 1: Write the failing integration test** next to `a_dock_panel_moved_from_right_to_bottom_renders_in_the_bottom_rail`, reusing its `panel(cx, edge, name)` helper (extend the helper with a `starts_hidden` variant):

```rust
#[gpui::test]
fn hiding_one_dock_panel_keeps_its_neighbour_and_an_empty_rail_draws_nothing(cx: &mut TestAppContext) {
    let opened = Opened::open(cx, |_| {});
    let (_, chat) = panel(cx, DockEdge::Right, "chat");
    let (_, notes) = panel(cx, DockEdge::Right, "notes");
    opened.settle(cx);
    let hide = |name: &str, visible: bool| Action::Dock {
        window: opened.window.clone(),
        op: DockOp::SetVisible { edge: DockEdge::Right, panel: name.into(), visible },
    };
    opened.act(cx, hide("notes", false));
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-tab-right-notes").is_none());
    assert!(opened.bounds(cx, "panel:chat").is_some(), "the neighbour becomes the active panel");
    opened.act(cx, hide("chat", false));
    opened.settle(cx);
    assert!(opened.bounds(cx, "dock-rail-right").is_none());
    opened.act(cx, hide("notes", true));
    opened.settle(cx);
    assert!(opened.bounds(cx, "panel:notes").is_some());
    assert!(opened.bounds(cx, "dock-tab-right-chat").is_none());
    cx.update(|cx| { assert!(chat.dispose(cx)); assert!(notes.dispose(cx)); });
}

#[gpui::test]
fn a_dock_panel_that_starts_hidden_draws_only_once_shown(cx: &mut TestAppContext) { /* register "agent" with starts_hidden: true; assert dock-rail-right is None; SetVisible true; assert panel:agent drawn */ }
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p ardia-ui --features gpui_macos/runtime_shaders,gpui_platform/runtime_shaders --test integration dock_panel`
Expected: compile error on `SetVisible` use is gone after Task 1; failures on the hidden panel still drawn.

- [ ] **Step 3: Implement** `starts_hidden` on `DockPanel` (default `false` at every existing construction), the `is_visible(&entry.panel.id, entry.panel.starts_hidden)` filter in `shown_dock_handles_in`, and `dock_panel_info`.

- [ ] **Step 4: Run** the new tests and the existing dock tests (`--test integration dock` and `--lib dock_rails`). Expected: all pass.

- [ ] **Step 5: Commit** `feat(docks): draw only visible panels and drop a rail with none`

### Task 3: `ardia/chrome` dock visibility for plugins

**Files:**
- Modify: `crates/ardia-app/src/plugins/v3/manifest.rs` (`DockDecl.hidden`, read `contributes.docks[].hidden` as an optional bool, include it in the manifest hash), `crates/ardia-app/src/plugins/v3/manager_ops.rs` (pass `hidden` where manifest docks mount, line ~401), `crates/ardia-app/src/plugins/v3/host/chrome.rs` (`dock_mount` reads option `hidden`; new functions), `crates/ardia-app/src/plugins/v3/ui.rs` (`DockMount.hidden` → `DockPanel.starts_hidden`; new `UiOp::DockPanelInfo { owner: String, id: String, reply: Responder }`), `spec/plugins-v3.md` (row for `ardia/chrome` at line ~106 and the `contributes.docks` description), `apps/docs` plugin API page if one lists `registerDock`.
- Test: `crates/ardia-app/src/plugins/v3/tests.rs`, `crates/ardia-app/src/plugins/v3/manifest_tests.rs`

**Interfaces:**
- Consumes: `chrome_slots::dock_panel_info`, `DockOp::SetVisible`, `Docks::is_visible`, `focused_window`.
- Produces (plugin-facing, `ardia/chrome`):
  - `showDock(id: string, options?: { windowId?: string }): Promise<boolean>`
  - `hideDock(id: string, options?: { windowId?: string }): Promise<boolean>`
  - `toggleDock(id: string, options?: { windowId?: string }): Promise<boolean>` resolves to the new shown state
  - `dockShown(id: string, options?: { windowId?: string }): Promise<boolean>`
  - `registerDock({ …, hidden?: boolean })` and `contributes.docks[].hidden?: boolean` (starts hidden)
  - All need `capabilities.chrome`; errors as in Global Constraints; `"there's no browser window open"` when no window qualifies.

- [ ] **Step 1: Write the failing tests**
  - `manifest_tests.rs`: `a_dock_can_start_hidden` — `contributes.docks[0].hidden: true` parses to `DockDecl.hidden == true`; a non-bool `hidden` is a manifest problem `contributes.docks[0].hidden must be true or false`.
  - `tests.rs`, following `shortcuts_and_commands_reach_the_plugin_that_owns_them` for a test plugin with `capabilities.chrome`:
    - `a_plugin_toggles_only_its_own_dock_and_a_hidden_start_opens_on_first_toggle`: plugin A declares dock `a.panel` with `hidden: true`, plugin B declares `b.panel`. A calls `dockShown("a.panel")` → `false`; `toggleDock("a.panel")` → `true` and the focused window's `docks.is_visible("a.panel", true)` is true; `hideDock("b.panel")` rejects with "that dock panel belongs to another plugin"; `showDock("nope")` rejects with "there's no dock panel nope".
    - `a_hidden_choice_survives_the_plugin_restarting`: B hides `b.panel`, B is disabled and enabled, `dockShown("b.panel")` → `false`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p ardia-app --features gpui_macos/runtime_shaders,gpui_platform/runtime_shaders --lib plugins::v3 -- dock`
Expected: FAIL (unknown functions, manifest field).

- [ ] **Step 3: Implement.** Each new function: validate `id` with `valid_panel_id`, send `UiOp::DockPanelInfo` and await `{edge, startsHidden}` (the UI side rejects unknown ids and ids whose `owner` isn't the caller), pick the window, read the current state with `ctx.env.state()` for `dockShown` / `toggleDock`, then `ctx.env.dispatch(Action::Dock { window, op: DockOp::SetVisible { edge, panel, visible } })`.

- [ ] **Step 4: Run** the tests above plus `manifest_tests` and the existing `plugins::v3` tests. Expected: all pass.

- [ ] **Step 5: Docs** — add the four functions and `hidden` to `spec/plugins-v3.md` (and the docs page if present), then `node apps/browser/src/conventions.test.mjs` (only the known base failures).

- [ ] **Step 6: Commit** `feat(plugins): let a plugin show, hide and toggle its own dock panel`

### Task 4: Open the PR

- [ ] **Step 1:** Create the issue on `almatkai/ardia` ("Plugins can't show or hide their own dock panel", body: today a dock shows whenever its plugin runs and nothing can hide one panel; the Agent needs a button that opens and hides its panel without touching Boosts).
- [ ] **Step 2:** `cargo fmt`, clippy on the three crates (report only findings in touched files), the tests from Tasks 1–3, and a fail-on-revert run of the Task 2 integration test with the `shown_dock_handles_in` filter removed.
- [ ] **Step 3:** Push, `gh pr create -R almatkai/ardia --base release/ardios-0.2.0 --draft`, title `feat(docks): per-panel visibility for plugins`, body: what and why, `Closes #N`, "Not for 0.2.0 (owner's call); retarget when the next train opens", the three bug-questions are not applicable (feature), proof = test output (no user-visible change until a plugin uses it). No attribution lines. Link the PR in T3.
