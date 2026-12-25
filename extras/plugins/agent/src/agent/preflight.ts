import type { ProcessHub, RunResult } from "../cli.ts";
import { Cancel } from "../session.ts";
import { KINDS, missingProblem, versionPlan } from "../providers.ts";
import type { Provider } from "../providers.ts";

export type ProblemKind = "no-claude" | "signed-out" | "no-ardia" | "cli-control-off" | "mcp-failed" | "failed";
export type Problem = { kind: ProblemKind; text: string; fix: string };

export const CHECK_TIMEOUT_MS = 15_000;

export const PROBLEMS = {
  noArdia: { kind: "no-ardia", text: "The ardia command isn't installed.", fix: "Install Command Line in Settings › Plugins." },
  controlOff: { kind: "cli-control-off", text: "Ardios doesn't let programs control it right now.", fix: "Turn on Let programs control Ardia in Settings › Plugins › Command Line." },
  mcpFailed: { kind: "mcp-failed", text: "The Agent couldn't reach Ardios through ardia mcp.", fix: "Check that Command Line is installed and turned on in Settings › Plugins, then try again." },
  signedOut: { kind: "signed-out", text: "Claude Code isn't signed in.", fix: "Run claude once in Terminal to sign in." },
} as const satisfies Record<string, Problem>;

const CONTROL_OFF = /control is off|no control socket|let programs control/i;
const SIGNED_OUT = /not logged in|please run \/login|invalid api key|oauth token|authentication/i;

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function firstLine(text: string): string {
  return text.trim().split("\n")[0]?.trim().slice(0, 300) ?? "";
}

export function failed(text: string): Problem {
  return { kind: "failed", text, fix: "Try again." };
}

export function signedOut(text: string): boolean {
  return SIGNED_OUT.test(text);
}

async function run(processes: ProcessHub, command: string, args: string[]): Promise<RunResult> {
  const cancel = new Cancel();
  const timer = setTimeout(() => cancel.cancel("It didn't answer within 15 seconds."), CHECK_TIMEOUT_MS);
  try {
    return await processes.run({ command, args, stdin: null }, cancel);
  } finally {
    clearTimeout(timer);
    cancel.cancel();
  }
}

export async function preflight(processes: ProcessHub, provider: Provider, ardia: string[], dataDir: string): Promise<Problem | null> {
  const version = versionPlan(provider);
  try {
    const result = await run(processes, version.command, version.args);
    if (result.code !== 0) return failed(firstLine(result.stderr) || `${version.command} --version exited with code ${result.code}.`);
  } catch (error) {
    return { kind: "no-claude", text: missingProblem(provider, messageOf(error)), fix: KINDS.claude.install };
  }
  const [program = "ardia", ...prefix] = ardia;
  try {
    const result = await run(processes, program, [...prefix, "--version"]);
    if (result.code !== 0) return PROBLEMS.noArdia;
  } catch {
    return PROBLEMS.noArdia;
  }
  try {
    const result = await run(processes, program, [...prefix, "--data-dir", dataDir, "tabs", "--json"]);
    if (result.code === 0) return null;
    const said = `${result.stderr}\n${result.stdout}`;
    if (CONTROL_OFF.test(said)) return PROBLEMS.controlOff;
    return failed(firstLine(result.stderr) || `ardia exited with code ${result.code}.`);
  } catch (error) {
    return failed(messageOf(error));
  }
}
