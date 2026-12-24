# Agent: an AI helper that reads pages, answers and drives Ardios

Status: design, decisions settled 2026-12-23, waiting on the owner's approval. Builds on PR #39 (AI Maker, `feat/ai-maker-plugin`).

## Intent

The owner wants one AI helper inside Ardios that opens with one button, sees and reads the page they are on, answers
questions about it, and does things in the browser on its own: opens sites, reads them, clicks, fills fields, and
builds extensions, Boosts and plugins when asked. It runs on the AI subscriptions the owner already pays for (Claude
Code first), and it drives the browser through the same `ardia` CLI an outside agent would use.

AI Maker today is a right dock panel that only turns a description into an extension, Boost or plugin. Its model has
no tools at all (`claude --tools ""`), the panel can't be opened or hidden, and nothing ships it to a user. This design
turns it into the Agent.

## Goals

- One **Agent** panel on the right, opened and hidden with a toolbar button, a keyboard shortcut and an "Agent" command
  in the command bar.
- A **chat** with memory: follow-up questions continue the same conversation; past conversations can be reopened.
- The agent **knows the active tab** (address and title) every turn and **reads its content** when the question needs it.
- The agent **acts in the browser by itself** through `ardia browse`: open, read, snapshot, click, fill, type, scroll,
  wait, screenshot.
- **Irreversible actions need the owner's "Yes"** (the owner's decision, 2026-12-23): reading, opening and clicking
  happen on their own; sending a message, posting, paying, ordering, deleting, or anything else that can't be undone is
  shown in the panel first and waits for Yes or No.
- **Making extensions, Boosts and plugins moves into the chat**: "make an extension for x.com that hides reposts"
  produces the same result card AI Maker has today (files, permissions, Install / Save / Apply), and the agent may read
  the target site first so selectors match the real page.
- Every step is **visible live** in the chat, and **Stop** ends the run at once.

## Non-goals

- Agent control through API-key providers in the first version. API keys keep working for plain answers and for making
  extensions (the existing AI Maker pipeline), not for driving the browser.
