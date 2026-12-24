import type { Child, ViewContext } from "ardia/ui";
import { Markdown, Modal, ScrollView, TextInput } from "ardia/widgets";
import { active, activeChanged } from "ardia/tabs";
import { agent, maker, startRuntime } from "./runtime.ts";
import type { ProviderDraft, Result } from "./maker.ts";
import type { Pending, Step, Turn } from "./agent/agent.ts";
import type { Summary } from "./agent/conversations.ts";
import { followStamp } from "./follow.ts";
import { KINDS, KIND_ORDER, formatCommandLine, isCli, parseCommandLine } from "./providers.ts";
import type { Provider, ProviderKind } from "./providers.ts";
import { TARGETS, siteOf, tildePath } from "./targets.ts";
import { masked, maskedEdit, sizeLabel } from "./mask.ts";
import { extensionOf } from "./validate.ts";
import type { Entry } from "./history.ts";

type Tab = ReturnType<typeof active>;

type Confirm = { kind: "provider" | "entry" | "conversation"; id: string; title: string; message: string; label: string } | null;

type Page = "chat" | "conversations" | "providers" | "made";

type Form = { draft: ProviderDraft; command: string; secret: string } | null;

const PREVIEW_CHARS = 64 * 1024;

const LANGUAGES: Record<string, string> = {
  js: "js",
  mjs: "js",
  jsx: "jsx",
  ts: "ts",
  tsx: "tsx",
  json: "json",
  css: "css",
  html: "html",
  md: "markdown",
  svg: "xml",
};

function Button(props: { label: string; onClick: () => void; primary?: boolean; danger?: boolean; muted?: boolean }) {
  const tone = props.primary ? "bg-accent text-accent-foreground" : props.danger ? "bg-surface-hover text-danger" : props.muted ? "bg-surface text-muted" : "bg-surface-hover";
  return (
    <div class={`px-3 py-1 rounded-full text-xs cursor-pointer shrink-0 ${tone}`} onClick={() => props.onClick()}>
      {props.label}
    </div>
  );
}

function Field(props: { placeholder: string; value: string; onChange: (value: string) => void; onSubmit?: (value: string) => void }) {
  return <TextInput placeholder={props.placeholder} value={props.value} onChange={props.onChange} onSubmit={props.onSubmit ?? (() => {})} />;
}

function Composer(props: {
  placeholder: string;
  value: string;
  onChange: (value: string) => void;
  onSend: (value: string) => void;
  action: string;
  minLines: number;
  busy: boolean;
  onStop?: () => void;
}) {
  const ready = !props.busy && props.value.trim() !== "";
  const stop = props.onStop;
  return (
    <div class="flex flex-col rounded-xl bg-background border border-border shrink-0">
      <TextInput class="border-0 px-3 pt-2" multiline minLines={props.minLines} maxLines={8} placeholder={props.placeholder} value={props.value} onChange={props.onChange} onSubmit={props.onSend} />
      <div class="flex flex-row items-center justify-between gap-2 pl-3 pr-2 pb-2">
        <div class="text-xs text-muted">{props.busy ? "Working…" : "⌘↩"}</div>
        {props.busy ? stop ? <Button label="Stop" danger onClick={() => stop()} /> : null : <Button label={props.action} primary={ready} muted={!ready} onClick={() => props.onSend(props.value)} />}
      </div>
    </div>
  );
}

function SecretField(props: { placeholder: string; secret: string; onChange: (value: string) => void }) {
  return (
    <Field placeholder={props.placeholder} value={masked(props.secret)} onChange={(shown: string) => props.onChange(maskedEdit(props.secret, shown))} />
  );
}

function Toggle(props: { on: boolean; label: string; onToggle: () => void }) {
  return (
    <div class="flex flex-row items-center gap-2 cursor-pointer" onClick={() => props.onToggle()}>
      <div class={props.on ? "w-8 h-4 rounded-full bg-accent" : "w-8 h-4 rounded-full bg-surface-hover border border-border"}>
        <div class={props.on ? "size-4 rounded-full bg-accent-foreground ml-4" : "size-4 rounded-full bg-muted"} />
      </div>
      <div class="text-xs">{props.label}</div>
    </div>
  );
}

