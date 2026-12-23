# AI Maker

A manifest 3 Ardia plugin that makes things for your browser with the AI you already pay for. Describe
what you want in the right dock and AI Maker writes it:

- **Chrome extensions**, installed unpacked from a folder in `~/Ardia Extensions`.
- **Boosts** for the site you're on: CSS, plus JavaScript that stays off until you turn it on.
- **Ardia plugins**, saved to `~/.config/ardia/plugins` and left off until you turn them on.

Ask for changes ("make the button blue") and AI Maker shows which files change before you install
them again. History lists everything it made, and Remove uninstalls or deletes it (a Boost goes
back to how it was before AI Maker changed it).

This plugin is where AI lives in Ardia: the browser itself has none, and nothing here runs until you
turn the plugin on.

## Providers

Add as many as you like, rename them, and pick one for each request.

| Provider | How it connects |
| --- | --- |
| Claude Code | `claude -p --output-format text --no-session-persistence --strict-mcp-config --disable-slash-commands [--model M] --append-system-prompt <rules> --tools ""`, request on stdin |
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

- **Subscriptions go through the official command-line tool you're signed in to.** AI Maker runs it
  on your login `PATH` and never asks for, sees or stores your password or tokens; the tool keeps its
  own sign-in. Sign in once in Terminal (`claude`, `codex login`, `gemini`, `opencode auth login`).
  **Find Installed Tools** adds every one it finds by running `--version`.
- A Claude Pro or Max plan can only be used through Claude Code. A ChatGPT plan works through Codex.
- **API keys are billed by the provider** to the key's account. They're kept only in the system
  keychain (`ardia/secrets`), shown masked, and scrubbed from error messages. Provider settings
  without keys are kept in plugin storage. A key is only ever sent to a custom server over https,
  unless the server is on this computer.

## How a request works

The model is told to answer with one JSON object in a ```json fence:

```json
{ "name": "Short Name", "summary": "What it does.", "files": [{ "path": "manifest.json", "content": "…" }] }
```

AI Maker treats the answer as untrusted. It reads the first fenced bundle (or the first balanced
`{…}` holding a `files` list) and checks it before showing anything:

- Paths are relative, use `/`, and have no `..`, hidden parts, backslashes or control characters.
  Each target allows only its own file types.
- At most 50 files, 512 KB each, 2 MB in all.
- A Chrome extension needs a `manifest.json` with `manifest_version` 3, a name and a version, no
  `update_url`, and every file it names. Its permissions, sites and sensitive permissions are listed
  before you press **Install**.
- A plugin needs a `plugin.json` with `"manifest": 3`, an id that isn't one of Ardia's own plugins
  (or AI Maker), every file it names, and the capabilities its docks and shortcuts need. What it asks
  for is listed before you press **Save**.
- A Boost is `boost.css` and `boost.js` only, each under 256 KB.

AI Maker never runs the code it gets. Extensions load unpacked through Ardia's engine
(`ac_extensions_install` with the folder's absolute path), plugins stay off until you turn them on
in Settings › Plugins, and a Boost's JavaScript stays off until you turn on **Run JavaScript**.
Boosts are read and applied through Ardia's `boosts.get` and `boosts.set`; removing one puts back the CSS, JavaScript and on/off state the site had before, and keeps colors, fonts and hidden elements you set in the Boost panel.

When the active tab matters (always for a Boost, and for the others when you turn on **Tell the AI
which page I'm on**), its address and title go to the model with the request.

## Where files go

| What | Where |
| --- | --- |
| Extensions | `~/Ardia Extensions/<name>/` |
| Plugins | `~/.config/ardia/plugins/<id>/` |
| Provider settings, history and the files of each thing made | AI Maker's plugin storage |
| API keys | The system keychain |

AI Maker only writes and deletes inside those two folders, and only deletes files it wrote.

## Commands

| Command | What it does |
| --- | --- |
| AI Maker: Make an Extension | Switches the panel to extensions |
| AI Maker: Boost This Site with AI | Switches the panel to a Boost for the active site |
| AI Maker: Make a Plugin | Switches the panel to plugins |
| AI Maker: Stop | Stops the request in flight |

Closing the panel also stops a request in flight.

## Trying it without spending anything

Add a **Custom command** provider whose command is the full path to `mock/ai-maker-mock.sh`. It
answers every request with a fixed extension, Boost or plugin, so you can try the whole flow
without calling a model. The tests use it too.

## Install

Copy this folder to `~/.config/ardia/plugins/ai-maker`, then turn it on in
Settings › Plugins after reviewing what it asks for. Open AI Maker in the right dock rail.

## Test

```sh
node --test extras/plugins/ai-maker/test/*.test.ts
```
