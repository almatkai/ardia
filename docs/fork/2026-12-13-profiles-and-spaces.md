# Profiles → Spaces (fork plan, replaces "Part S" of `2026-12-13-arc-spaces-boosts.md`)

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development or superpowers:executing-plans. Read `AGENTS.md` first: no code comments, no attribution lines, never touch live user data, hidden test instances only.

**Goal:** Two levels, as in Arc, decided by the owner on 2026-12-13:
- A **Profile** is a person: their own accounts, cookies and logins, and their own **Favorites**.
- A profile holds one or more **Spaces**. Each space has its own name, icon, colour, **Pinned** tabs and open tabs.
- Spaces of one profile share its logins and its Favorites.

**What the sidebar shows**, from the owner's screenshot:

```
┌ "Roky"  (PROFILE name, in the header) ┐
│ Favorites grid (red)  ← same for every space of Roky; does not move on swipe
│ ── space name row ──  (which space you're in)
│ Pinned (green)        ← this space only
│ Open tabs (blue)      ← this space only
│ · · · ● · ·  dots     ← the spaces of Roky only
└──────────────────────────────────────┘
```

Swiping, the dots and ⌃1–9 move between the **spaces of the current profile only**. The Favorites grid and the profile name stay where they are, and only Pinned and open tabs slide. Switching to another profile is a separate, deliberate action.

**Architecture:** reuse what exists, rather than a new tab-ownership model, so upstream merges stay cheap.

| Concept | Existing code it maps to |
|---|---|
| Space | today's Ardia `Profile` struct (`crates/ardia-state/src/profiles.rs:175`): name, icon, colour, theme, pinned, tabs (`Tab.profile_id`) |
| Profile (person) | the group of spaces sharing one engine profile: `Profile.data_id` / `engine_profile()` (`profiles.rs:313`), grouped by `profile_circles::shared_with` (`crates/ardia-state/src/profile_circles.rs`) |
| Favorites | Top Apps (`TabPin::TILE`) with `share_top_apps = true` on every space of the group (`top_app_mirror.rs`, `pin_share.rs`, `profile_circles::top_app_siblings`) |
| Pinned | the space's pinned rows (already per space) |

The new layer is a small, separately stored **profile record** (name, icon, colour), keyed by the group's `data_id`, plus rules that keep every space of a group sharing logins and Favorites.

## Global Constraints
- No code comments. No attribution lines. Prefer new files; keep edits to upstream files minimal.
- Rust checks: `scripts/agent/run scripts/gpui-checks.sh --touched fmt lint clippy test`. State tests use `crates/ardia-state/tests/common` (`World`); UI tests use `crates/ardia-ui/src/tests/support::Browser`.
- Every user-visible change needs a before/after video from a hidden instance before landing (`AGENTS.md`).
- No data loss on upgrade. Existing users must keep every tab, pin and Top App.