function Status() {
  const view = maker.view;
  const seconds = view.startedAt ? Math.max(0, Math.floor((Date.now() - view.startedAt) / 1000)) : 0;
  return (
    <div class="flex flex-col gap-1 shrink-0">
      {view.busy ? (
        <div class="flex flex-row items-center justify-between gap-2">
          <div class="text-xs text-muted truncate">{`${view.busy}${view.startedAt ? ` ${seconds} s` : ""}${view.progress ? ` · ${view.progress}` : ""}`}</div>
          {view.startedAt ? <Button label="Stop" danger onClick={() => maker.stop()} /> : null}
        </div>
      ) : null}
      {view.error ? (
        <div class="flex flex-row items-start gap-2">
          <div class="flex-1 min-w-0 text-xs text-danger">
            <Markdown source={view.error} />
          </div>
          <Button label="Dismiss" muted onClick={() => maker.dismiss()} />
        </div>
      ) : null}
      {view.notice && !view.error ? <div class="text-xs text-muted">{view.notice}</div> : null}
    </div>
  );
}

function statusLine(provider: Provider): { text: string; tone: string } {
  const status = maker.view.status[provider.id];
  if (!isCli(provider.kind)) {
    const hint = maker.view.keyHints[provider.id] ?? "";
    if (status && status.state !== "unknown") return { text: `${hint} · ${status.text}`, tone: status.state === "ok" ? "text-success" : status.state === "checking" ? "text-muted" : "text-danger" };
    return { text: hint || "No key saved", tone: "text-muted" };
  }
  if (!status) return { text: "Not checked yet", tone: "text-muted" };
  return { text: status.text, tone: status.state === "ok" ? "text-success" : status.state === "checking" ? "text-muted" : "text-danger" };
}

function ProviderRow(props: { provider: Provider; onEdit: () => void; onRemove: () => void }) {
  const { provider } = props;
  const line = statusLine(provider);
  const model = provider.model || (isCli(provider.kind) ? "default model" : KINDS[provider.kind].defaultModel);
  const selected = maker.view.selected === provider.id;
  return (
    <div class={selected ? "flex flex-col gap-1 p-2 rounded-lg bg-surface-hover" : "flex flex-col gap-1 p-2 rounded-lg bg-surface"}>
      <div class="flex flex-row items-center justify-between gap-2">
        <div class="flex flex-col min-w-0">
          <div class="text-sm font-semibold truncate">{provider.name}</div>
          <div class="text-xs text-muted truncate">{`${KINDS[provider.kind].label} · ${provider.kind === "custom-cli" ? formatCommandLine(provider.command) : model}`}</div>
        </div>
        {selected ? <div class="text-xs text-muted shrink-0">In use</div> : <Button label="Use" onClick={() => void maker.select(provider.id)} />}
      </div>
      <div class={`text-xs ${line.tone}`}>{line.text}</div>
      <div class="flex flex-row flex-wrap gap-2">
        <Button label={isCli(provider.kind) ? "Check" : "Test Connection"} onClick={() => void maker.testProvider(provider.id)} />
        <Button label="Edit" onClick={() => props.onEdit()} />
        <Button label="Remove" danger onClick={() => props.onRemove()} />
      </div>
    </div>
  );
}

