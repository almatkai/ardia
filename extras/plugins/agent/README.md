# Agent

A manifest 3 Ardia plugin: a chat panel on the right that works with the AI you already pay for. It
knows which tab you're on, and with Claude Code it reads pages and acts in Ardios for you:

- **Ask about the page.** "Summarize this", "what does this form want", "find the pricing".
- **Tell it what to do.** It opens pages, clicks, fills in fields and searches, and shows every step
  it took. It asks first before anything that can't be undone.
- **Make things.** Chrome extensions (installed unpacked from `~/Ardia Extensions`), Boosts for the
  site you're on (CSS, plus JavaScript that stays off until you turn it on), and Ardia plugins
  (saved to `~/.config/ardia/plugins` and left off until you turn them on).

This plugin is where AI lives in Ardia: the browser itself has none, and nothing here runs until you
turn the plugin on.

## Opening it

The Agent starts hidden. Open it with the toolbar button, **⌘⌥A**, or **Agent: Show or Hide** in the
command bar. Hiding it hides only its panel; a chat in flight keeps going, and **Agent: Stop** ends
it.

The ⋯ menu holds **Conversations** (every chat, newest first, up to 50; open one to carry on where
you left off, or remove it), **Providers**, and **Made things** (everything it installed, applied or
saved, with Remove). **New** starts a fresh chat.

## Acting in the browser

Only **Claude Code** can act. Each message runs one Claude Code process in stream-json mode with the
Agent's own instructions and one tool, `browser_act`, served by `ardia mcp` for this copy of Ardios:

```
claude -p --verbose --input-format stream-json --output-format stream-json --tools "" \
  --mcp-config '{"mcpServers":{"ardia":{"command":"ardia","args":["mcp","--data-dir","<data dir>"]}}}' \
  --strict-mcp-config --disallowed-tools mcp__ardia__browser_repl \
  --permission-prompt-tool stdio --permission-mode manual --setting-sources= \
  --disable-slash-commands --system-prompt <rules> [--model M] (--session-id <id> | --resume <id>)
```

It uses your own Claude Code sign-in and doesn't load your Claude Code settings, hooks or other MCP
servers. A chat resumes the same Claude session; if Claude no longer has it, the Agent starts a new
one and says so.

It needs the `ardia` command: install **Command Line** and turn on **Let programs control Ardia** in
Settings › Plugins. When something is missing (Claude Code, its sign-in, the `ardia` command, control,
or the MCP connection) the panel says which, and how to fix it.

### What it may do without asking

Every tool call goes through the Agent's gate before it runs. The gate looks only at the command and
the page elements earlier results showed, never at what the model or the page says.

- **Allowed:** reading and looking (`read`, `snapshot`, `here`, `get`, `wait`, screenshots to the
  chat), opening and moving between pages, scrolling, hovering, focusing, typing and filling, choosing
  options, ticking boxes, listing and opening tabs, and Enter in a search field.
- **Asks first:** a click on anything whose name reads like sending, posting, replying, sharing,
  buying, paying, ordering, subscribing, deleting, confirming or submitting (Post, Send, Pay,
  Delete, Подтвердить and the like), a click on an
  element it can't name, Enter outside a search field, `find`, uploads, downloads, accepting a
  dialog, closing a tab, opening a window, and anything touching cookies, storage, the clipboard or
  sign-in. The card shows the site, the element, the text it would send and why it asks. **No**
  tells the model not to try another way.
- **Never:** running JavaScript in the page, init scripts, saving files to disk, the REPL, and any
  command the gate doesn't know.

Private windows stay out of reach: the Agent can't see a private tab or act in it.

### Other providers

Codex, Gemini CLI, OpenCode, a custom command and the API keys answer and make things, but can't act
in the browser or remember the chat yet. They see the active tab's address and title, not its text.

## Providers

Add as many as you like, rename them, and pick one for each request.

| Provider | How it connects |
| --- | --- |
| Claude Code | The stream-json agent above; for making things alone, `claude -p --output-format text --no-session-persistence --strict-mcp-config --disable-slash-commands [--model M] --append-system-prompt <rules> --tools ""`, request on stdin |
| OpenAI Codex (ChatGPT) | `codex exec --skip-git-repo-check --ephemeral --sandbox read-only --color never -o <file> [-m M] -`, request on stdin, answer read from the file |
| Gemini CLI | `gemini [-m M] -p <request>` |
| OpenCode | `opencode run --format json [-m M] <request>` |
| Custom command | Your program and arguments, with the request added as the last argument; the answer is its output |
| Anthropic API | `POST https://api.anthropic.com/v1/messages` with `x-api-key` and `anthropic-version: 2023-06-01`; default model `claude-sonnet-5-5` |
| OpenAI API | `POST https://api.openai.com/v1/chat/completions`; default model `gpt-5` |
| OpenRouter | `POST https://openrouter.ai/api/v1/chat/completions`; default model `openrouter/auto` |
| Google Gemini API | `POST https://generativelanguage.googleapis.com/v1beta/models/<model>:streamGenerateContent?alt=sse` with `x-goog-api-key`; default model `gemini-pro-latest` |
| Custom OpenAI-compatible server | `POST <base URL>/chat/completions` (Ollama, LM Studio and others); the key is optional |