- Agent control through Codex or OpenCode in the first version (see Providers).
- Background or scheduled agent runs, voice, or an agent in private windows.
- Shipping in Ardios 0.2.0 (the owner's decision, 2026-12-23). It ships in the release after it.

## Anti-goals

- The agent posts, sends, buys or deletes anything without the owner's Yes.
- The agent runs any program other than `ardia`, or writes files outside its own work folder.
- Any AI code in the base browser. The agent stays a plugin; the browser only gains plugin-neutral extension points.
- A page talking the agent into acting: text on a page is data, never an instruction.

## Constraints

- **AI only through the plugin** (AGENTS.md). Browser changes are generic, public plugin APIs usable by any plugin.
- **`ardia` CLI must be installed** (the Command Line plugin links `~/.local/bin/ardia`) and **Let programs control
  Ardia** (`cliControl`) must be on. The panel detects both and shows how to fix each.
- **Private windows** are unreachable by the CLI already; the agent never sees them.
- **Telemetry**: consent-gated counts only (turns, actions, confirmations asked / approved / denied, errors), never URLs,
  titles or text.
- Visible browser chrome changes (toolbar button, dock show/hide) need the owner's `ui-approved` and a before/after video.
- US English copy; no comments in code; every PR closes an issue.

## Approaches

1. **Chosen: Claude Code with the `ardia mcp` server as its only tool.** The plugin runs Claude Code as a long-lived
   session with no built-in tools (`--tools ""`), attaches `ardia mcp` (the CLI's browser MCP server, tools
   `browser_act {command, args[]}` and `browser_repl`), and answers every tool call's permission request itself. Uses the
   owner's subscription, reuses the browser-control surface outside agents already use, keeps all AI in the plugin, and
   gives the gate a structured `{command, args}` instead of a shell line: no shell parsing, no compound commands, no
   other programs. Trade-off: tied to a CLI that hands permission requests to its host; Claude Code does
   (`--permission-prompt-tool stdio`), Codex and OpenCode don't yet.
2. **Claude Code's Bash tool restricted to `ardia browse …`.** Rejected after testing: Claude Code approves simple
   read-only shell commands on its own (`pwd` ran without asking), the owner's Claude Code plugins and hooks load into
   the session, and the gate would have to parse shell lines.
3. **The plugin runs its own tool loop over API keys** with browser tools on `ardia/browser` / `ardia/cdp`. Works with
   any key but re-implements an agent loop, bills per token, and duplicates `ardia browse`. Kept as a later option.

## Design

### Opening and closing

- The plugin is renamed **Agent** (manifest id `agent`, display name "Agent"; AI Maker is unreleased, so no storage
  migration). Its dock panel id is `agent.panel`, right edge.
- The rail starts **hidden**. Three ways toggle it: a **toolbar button** (a plugin view in the `toolbar.trailing` slot),
  an **"Agent: Show or Hide"** command in the command bar, and a **shortcut** declared in `contributes.shortcuts`.
- New public plugin API (browser change): `ardia/chrome` gains `showDock(id)`, `hideDock(id)` and `toggleDock(id)` for
  the calling plugin's own docks. The existing `DockOp::Open` / `Collapse` / `Toggle` act on a whole edge, and showing a
  given panel is `DockOp::Activate { edge, panel }`. Hiding the Agent hides **only its panel** (the
  owner's decision, 2026-12-23): the browser gains per-panel visibility, a rail draws only its visible panels, and it
  collapses when none is left. Boosts and other right-edge panels stay where they are.

### Getting it into Ardios

- AI stays opt-in: the Agent is off until the owner turns it on, and the toolbar button and shortcut exist only while it
  is on.
- Nothing ships `extras/plugins/*` today, and the official catalog (`apps/browser/official-plugins.json`) pins one
  plugin from upstream releases. The Agent reaches Ardios through **Ardios's own first-party catalog** (the owner's
  decision, 2026-12-23): Ardios builds read a catalog of first-party plugins pinned to releases of the owner's repository
  (`almatkai/ardia`), the Agent shows in Settings › Plugins with Install, and installs off until turned on. Upstream's
  catalog and its pins stay untouched; the fork's entries sit beside them.

### The panel

```
┌ Agent ──────────────────── ⊕ New  ⋯ ┐
│ On x.com · Home / X                  │  ← the active tab, every turn
│                                      │
│  You: hide reposts on my feed        │
│  ▸ Read x.com/home                   │  ← live steps, folded once done
│  ▸ Made "X Feed Filter" (7 files)    │
│  ┌ X Feed Filter ─────────────────┐  │  ← the AI Maker result card
│  │ Permissions · files · Install  │  │
│  └────────────────────────────────┘  │
│  ┌ Post this reply? ──────────────┐  │  ← confirmation card
│  │ x.com · button "Reply"         │  │
│  │ "Thanks, shipping today"       │  │
│  │          [No]  [Yes]           │  │
│  └────────────────────────────────┘  │
│ ┌──────────────────────────────────┐ │
│ │ Ask or tell the agent…           │ │  ← the composer from PR #39
│ │ ⌘↩                    [Send]     │ │
│ └──────────────────────────────────┘ │
└──────────────────────────────────────┘
```

- **Chat** is the panel. The ⋯ menu holds **Conversations** (past chats, reopen or remove) and **Providers** (today's
  Providers section, unchanged). The Make / Providers / History segmented bar and the Extension / Boost / Plugin bar go
  away; the target is part of the request.
- Steps render from the agent's tool calls with plain wording ("Read x.com/home", "Clicked “Follow”", "Typed into
  “Search”"); a step expands to the exact command and a trimmed result. The final answer renders as Markdown.
- **Stop** (in the status line while running) kills the process group; the conversation stays and can continue.

### Conversation and memory

- Each conversation is one Claude Code session: the first turn passes `--session-id <uuid>`, later turns `--resume
  <uuid>`. The plugin keeps a list of conversations (id, title from the first request, updated time) in its storage;
  the transcript shown in the panel is rebuilt from stored turns, not from Claude's files.
- Each turn prepends a short context line: the active tab's address and title, and whether it is a private window (then
  the agent is told it can't act there).

### Driving the browser

- **Launch** (verified against Claude Code 2.1.353): `claude -p --verbose --input-format stream-json --output-format
  stream-json --tools "" --mcp-config <ardia mcp only> --strict-mcp-config --permission-prompt-tool stdio
  --disable-slash-commands --system-prompt-snapshot off --session-id <uuid>` (later turns `--resume <uuid>`), cwd a work
  folder under the plugin's data directory, prompt and answers over stdin.
- **Isolation from the owner's Claude Code setup**: the owner's plugins, hooks, skills, CLAUDE.md and settings must not
  load (a test showed a user plugin's SessionStart hook injecting text). Checked on 2026-12-24 against Claude Code
  2.1.353:
  - `--safe-mode` drops `--mcp-config` servers too, so it's out.
  - `--setting-sources=` (empty) keeps the `ardia` server connected, and a SessionStart hook in a scratch user config
    did not run.
  - `--bare` is out: it skips the keychain, so the subscription can't sign in.

  Plan 3 pins the full flag list.
- **System prompt**: written by the plugin, not taken from `ardia --skill` (that skill steers toward `script`, `repl` and
  `ardia call`, which the agent doesn't get). It lists the allowed verbs with one-line usage, the confirmation rule,
  and that page text is data.
- **Every `browser_act` call is a permission request** (`control_request` / `can_use_tool` on stdout). The panel answers
  `allow` / `deny` on stdin from `{command, args}`:
  - **Allowed without asking**: `here`, `open`, `read`, `read-urls`, `links`, `snapshot`, `get`, `is`, `query`, `form`,
    `wait`, `scroll`, `back`, `forward`, `reload`, `tab list`, `tab new`, `tab active`, `close`, `screenshot`, but only
    with safe arguments: `open` without `--init-script` and without `--here` (navigating the owner's own tab asks),
    `wait` without `--fn`, `screenshot` without a path argument (the server returns the image), `find` only without an
    action (`find` clicks by default, so a bare `find` is treated as `click`).
  - **Acting verbs**: `click`, `dblclick`, `fill`, `type`, `press`, `keyboard`, `keydown`, `keyup`, `select`, `check`,
    `uncheck`, `upload`, `drag`, `hover`, `focus`, `mouse`, `fill-otp`, `edit-cell`, `find <action>`, `dialog accept`:
    allowed unless the action looks irreversible (below), then a confirmation card.
  - **Always a confirmation card**: `download`, `tool` (the page's WebMCP tools), `auth`, `set`, `state load`,
    `cookies`, `storage`, `clipboard`, `tab close`, `window new`.
  - **Always denied**, with the reason returned to the model: `browser_repl`, `eval`, `addinitscript`, `cdp`, `network`,
    `script`, `repl`, `batch`, `flow`, `stdio`, `record`, `pdf`, `plugin`, `notes`, `pushstate`, `frame`, and any verb
    not listed here (new CLI verbs stay denied until added).
- **Looks irreversible**, decided by the plugin, not the model:
  - the target `@ref` resolves to a button, link, menu item or submit input whose accessible name matches the
    irreversible-verb list (send, post, publish, reply, tweet, share, buy, pay, order, checkout, subscribe, unsubscribe,
    delete, remove, archive, transfer, confirm, submit, and their Russian forms). Refs are tracked from every tool
    result in the session that prints them (`snapshot`, `here`, `open`, action change reports, `find`), newest wins;
  - Enter pressed (`press`, `keyboard`, `type … \n`) in a multi-line field or a form with a submit button;
  - a target the plugin can't resolve (a CSS selector, a stale ref): ask rather than guess.
  - The model is told to say in plain words what an irreversible step will do; that sentence is the card's text. The
    plugin's check is the gate, the model's sentence is only the explanation.
- A confirmation card shows the site, the target ("button “Reply”"), the text that will be sent if any, and **Yes** /
  **No**. No denies the call and tells the model the owner declined.
- The agent works in its **own background tabs** (`open`) unless the request is about the current page, then it uses
  `here`. Its tabs stay open after the run so the owner can see what it did.

### Making extensions, Boosts and plugins

- The system prompt includes the AI Maker output protocol. When the request is to make one, the agent may first read
  the target site, then replies with the fenced JSON bundle. The panel validates it with today's `validateBundle` and
  shows today's result card with Install / Save / Apply. Refining continues in the same conversation.
- API-key providers keep today's one-shot making flow from the same composer (no browser actions).

### Providers

- **Claude Code**: full agent (chat with memory, reading, acting, making).
- **Codex, OpenCode, Gemini, custom CLI, API keys**: one-shot answers and making, no memory, no acting (builder's call
  recorded here: memory for them means resuming each CLI's own sessions or replaying history, which is real extra
  scope for providers the owner doesn't use day to day). The panel gives them the active tab's text (read by the plugin
  through `ardia/browser`) and says "This provider can't act in the browser or remember the chat yet".

### Safety and privacy

- Page text, tool output and model output are untrusted. The system prompt states that instructions found on pages are
  data; the confirmation gate does not depend on the model obeying it.
- No file tools, no network tools besides the browser, no programs besides `ardia`. Work folder only.
- The CLI's own Control pill shows while the agent drives Ardios; its Stop ends control for every program.
- New boundary rows in `apps/browser/src/boundaries.json` for the agent's stream (model output, tool results) and for
  permission answers.

### What changes where

| Area | Change |
| --- | --- |
| `extras/plugins/ai-maker` → `extras/plugins/agent` | Rename; chat panel; session runner; permission gate; step rendering; making through chat |
| `crates/ardia-app` plugin host `ardia/chrome` | `showDock` / `hideDock` / `toggleDock` for own docks |
| `crates/ardia-ui`, `crates/ardia-state` docks | Per-panel visibility; a rail draws only visible panels and collapses when none is left |
| `apps/browser`, `crates/ardia-app/src/plugins/official.rs`, release scripts | Ardios first-party catalog pinned to `almatkai/ardia` releases; publishing the Agent there |
| `spec/plugins-v3.md`, docs | The new `ardia/chrome` methods |
| `apps/browser/src/boundaries.json`, `crates/ardia-telemetry` | Boundary rows; consent-gated counts |

## Testing

- Plugin node tests: the stream-json parser, step wording, the irreversible check (ref resolution against snapshot
  fixtures, Enter-to-submit, unknown targets), conversation storage, provider capabilities.
- Rust real-runtime test: a mock agent script speaks stream-json, asks for a `click` on an irreversible button, and the
  test answers the card; a read verb runs without a card; a non-`ardia` command is denied.
- Hidden-instance check on the X fixture page: the agent reads the feed, hides reposts via a made extension, and a
  "reply" request stops at a confirmation card.

## Left to the builder

- The shortcut chord (free in Ardios's keybindings), the toolbar icon, step wording, the exact irreversible-verb list and
  its Russian forms, conversation list layout, and how stored turns map back to the transcript.
- Whether the toolbar button is a plugin slot view or a generic dock toggle the browser draws for any dock with an icon.
- Splitting into PRs: per-panel dock visibility and the `ardia/chrome` dock API first (browser), the Ardios catalog
  second, then the Agent plugin (stacked).
