export const ACT_TOOL = "mcp__ardia__browser_act";
export const REPL_TOOL = "mcp__ardia__browser_repl";

export type Launch = { session: string; resume: boolean; model: string; dataDir: string; system: string; ardia: string[] };

export function mcpConfig(ardia: string[], dataDir: string): string {
  const [command = "ardia", ...prefix] = ardia;
  return JSON.stringify({ mcpServers: { ardia: { command, args: [...prefix, "mcp", "--data-dir", dataDir] } } });
}

export function launchArgs(launch: Launch): string[] {
  const model = launch.model.trim();
  return [
    "-p",
    "--verbose",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--tools",
    "",
    "--mcp-config",
    mcpConfig(launch.ardia, launch.dataDir),
    "--strict-mcp-config",
    "--disallowed-tools",
    REPL_TOOL,
    "--permission-prompt-tool",
    "stdio",
    "--permission-mode",
    "manual",
    "--setting-sources=",
    "--disable-slash-commands",
    "--system-prompt",
    launch.system,
    ...(model ? ["--model", model] : []),
    launch.resume ? "--resume" : "--session-id",
    launch.session,
  ];
}