## Review Focus
1. **Upgrade of existing data.**
   - A user with 9 independent Ardia profiles (like the owner's dots) must come out with 9 Profiles of one Space each, and nothing moved.
   - Existing groups that share data become one Profile with several Spaces.
   - If those spaces had *different* Top Apps, the Favorites are merged by the existing `pin_share` logic, never dropped (P2 test).
2. **Deleting the last space of a profile** is refused, and the user is pointed to Delete Profile. Deleting a profile deletes its spaces and their tabs only after confirmation (P1 test).
3. **Swipe at the ends of a profile's spaces** (first and last) must not page into another profile's space (P3 test).
4. **A link opened from another app** (default browser, Air Traffic Control) into a profile with several spaces lands in that profile's last-used space (P3 test).
5. **Private windows and Little Ardia** keep working. They belong to a space and therefore to its profile (P3 test, using an incognito window on a 2-space profile).

---

### Task P0: Space name row (the owner's existing branch)
- [x] Rebase `origin/fix/sidebar-space-name` (`c561e2877f`, `crates/ardia-ui/src/sidebar/space_title.rs`, +6 lines in `sidebar/mod.rs`) onto the current branch. It draws the space name under Favorites when the address bar lives in the sidebar. Change it to show **whenever the profile has 2 or more spaces**, whatever the address bar setting.
- [x] Run `scripts/agent/run scripts/gpui-checks.sh --crates ardia-ui test`.
- [x] Commit `Sidebar: name the space under Favorites`.

### Task P1: Profile record and actions (state)

**Files:**
- Create: `crates/ardia-state/src/people.rs`, `crates/ardia-state/tests/people.rs`, `crates/ardia-state/src/actions/people_ops.rs`
- Modify:
  - `lib.rs` (a `mod` line)
  - `actions/action.rs` (variants)
  - `settings.rs` (one `settings!` entry)
  - `crates/ardia-app/src/config_settings.rs` and `control_ops/setting_schemas.json` (allowlist, per `spec/config.md:35-60`)

**Interfaces:**
- `pub struct Person { pub key: String, pub name: String, pub icon: Option<String>, pub color: ColorChoice, pub spaces: Vec<ProfileId> }`, where `key` is the group's engine profile id, i.e. `engine_profile()` of its spaces.
- Setting: `people: "people" => IndexMap<String, PersonMeta> = IndexMap::new(), <validator like adaptiveDarkModeSites>, synced;`, with `pub struct PersonMeta { name: String, icon: Option<String>, color: Option<ColorChoice> }` and serde camelCase.
- `pub fn people(state: &BrowserState) -> Vec<Person>`: groups `profile_order` by engine profile, in order of each group's first space. With no meta, the name is the first space's name.
- `pub fn person_of(state: &BrowserState, space: &ProfileId) -> Option<Person>`
- Actions:
  - `CreatePerson { name: String }`: creates a new space named "Space" with a fresh engine profile, and the meta.
  - `CreateSpace { person: String, name: String }`: a new space with `data_id = person` and `share_top_apps = true`, placed after the person's last space in `profile_order`.
  - `UpdatePerson { person: String, name: Option<String>, icon: Option<Option<String>>, color: Option<ColorChoice> }`
  - `DeletePerson { person: String }`: deletes every space of the group through the existing `DeleteProfile` path, and the meta.
  - `DeleteProfile` on the last space of a group returns a new `ActionError::LastSpace`.
  - Every delete prunes meta for keys no space uses.

- [x] **Step 1:** Failing tests in `tests/people.rs` using `World` (last-space refusal deferred below):
  - two independent spaces give 2 people;
  - `CreateSpace` on the first gives 1 person with 2 spaces, the new space has `share_top_apps == true` and the same `engine_profile()`;
  - `UpdatePerson` renames it;
  - `DeleteProfile` on a lone space returns `LastSpace`;
  - `DeletePerson` removes all of its spaces and the meta;
  - `check_invariants` passes after each step.
- [x] **Step 2:** Run `scripts/agent/run scripts/gpui-checks.sh --crates ardia-state test`; it fails.
- [x] **Step 3:** Implement. The handlers reuse `create_profile`, `share_profile_data` and `delete_profile` in `actions/profile_ops.rs` (last-space refusal deferred below).
- [x] **Step 4:** The tests pass.
- [x] **Step 5:** Commit `State: profiles that hold spaces`.

**P0/P1 implementation notes (2026-12-13):**

- P1 landed before P0 so the title row can use `people::person_of` for the page being drawn, independently of the address-bar setting. Incognito, minimalism and theme-hidden profile suppression remain intact.
- Last-space refusal is not implemented. `ActionError::LastSpace` exists, but enforcing it exceeds the owner's five-existing-tests blast-radius limit. At least seven existing tests delete an independent space successfully: `sync_marks::{a_deleted_profile_is_kept_for_sync_until_sync_forgets_it,every_deletion_waits_for_sync_however_many_there_are}`, `state_invariants::windows_without_tabs_refuse_tabs_and_peeks`, `profile_moves::repeats_in_a_saved_profile_order_keep_the_first_position`, `lifecycle::{profiles_switch_per_window_and_deleting_one_moves_windows_away,deleting_a_profile_forgets_everything_it_closed}`, and `pin_guard::closing_window_to_park_or_deleting_profile_writes_no_pin_backup`. Those tests and existing deletion UI flows are unchanged. The corresponding new refusal test is deferred too.
- `CreateSpace` enables shared Top Apps on its group's spaces. For the default person, the public engine key is the empty string; `share_profile_data` stores the existing raw `default` data id so upstream sharing helpers still recognize the group.
- The config allowlist also required `crates/ardia-app/src/plugins/defaults.rs`. Existing setting-count tests now expect 147 settings; `session_compat::launch_stamped` expects the new empty `people` default without rewriting old fixtures.
- Red: the state suite failed with 19 missing-API compiler errors before implementation. Green: state tests passed (1172 passed, 1 ignored); UI tests passed after serializing compilation (3765 passed, 10 ignored). Counts include all groups and integration targets run by the script.
- Checks use `scripts/agent/run -- scripts/gpui-checks.sh ...` because the runner requires the `--` separator, `CARGO_TARGET_DIR=target/profiles-spaces`, runtime Metal shaders, and npm-provided ast-grep 0.51.3. The touched run passed fmt, lint and strict clippy for ardia-app, ardia-state and ardia-ui. Its combined test step exceeded the 1800-second command budget while compiling ardia-app dependencies, so the complete app suite remains unverified. Earlier parallel UI compilation received SIGKILL; a reduced-debug attempt received SIGTERM. The successful UI run used `env CARGO_BUILD_JOBS=1` after the runner.
- No app instance was launched. Before/after UI video remains owed before landing. P2–P6 are untouched.

### Task P2: Favorites are shared by every space of a profile (state + upgrade)

**Files:**
- Modify: `actions/people_ops.rs`, `actions/profile_ops.rs`, `actions/mod.rs`, `settings.rs`, and the app's config/plugin allowlists and setting schema.
- Test: `crates/ardia-state/tests/people_favorites.rs`; update setting-count/session compatibility expectations and import/settings behavior tests.

**Interfaces:**
- Invariant: every space in a group of 2 or more has `share_top_apps = true`. `CreateSpace` sets it, and `ShareProfileData` (used by import and the CLI) sets it too.
- Post-load fix-up: for each existing group of 2 or more spaces, turn on `share_top_apps` for all of them through the same code path as `UpdateProfile { share_top_apps: Some(true) }`. That path already merges Top Apps (`pin_share.rs`). Lone spaces are untouched.
- The local, unsynced `peopleFavoritesShared` setting guards the one-time fix-up. Do not add a persistence migration or change `SESSION_VERSION` / `WRITTEN_SESSION_VERSION`: fork-only version bumps would collide with upstream's session migrations on each sync.

- [x] **Step 1:** Failing tests:
  - a session with 2 sharing spaces holding Top Apps {A,B} and {B,C} loads with both showing {A,B,C}, in the first space's order then the new ones, with no tab lost;
  - 9 independent spaces load unchanged;
  - loading the upgraded session twice changes nothing further;
  - after `CreateSpace`, a Top App pinned in one space appears in the other, while row pins remain separate;
  - `ShareProfileData` on lone spaces enables sharing on both and merges their Favorites.
- [x] **Step 2:** The tests fail.
- [x] **Step 3:** Implement.
- [x] **Step 4:** The tests pass.
- [x] **Step 5:** Commit `State: a profile's spaces share Favorites`.

**P2 implementation notes (2026-12-13):**

- `BrowserState::settled_at_load` calls the guarded fix-up after adopting parked pins and before `settle_pins`. The fix-up uses `Tx::update_profile`; the existing Top Apps settlement merges in profile order. It records the internal flag without marking a user-chosen setting. Both settings allowlists and the control schema include the flag.
- `ShareProfileData` enables Favorites for the complete resulting group; `CreateSpace` now relies on that path instead of repeating the updates.
- Red: the reload/merge test failed on disabled sharing; after that was implemented, the `ShareProfileData` test failed on the same assertion. Green: all five new tests pass, including preservation of every original tab and each space's row pins.
- Existing test changes: two setting-count assertions now expect 148; `session_compat::launch_stamped` accounts for the upgrade flag without rewriting fixtures; Arc's six-space import expects 24 tabs rather than 20 because Favorites now have one replica per space, and verifies each space's Favorites; the settings toggle test starts enabled and explicitly toggles off and back on. Existing `UpdateProfile` toggle behavior is unchanged.
- `scripts/agent/run --local -- env CARGO_BUILD_JOBS=1 scripts/gpui-checks.sh --crates ardia-state test` passed: 1177 passed, 1 ignored. The touched fmt/lint/strict-clippy steps passed for ardia-app, ardia-state and ardia-ui, with ast-grep 0.51.3 and runtime shaders in `target/profiles-spaces`. The first combined run exceeded the 1800-second tool budget after compiling; subsequent full runs completed. The final UI suite passed: 3765 passed, 10 ignored. The full touched command remains red on unchanged app paths: the live US keyboard-layout assertion (`None` versus `Some('[')`), native watched/utility-window synchronous cleanup, and two WebKit pinned-page reopen/audibility assertions. The WebKit assertions passed in the preceding full run; none of these failures has been baseline-verified or changed for P2.
- No Ardia app instance was launched against a profile. A before/after behavior video is still owed before landing.

### Task P3: Swipe, dots and ⌃1–9 stay inside the profile (UI)

**Files:**
- Modify (minimal):
  - `crates/ardia-ui/src/window/profile_pager.rs` and `sidebar/pager.rs`: the page order becomes `person_of(current).spaces`.
  - `sidebar/footer.rs`: `dots()` lists only those spaces.
  - `crates/ardia-state/src/shortcuts.rs` (`switchProfile:<id>` defaults): ⌃N is the N-th space **of the current profile**.
  - `window/commands.rs:1236-1250`: Next/Previous stay inside the profile.
- Create: `crates/ardia-ui/src/tests/profile_spaces_swipe.rs`

**Interfaces:**
- Produces `pub fn space_order(state: &BrowserState, current: &ProfileId) -> Vec<ProfileId>` in `people.rs`, used by the pager, the dots, the shortcuts and next/previous.

- [x] **Step 1:** Failing UI tests, copying the setup from `src/tests/space_swipe_top_apps.rs`:
  - profile Roky with spaces A and B, and profile Max with space C;
  - the dots show 2;
  - swiping from B never reaches C;
  - ⌃2 from A goes to B, and ⌃3 does nothing;
  - during the A→B swipe, every Favorites tile keeps its drawn frame, so only pinned and open rows move (reuse `check_rows`, `film`);
  - a link from another app opened into Roky goes to Roky's last-used space;
  - an incognito window from space B pages only between A and B.
- [x] **Step 2:** The tests fail.
- [x] **Step 3:** Implement.
- [x] **Step 4:** The state and UI tests pass.
- [ ] Record a before/after swipe video in a hidden instance before landing; explicitly deferred by the owner for this task.
- [ ] Extend stationary Favorites to oversized/scrolled grids: the inherited anchoring path still requires `top_apps_fit`. The current regression proves the fitting grid through a held swipe, release and settle; overflowing Favorites still slide with the page. This remaining P3 behavior needs follow-up before claiming all grid sizes are covered.
- [x] **Step 5:** Commit `Sidebar: swipe between a profile's spaces only`.

**P3 implementation notes (2026-12-13):**

- Sidebar and strip swipes, wheel input, dots, mouse paging, backdrop tint and the shared player's page indexing use `people::space_order`. Swipes stop at either end; Next/Previous keep the existing wrap behavior, now within the current person's spaces. Explicit switches between people jump rather than sliding their different Favorites across the sidebar. Dot reordering replaces only this person's positions in the global order.
- Default number keys use stable positional IDs `switchProfile:space-1` through `switchProfile:space-9`; an out-of-range position does nothing. Settings shows these as “Space N in Current Profile” and retains named, initially unbound `switchProfile:<id>` rows for custom shortcuts. Explicit named commands and their custom Option/new-window alternates remain supported. Positional commands do not create new-window alternates with invalid profile IDs. The existing config parser accepts both positional and explicit IDs, and the control-socket's explicit profile-switch path is unchanged.
- Incognito already refuses profile changes and paging; the new test opens it from B and proves it stays there with no dots. Little Ardia's Next/Previous and number keys now use its person's spaces; its existing promotion test still passes.
- External-link routing already returns a concrete space ID: `last_active_profile()` for default/no-profile routes, or the explicit Air Traffic Control target. No routing behavior was changed. A state test proves last-used B is the default target and an explicit rule targeting A remains A, per Review Focus 4's specific-space exception.
- Red: the state test failed to compile without `space_order`; the UI regression tests failed on the foreign dot and out-of-range number key. Green: the final `scripts/agent/run --local -- env CARGO_BUILD_JOBS=1 scripts/gpui-checks.sh --crates ardia-state,ardia-ui test` passed: state 1179 passed, 1 ignored; UI 3770 passed, 10 ignored, including all five new UI tests and the scale harness.
- `scripts/agent/run --local -- env CARGO_BUILD_JOBS=1 scripts/gpui-checks.sh --touched fmt lint clippy test` passed fmt, lint and strict clippy for ardia-app, ardia-state and ardia-ui; all state/UI tests passed. The full command remains red on the live keyboard-layout assertion, native watched/utility-window synchronous cleanup, and WebKit pinned-page reopening/audibility, the same app paths recorded under P2. These app failures were not baseline-verified or changed. Checks used `target/profiles-spaces`, runtime shaders and npm ast-grep 0.51.3. No app was launched against a real profile; the before/after video remains owed.
- Existing paging/dot fixtures were mechanically made spaces of one person using a shared test-only helper. Independent-profile fixtures retain separate Favorites and data; their expectations now require no cross-person swipe, or unbound explicit shortcut defaults. The five-existing-test limit applied only to P1's last-space refusal; the coordinator approved these P3 fixture updates.

### Task P4: Profile name in the header and the profile switcher (UI)

**Files:**
- Modify: `crates/ardia-ui/src/sidebar/header.rs`, the title text only: it shows `person_of(current).name` ("Roky").
- Create: `crates/ardia-ui/src/sidebar/profile_menu.rs` and `crates/ardia-ui/src/tests/profile_menu.rs`

**Interfaces:**
- Clicking the profile name opens a menu:
  - the list of profiles (icon, name, a check on the current one);
  - New Space… (in this profile), New Profile…, Profile Settings….
- Picking a profile switches the window to that profile's last-used space, via the existing `SwitchProfile` with that space's id.
- Command bar entries: "Switch to Profile ‹name›", "New Space", "New Profile".

- [x] **Step 1:** Failing tests:
  - the header shows the profile name, not the space name;
  - the menu lists 2 profiles;
  - choosing Max dispatches `SwitchProfile` to Max's last-used space;
  - New Space dispatches `CreateSpace` with the current person key;
  - incognito has no menu, the command bar offers the new entries, and New Profile dispatches `CreatePerson`.
- [x] **Step 2:** The tests fail.
- [x] **Step 3:** Implement.
- [x] **Step 4:** The tests pass.
- [ ] Record a before/after video before landing; explicitly deferred by the owner for this task.
- [x] **Step 5:** Commit `Sidebar: profile name and profile switcher in the header`.

**P4 implementation notes (2026-12-13):**

- The existing `MenuTarget::Profile` context menu now lists people rather than spaces. It reuses `context_menu::{MenuItem, MenuList}` and `controls::MenuRow`, with their existing layout, colours, keyboard navigation, native-menu path and accessibility roles. Small extensions let the existing icon slot draw a person's SF Symbol or emoji. The header's geometry and incognito cue are unchanged; its name is now a verbatim, focusable button. Enter/Space opens it, arrows select entries, and Escape restores its opener.
- Last-used destinations reuse existing records: focused main-window spaces and `last_profile_id`, then remembered active tabs' `last_active_at`; with no remembered destination, the person's first space is used. Picks dispatch the existing `SwitchProfile`, retaining P3's cross-person jump. Existing Option/new-window alternates remain available.
- New Space and New Profile reuse `PeopleLayer`'s existing create-sheet frame, name field, focus handling and submit/cancel flow, dispatching `CreateSpace` or `CreatePerson` and switching to the new space. The legacy colour/share-data creation path stays intact for Settings and move-tab flows pending P5. Profile Settings targets the existing Profiles pane. Command-bar entries resolve person destinations when invoked; new English strings use the existing i18n path and have Simplified Chinese entries for completeness.
- Red: nine of the initial ten tests failed on the old header/menu/actions; incognito already passed. Green: all 13 P4 tests pass, including name entry/cancellation, a non-default person's New Space, native emoji/check data, Settings destination, keyboard activation/navigation and focus restoration. Three existing expectations were updated: the New Profile command now creates a person with a first space named `Space`, the legacy sharing test explicitly opens its retained legacy flow, and the profile-menu footer names the new actions.
- The final `CARGO_TARGET_DIR=target/profiles-spaces CARGO_BUILD_JOBS=1 scripts/agent/run --local -- scripts/gpui-checks.sh --crates ardia-state,ardia-ui fmt lint clippy test` passed: state 1179 passed, 1 ignored; UI 3783 passed, 10 ignored. It used runtime shaders and npm ast-grep 0.51.3. Existing lint warnings remain; strict clippy passed. The unrelated app suite was not selected. XERJ indexing hit its server memory circuit breaker, so exact source checks used `rg`.
- No app bundle was built and no Ardia instance was launched against any profile. Video remains owed before landing. No push was performed; P5/P6 remain untouched.

### Task P5: Settings › Profiles shows profiles with their spaces (UI)

**Files:**
- Modify: the Settings › Profiles page (`crates/ardia-ui/src/settings/` profiles subpage, `settings/extras.rs:~1217` share-data code, `profiles/create.rs`). Create new files for the new rows where possible.

**Interfaces:**
- The list shows profiles, each with an icon, a name, Rename and Delete Profile…, and its spaces indented under it (each with Rename, icon, colour and Delete Space, the last one disabled), plus "New Space".
- "New Profile…" is at the bottom.
- The old "Share data with…" choice in Create Profile goes away, because it's now "New Space" inside a profile.
- Search keywords go in `settings/keyword_phrases.json`.

- [x] Write the tests first (copy `src/tests/settings_profiles.rs`), then implement and check. Video not recorded (no app launch).
- [x] Commit `Settings: profiles and their spaces`.

**P5 notes (2026-12-14):** the list lives in `settings/people.rs` (row `profiles.people`). Delete Profile confirms with space and tab counts and dispatches `DeletePerson`; Delete Space is disabled for a profile's only space and for the last profile. The per-space colour row was dropped from the list: it reused `theme_section::swatches`, whose fixed element ids clashed with the existing "This profile › Colour" row on the same page. Colour is still set there for the selected space. Create Profile no longer offers data sharing. Checks: fmt, lint, strict clippy and all ardia-state and ardia-ui tests pass locally (runtime shaders, ast-grep 0.51.3).

### Task P6: Wording (English UI)
- [ ] Every user-visible "Profile" that means today's sidebar page becomes "Space". "Profile" now means the person.
  - Find the strings with `rg -n '"[^"]*[Pp]rofile[^"]*"' crates/ardia-ui/src crates/ardia-app/src/menu*`.
  - Change only the English source strings and follow the i18n system's key rules (`crates/ardia-ui/src/i18n/`). Where a translation is keyed by the English text, update the keys so the other languages don't silently fall back.
- [ ] This step causes the most upstream merge conflicts. Keep it last, and keep it in one commit, `UI: call sidebar pages Spaces inside Profiles`, so it can be redone quickly after a big upstream change.

## Out of scope (later)
- Moving a space to another profile, which needs every tab reloaded in another engine profile.
- A different theme per profile on top of per-space colours.