function ProviderForm(props: { form: NonNullable<Form>; setForm: (form: Form) => void; hint: string | null }) {
  const { form, setForm } = props;
  const { draft } = form;
  const info = KINDS[draft.kind];
  const edit = (patch: Partial<ProviderDraft>) => setForm({ ...form, draft: { ...draft, ...patch } });
  const save = () => {
    let commandLine = draft.commandLine;
    if (draft.kind === "custom-cli") {
      try {
        commandLine = parseCommandLine(form.command);
      } catch (error) {
        maker.fail(error instanceof Error ? error.message : String(error));
        return;
      }
    }
    const next: ProviderDraft = { ...draft, commandLine, key: form.secret ? form.secret : null };
    void maker.saveProvider(next).then((saved) => {
      if (saved) setForm(null);
    });
  };
  return (
    <div class="flex flex-col gap-2 p-2 rounded-lg bg-surface">
      <div class="text-sm font-semibold">{draft.id ? `Edit ${draft.name}` : `Add ${info.label}`}</div>
      {info.via === "cli" ? (
        <div class="text-xs text-muted">
          {draft.kind === "custom-cli"
            ? info.install
            : `Uses the ${info.label} you're signed in to on this computer, so requests count against your own subscription. Agent never sees your password or tokens. ${info.install}`}
        </div>
      ) : (
        <div class="text-xs text-muted">
          {draft.kind === "custom-api"
            ? "Any server with an OpenAI-compatible /chat/completions endpoint, like Ollama or LM Studio. The key is optional."
            : `API usage is billed by ${info.label.replace(/ API$/, "")} to the key's account. The key stays in your system keychain.${info.keysUrl ? ` Get one at ${info.keysUrl}` : ""}`}
        </div>
      )}
      <Field placeholder="Name" value={draft.name} onChange={(value) => edit({ name: value })} />
      {draft.kind === "custom-cli" ? (
        <Field placeholder="Command, like my-ai --print" value={form.command} onChange={(value) => setForm({ ...form, command: value })} />
      ) : (
        <Field placeholder={info.modelHint} value={draft.model} onChange={(value) => edit({ model: value })} />
      )}
      {draft.kind === "custom-api" ? <Field placeholder="http://localhost:11434/v1" value={draft.baseUrl} onChange={(value) => edit({ baseUrl: value })} /> : null}
      {info.via === "api" ? (
        <div class="flex flex-col gap-1">
          <SecretField placeholder={draft.id ? "New API key (leave empty to keep the saved one)" : draft.kind === "custom-api" ? "API key (optional)" : "API key"} secret={form.secret} onChange={(value) => setForm({ ...form, secret: value })} />
          {draft.id && props.hint ? (
            <div class="flex flex-row items-center justify-between gap-2">
              <div class="text-xs text-muted truncate">{draft.removeKey ? "The saved key will be removed" : props.hint}</div>
              {props.hint !== "No key saved" ? <Button label={draft.removeKey ? "Keep Key" : "Remove Key"} muted onClick={() => edit({ removeKey: !draft.removeKey })} /> : null}
            </div>
          ) : null}
        </div>
      ) : null}
      <div class="flex flex-row gap-2">
        <Button label="Save" primary onClick={save} />
        <Button label="Cancel" onClick={() => setForm(null)} />
      </div>
    </div>
  );
}

function Providers(props: { form: Form; setForm: (form: Form) => void; confirm: (confirm: Confirm) => void }) {
  const { form, setForm } = props;
  const adding = form !== null && form.draft.id === null;
  const providers = maker.view.providers;
  const start = (kind: ProviderKind) => {
    const draft = maker.draftFor(kind);
    setForm({ draft, command: "", secret: "" });
  };
  return (
    <div class="flex flex-col gap-3">
      <div class="text-xs text-muted">
        Add the AI subscriptions and keys the Agent can use. Claude Code can read pages and act in Ardios; the others answer and make things. Command-line tools use the account you're signed in to; API keys are billed by the provider.
      </div>
      {providers.length === 0 && !form ? <div class="text-sm text-muted">No providers yet.</div> : null}
      {providers.map((provider) =>
        form && form.draft.id === provider.id ? (
          <ProviderForm key={provider.id} form={form} setForm={setForm} hint={maker.view.keyHints[provider.id] ?? null} />
        ) : (
          <ProviderRow
            key={provider.id}
            provider={provider}
            onEdit={() => {
              const draft = maker.draftOf(provider.id);
              if (draft) setForm({ draft, command: formatCommandLine(draft.commandLine), secret: "" });
            }}
            onRemove={() =>
              props.confirm({
                kind: "provider",
                id: provider.id,
                title: `Remove ${provider.name}?`,
                message: isCli(provider.kind) ? "Agent stops using it. Your sign-in stays with the tool." : "Agent stops using it and deletes its key from your keychain.",
                label: "Remove",
              })
            }
          />
        ),
      )}
      {form && adding ? <ProviderForm form={form} setForm={setForm} hint={null} /> : null}
      {!form ? (
        <div class="flex flex-col gap-2">
          <div class="text-xs font-semibold">Use a subscription you're signed in to</div>
          <div class="flex flex-row flex-wrap gap-2">
            {KIND_ORDER.filter((kind) => isCli(kind)).map((kind) => (
              <Button key={kind} label={KINDS[kind].label} onClick={() => start(kind)} />
            ))}
            <Button label="Find Installed Tools" primary onClick={() => void maker.detect()} />
          </div>
          <div class="text-xs font-semibold">Use an API key</div>
          <div class="flex flex-row flex-wrap gap-2">
            {KIND_ORDER.filter((kind) => !isCli(kind)).map((kind) => (
              <Button key={kind} label={KINDS[kind].label} onClick={() => start(kind)} />
            ))}
          </div>
          <div class="text-xs text-muted">A Claude Pro or Max plan works only through Claude Code. A ChatGPT plan works through Codex.</div>
        </div>
      ) : null}
    </div>
  );
}