API answers stream, so **Stop** ends a request at once. Every model name can be changed.
**Test Connection** lists models (or checks the key on OpenRouter), so it spends no tokens.

### Subscriptions and keys

- **Subscriptions go through the official command-line tool you're signed in to.** Agent runs it
  on your login `PATH` and never asks for, sees or stores your password or tokens; the tool keeps its
  own sign-in. Sign in once in Terminal (`claude`, `codex login`, `gemini`, `opencode auth login`).
  **Find Installed Tools** adds every one it finds by running `--version`.
- A Claude Pro or Max plan can only be used through Claude Code. A ChatGPT plan works through Codex.
- **API keys are billed by the provider** to the key's account. They're kept only in the system
  keychain (`ardia/secrets`), shown masked, and scrubbed from error messages. Provider settings
  without keys are kept in plugin storage. A key is only ever sent to a custom server over https,
  unless the server is on this computer.

## How making works

The model is told to answer with one JSON object in a ```json fence:

```json
{ "name": "Short Name", "summary": "What it does.", "files": [{ "path": "manifest.json", "content": "…" }] }
```

Agent treats the answer as untrusted. It reads the first fenced bundle (or the first balanced
`{…}` holding a `files` list) and checks it before showing anything:

- Paths are relative, use `/`, and have no `..`, hidden parts, backslashes or control characters.
  Each target allows only its own file types.
- At most 50 files, 512 KB each, 2 MB in all.
- A Chrome extension needs a `manifest.json` with `manifest_version` 3, a name and a version, no
  `update_url`, and every file it names. Its permissions, sites and sensitive permissions are listed
  before you press **Install**.
- A plugin needs a `plugin.json` with `"manifest": 3`, an id that isn't one of Ardia's own plugins
  (or Agent), every file it names, and the capabilities its docks and shortcuts need. What it asks
  for is listed before you press **Save**.
- A Boost is `boost.css` and `boost.js` only, each under 256 KB.

Agent never runs the code it gets. Extensions load unpacked through Ardia's engine
(`ac_extensions_install` with the folder's absolute path), plugins stay off until you turn them on
in Settings › Plugins, and a Boost's JavaScript stays off until you turn on **Run JavaScript**.
Boosts are read and applied through Ardia's `boosts.get` and `boosts.set`; removing one puts back the CSS, JavaScript and on/off state the site had before, and keeps colors, fonts and hidden elements you set in the Boost panel.

When the bundle is a Boost, it's for the site the Agent was on when it finished.

## Where files go

| What | Where |
| --- | --- |
| Extensions | `~/Ardia Extensions/<name>/` |
| Plugins | `~/.config/ardia/plugins/<id>/` |
| Provider settings, chats, made things and their files | the Agent's plugin storage |
| Claude Code's working folder | `work/` in the Agent's plugin storage |
| API keys | The system keychain |

Agent only writes and deletes inside those two folders, and only deletes files it wrote.

## Commands

| Command | Shortcut | What it does |
| --- | --- | --- |
| Agent: Show or Hide | ⌘⌥A | Shows or hides the panel |
| Agent: Stop | | Stops the chat turn or request in flight, and answers **No** to a waiting card |

## Trying it without spending anything

Two mocks stand in for real models, and the tests use them:

- `mock/agent-mock.mjs` speaks Claude Code's stream-json from a scenario file
  (`node mock/agent-mock.mjs <scenario.json>`): it says text, calls `browser_act`, waits for the
  gate's answer, and logs what it heard next to the scenario.
- `mock/maker-mock.sh` answers every request with a fixed extension, Boost or plugin. Add it as a
  **Custom command** provider to try making things.
- `mock/ardia-mock.sh ok|off|broken` stands in for the `ardia` command.

## Install

Copy this folder to `~/.config/ardia/plugins/agent`, then turn it on in
Settings › Plugins after reviewing what it asks for. Ardios also lists it in Settings › Plugins, off
until you turn it on.

## Test

```sh
node --test extras/plugins/agent/test/*.test.ts
```