function preview(path: string, content: string): string {
  const language = LANGUAGES[extensionOf(path)] ?? "";
  const shown = content.length > PREVIEW_CHARS ? `${content.slice(0, PREVIEW_CHARS)}\n…` : content;
  let longest = 2;
  for (const run of shown.match(/`{3,}/g) ?? []) longest = Math.max(longest, run.length);
  const fence = "`".repeat(longest + 1);
  const note = content.length > PREVIEW_CHARS ? `\n\nShowing the first ${PREVIEW_CHARS / 1024} KB.` : "";
  return `${fence}${language}\n${shown}\n${fence}${note}`;
}

const CHANGE_LABELS = { new: "new", changed: "changed", same: "unchanged", removed: "removed" };

function ResultCard(props: { result: Result; open: string | null; setOpen: (path: string | null) => void; refine: string; setRefine: (text: string) => void }) {
  const { result } = props;
  const { checked } = result;
  const target = checked.target;
  const info = TARGETS[target];
  const home = maker.homeDir();
  const where = target === "boost" ? `For ${result.site ?? "this site"}` : result.destination ? tildePath(result.destination, home) : "";
  const busy = maker.view.busy !== null;
  const hasJs = target === "boost" && checked.js.trim() !== "";
  const pending = result.changes.some((change) => change.kind !== "same") || !result.applied;
  const submit = (text: string) => {
    const value = text.trim();
    if (!value || busy) return;
    props.setRefine("");
    void maker.refine(value);
  };
  return (
    <div class="flex flex-col gap-2 p-3 rounded-lg bg-surface">
      <div class="flex flex-row items-start justify-between gap-2">
        <div class="flex flex-col min-w-0">
          <div class="text-sm font-semibold truncate">{checked.bundle.name}</div>
          <div class="text-xs text-muted">{`${info.noun} · ${result.providerName}`}</div>
          {where ? <div class="text-xs text-muted">{where}</div> : null}
        </div>
        <Button label="Close" muted onClick={() => maker.clearResult()} />
      </div>
      {checked.bundle.summary ? (
        <div class="text-sm">
          <Markdown source={checked.bundle.summary} />
        </div>
      ) : null}
      {checked.access.length || checked.warnings.length ? (
        <div class="flex flex-col gap-1 p-2 rounded-lg bg-background">
          {checked.access.map((line, index) => (
            <div key={`a${index}`} class="text-xs">
              {line}
            </div>
          ))}
          {checked.warnings.map((line, index) => (
            <div key={`w${index}`} class="text-xs text-danger">
              {line}
            </div>
          ))}
        </div>
      ) : null}
      <div class="flex flex-col gap-1">
        {result.changes.map((change) => {
          const file = checked.bundle.files.find((each) => each.path === change.path);
          const expanded = props.open === change.path;
          return (
            <div key={change.path} class="flex flex-col gap-1">
              <div class="flex flex-row items-center justify-between gap-2 cursor-pointer" onClick={() => props.setOpen(expanded ? null : change.path)}>
                <div class="text-xs truncate">{`${expanded ? "▾" : "▸"} ${change.path}`}</div>
                <div class={change.kind === "removed" ? "text-xs text-danger shrink-0" : change.kind === "same" ? "text-xs text-muted shrink-0" : "text-xs text-success shrink-0"}>
                  {`${change.kind === "removed" ? "" : `${sizeLabel(change.size)} · `}${CHANGE_LABELS[change.kind]}`}
                </div>
              </div>
              {expanded && file ? (
                <div class="text-xs">
                  <Markdown source={preview(file.path, file.content)} />
                </div>
              ) : null}
            </div>
          );
        })}
      </div>
      {hasJs ? (
        <div class="flex flex-col gap-1">
          <Toggle on={result.jsEnabled} label="Run JavaScript on this site" onToggle={() => void maker.setJavaScript(!result.jsEnabled)} />
          <div class="text-xs text-muted">JavaScript stays off until you turn it on. Read boost.js first and turn it on only if you trust it.</div>
        </div>
      ) : null}
      {result.blocked ? <div class="text-xs text-danger">{result.blocked}</div> : null}
      {!busy ? (
        <div class="flex flex-row flex-wrap gap-2">
          {!result.blocked && pending ? <Button label={result.applied || result.entryId ? `${info.action} Changes` : info.action} primary onClick={() => void maker.commit()} /> : null}
          {result.applied && target !== "boost" ? <Button label="Open Folder" onClick={() => void maker.openFolder()} /> : null}
        </div>
      ) : null}
      {target === "extension" && !result.applied ? <div class="text-xs text-muted">Check what it asks for above. Install loads it unpacked from its folder.</div> : null}
      {target === "plugin" && !result.applied ? <div class="text-xs text-muted">Save writes it to your plugins folder. It stays off until you turn it on in Settings › Plugins.</div> : null}
      <Composer
        placeholder="Ask for a change, like “add a dark mode”"
        value={props.refine}
        onChange={(value: string) => props.setRefine(value)}
        onSend={submit}
        action="Send"
        minLines={2}
        busy={busy}
      />
    </div>
  );
}

function when(stamp: number): string {
  if (!stamp) return "";
  const date = new Date(stamp);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

function History(props: { confirm: (confirm: Confirm) => void }) {
  const entries = maker.view.history;
  const home = maker.homeDir();
  const removal = (entry: Entry): string => {
    if (entry.target === "extension") return `This uninstalls the extension and deletes its folder ${tildePath(entry.location, home)}.`;
    if (entry.target === "plugin") return `This deletes the plugin folder ${tildePath(entry.location, home)}. Turn the plugin off first if it's running.`;
    return entry.installed
      ? entry.previousBoost
        ? `This puts ${entry.location}'s Boost back to how it was before Agent changed it.`
        : `This clears the CSS and JavaScript Agent added to ${entry.location}'s Boost.`
      : "Agent forgets it. Nothing was applied.";
  };
  return (
    <div class="flex flex-col gap-2">
      {entries.length === 0 ? <div class="text-sm text-muted">Things you install, apply or save show up here.</div> : null}
      {entries.map((entry) => (
        <div key={entry.id} class="flex flex-col gap-1 p-2 rounded-lg bg-surface">
          <div class="flex flex-row items-center justify-between gap-2">
            <div class="flex flex-col min-w-0">
              <div class="text-sm font-semibold truncate">{entry.name}</div>
              <div class="text-xs text-muted truncate">
                {`${TARGETS[entry.target].noun} · ${entry.target === "boost" ? entry.location : tildePath(entry.location, home)} · ${when(entry.updatedAt)}${entry.installed ? "" : " · not installed"}`}
              </div>
            </div>
          </div>
          <div class="flex flex-row gap-2">
            <Button label="Open" onClick={() => void maker.openEntry(entry.id)} />
            <Button
              label="Remove"
              danger
              onClick={() => props.confirm({ kind: "entry", id: entry.id, title: `Remove ${entry.name}?`, message: removal(entry), label: "Remove" })}
            />
          </div>
        </div>
      ))}
    </div>
  );
}

const MENU: readonly { page: Page; label: string }[] = [
  { page: "conversations", label: "Conversations" },
  { page: "providers", label: "Providers" },
  { page: "made", label: "Made things" },
];

function Header(props: { page: Page; menu: boolean; setMenu: (open: boolean) => void; setPage: (page: Page) => void }) {
  const title = props.page === "chat" ? "Agent" : MENU.find((item) => item.page === props.page)?.label ?? "Agent";
  return (
    <div class="flex flex-col gap-2 px-3 pt-3 pb-2 shrink-0 border-b border-border">
      <div class="flex flex-row items-center justify-between gap-2">
        <div class="flex flex-row items-center gap-2 min-w-0">
          {props.page === "chat" ? null : <Button label="Back" muted onClick={() => props.setPage("chat")} />}
          <div class="text-sm font-semibold truncate">{title}</div>
        </div>
        <div class="flex flex-row items-center gap-2 shrink-0">
          <Button
            label="New"
            muted={agent.view.busy}
            onClick={() => {
              agent.newConversation();
              props.setPage("chat");
              props.setMenu(false);
            }}
          />
          <Button label="⋯" muted={!props.menu} onClick={() => props.setMenu(!props.menu)} />
        </div>
      </div>
      {props.menu ? (
        <div class="flex flex-col p-1 rounded-lg bg-surface">
          {MENU.map((item) => (
            <div
              key={item.page}
              class={item.page === props.page ? "px-2 py-1 rounded-md bg-surface-hover text-xs font-semibold cursor-pointer" : "px-2 py-1 rounded-md text-xs cursor-pointer"}
              onClick={() => {
                props.setPage(item.page);
                props.setMenu(false);
              }}
            >
              {item.label}
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}

function ContextLine(props: { tab: Tab }) {
  const tab = props.tab as { url: string; title: string; incognito?: boolean; private?: boolean } | null;
  if (!tab) return <div class="text-xs text-muted shrink-0">No tab is open.</div>;
  if (tab.incognito === true || tab.private === true) return <div class="text-xs text-muted shrink-0">This tab is in a private window. The Agent can't see it.</div>;
  const site = siteOf(tab.url);
  if (!site) return <div class="text-xs text-muted shrink-0">The Agent sees web pages only.</div>;
  return <div class="text-xs text-muted truncate shrink-0">{tab.title ? `On ${site} · ${tab.title}` : `On ${site}`}</div>;
}

const STEP_MARKS: Record<Step["state"], string> = { running: "…", done: "✓", denied: "✕", failed: "!" };

function StepRow(props: { step: Step; open: boolean; toggle: () => void }) {
  const { step } = props;
  const tone = step.state === "denied" || step.state === "failed" ? "text-danger" : "text-muted";
  return (
    <div class="flex flex-col gap-1">
      <div class="flex flex-row items-center gap-2 cursor-pointer" onClick={() => props.toggle()}>
        <div class={`text-xs shrink-0 ${tone}`}>{STEP_MARKS[step.state]}</div>
        <div class="text-xs text-muted truncate">{step.label}</div>
      </div>
      {props.open && step.detail ? (
        <div class="text-xs">
          <Markdown source={preview("step.txt", step.detail)} />
        </div>
      ) : null}
    </div>
  );
}

function TurnView(props: { turn: Turn; index: number; open: string | null; setOpen: (key: string | null) => void; result: Child }) {
  const { turn } = props;
  if (turn.role === "you") {
    return (
      <div class="flex flex-row justify-end">
        <div class="max-w-full px-3 py-2 rounded-xl bg-surface-hover text-sm">{turn.text}</div>
      </div>
    );
  }
  return (
    <div class="flex flex-col gap-2">
      {turn.steps.length ? (
        <div class="flex flex-col gap-1 p-2 rounded-lg bg-surface">
          {turn.steps.map((step) => {
            const key = `${props.index}:${step.id}`;
            return <StepRow key={key} step={step} open={props.open === key} toggle={() => props.setOpen(props.open === key ? null : key)} />;
          })}
        </div>
      ) : null}
      {turn.text ? (
        <div class="text-sm">
          <Markdown source={turn.text} />
        </div>
      ) : null}
      {turn.note ? <div class="text-xs text-muted">{turn.note}</div> : null}
      {props.result}
    </div>
  );
}

function ConfirmCard(props: { pending: Pending }) {
  const { card } = props.pending;
  return (
    <div class="flex flex-col gap-2 p-3 rounded-lg bg-surface border border-border shrink-0">
      <div class="text-xs text-muted">{`On ${card.site}`}</div>
      <div class="text-sm font-semibold">{card.target}</div>
      {card.text ? <div class="text-sm p-2 rounded-md bg-background">{card.text}</div> : null}
      <div class="text-xs text-muted">{card.why}</div>
      <div class="flex flex-row gap-2 justify-end">
        <Button label="No" onClick={() => agent.answer(false)} />
        <Button label="Yes" primary onClick={() => agent.answer(true)} />
      </div>
    </div>
  );
}

function ProblemLine() {
  const problem = agent.view.problem;
  if (!problem) return null;
  return (
    <div class="flex flex-row items-start gap-2 p-2 rounded-lg bg-surface shrink-0">
      <div class="flex flex-col flex-1 min-w-0 gap-1">
        <div class="text-xs text-danger">{problem.text}</div>
        <div class="text-xs text-muted">{problem.fix}</div>
      </div>
      <Button label="Dismiss" muted onClick={() => agent.dismissProblem()} />
    </div>
  );
}

function Chat(props: {
  tab: Tab;
  draft: string;
  setDraft: (text: string) => void;
  open: string | null;
  setOpen: (key: string | null) => void;
  refine: string;
  setRefine: (text: string) => void;
  setPage: (page: Page) => void;
}) {
  const view = agent.view;
  const result = maker.view.result;
  const lastMade = view.turns.reduce((found, turn, index) => (turn.resultId ? index : found), -1);
  const send = (text: string) => {
    if (view.busy || !text.trim()) return;
    props.setDraft("");
    void agent.send(text);
  };
  return (
    <div class="flex flex-col flex-1 min-h-0 gap-3">
      <ContextLine tab={props.tab} />
      <ScrollView direction="vertical" class="flex-1 min-h-0" scrollTop={1e9} scrollNonce={followStamp(view)}>
        <div class="flex flex-col gap-3">
          {maker.view.providers.length === 0 ? (
            <div class="flex flex-col gap-2 p-2 rounded-lg bg-surface">
              <div class="text-xs">Add Claude Code or another AI you use to start.</div>
              <div class="flex flex-row gap-2">
                <Button label="Add a Provider" primary onClick={() => props.setPage("providers")} />
              </div>
            </div>
          ) : null}
          {view.turns.length === 0 && maker.view.providers.length ? (
            <div class="text-sm text-muted">Ask about this page, tell the Agent what to do here, or ask it to make an extension, a Boost or a plugin.</div>
          ) : null}
          {view.turns.map((turn, index) => (
            <TurnView
              key={`t${index}`}
              turn={turn}
              index={index}
              open={props.open}
              setOpen={props.setOpen}
              result={index === lastMade && result ? <ResultCard result={result} open={props.open} setOpen={props.setOpen} refine={props.refine} setRefine={props.setRefine} /> : null}
            />
          ))}
          {view.pending ? <ConfirmCard pending={view.pending} /> : null}
          <ProblemLine />
          <Status />
        </div>
      </ScrollView>
      <div class="shrink-0">
        <Composer
          placeholder="Ask or tell the agent…"
          value={props.draft}
          onChange={(value: string) => props.setDraft(value)}
          onSend={send}
          action="Send"
          minLines={2}
          busy={view.busy}
          onStop={() => agent.stop()}
        />
      </div>
    </div>
  );
}

function Conversations(props: { confirm: (confirm: Confirm) => void; setPage: (page: Page) => void }) {
  const list = agent.conversations();
  return (
    <div class="flex flex-col gap-2">
      {list.length === 0 ? <div class="text-sm text-muted">Your chats with the Agent show up here.</div> : null}
      {list.map((summary: Summary) => (
        <div key={summary.id} class={summary.id === agent.view.conversation ? "flex flex-col gap-1 p-2 rounded-lg bg-surface-hover" : "flex flex-col gap-1 p-2 rounded-lg bg-surface"}>
          <div class="text-sm font-semibold truncate">{summary.title || "Untitled chat"}</div>
          <div class="text-xs text-muted">{when(summary.updatedAt)}</div>
          <div class="flex flex-row gap-2">
            <Button
              label="Open"
              onClick={() =>
                void agent.reopen(summary.id).then((opened) => {
                  if (opened) props.setPage("chat");
                })
              }
            />
            <Button
              label="Remove"
              danger
              onClick={() =>
                props.confirm({ kind: "conversation", id: summary.id, title: "Remove this chat?", message: "The Agent forgets this chat. Things it made stay where they are.", label: "Remove" })
              }
            />
          </div>
        </div>
      ))}
    </div>
  );
}

export default function AgentPanel(_props: {}, cx: ViewContext<{}>) {
  const [, setVersion] = cx.useState<number>(0);
  const [tab, setTab] = cx.useState<Tab>(() => active());
  const [draft, setDraft] = cx.useState<string>("");
  const [refine, setRefine] = cx.useState<string>("");
  const [open, setOpen] = cx.useState<string | null>(null);
  const [form, setForm] = cx.useState<Form>(null);
  const [confirm, setConfirm] = cx.useState<Confirm>(null);
  const [page, setPage] = cx.useState<Page>("chat");
  const [menu, setMenu] = cx.useState<boolean>(false);
  const lease = cx.useRef<number>(0);
  const agentLease = cx.useRef<number>(0);
  if (!lease.current) {
    startRuntime();
    const rerender = () => setVersion((version) => version + 1);
    lease.current = maker.attach(rerender);
    agentLease.current = agent.attach(rerender);
    activeChanged.on((next: Tab) => setTab(next));
    setInterval(() => {
      maker.beat(lease.current);
      agent.beat(agentLease.current);
      if (maker.view.startedAt) rerender();
    }, 1000);
  }
  const decide = (yes: boolean) => {
    const pending = confirm;
    setConfirm(null);
    if (!yes || !pending) return;
    if (pending.kind === "provider") void maker.removeProvider(pending.id);
    else if (pending.kind === "entry") void maker.removeEntry(pending.id);
    else void agent.forget(pending.id);
  };
  const ready = maker.view.ready && agent.view.ready;
  return (
    <div class="flex flex-col size-full bg-background text-foreground">
      <Header page={page} menu={menu} setMenu={setMenu} setPage={setPage} />
      <div class={page === "chat" && ready ? "flex flex-col flex-1 min-h-0 p-3" : "flex flex-col flex-1 min-h-0 gap-3 p-3 overflow-y-scroll"}>
        {!ready ? (
          <div class="text-sm text-muted">Loading…</div>
        ) : page === "providers" ? (
          <Providers form={form} setForm={setForm} confirm={setConfirm} />
        ) : page === "made" ? (
          <History confirm={setConfirm} />
        ) : page === "conversations" ? (
          <Conversations confirm={setConfirm} setPage={setPage} />
        ) : (
          <Chat tab={tab} draft={draft} setDraft={setDraft} open={open} setOpen={setOpen} refine={refine} setRefine={setRefine} setPage={setPage} />
        )}
      </div>
      <Modal
        open={confirm !== null}
        title={confirm?.title ?? ""}
        message={confirm?.message ?? ""}
        confirmLabel={confirm?.label ?? "OK"}
        cancelLabel="Cancel"
        destructive
        onConfirm={() => decide(true)}
        onCancel={() => decide(false)}
        onDismiss={() => decide(false)}
      />
    </div>
  );
}
