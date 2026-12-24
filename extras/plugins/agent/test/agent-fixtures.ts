import { mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const AGENT_MOCK = fileURLToPath(new URL("../mock/agent-mock.mjs", import.meta.url));

export type Scenario = { [key: string]: unknown };

export function scenario(content: Scenario): { path: string; command: string[]; runs: () => string[][]; log: () => string[] } {
  const dir = mkdtempSync(join(tmpdir(), "agent-mock-"));
  const path = join(dir, "scenario.json");
  writeFileSync(path, JSON.stringify(content));
  return {
    path,
    command: [process.execPath, AGENT_MOCK, path],
    runs: () => (existsSync(`${path}.argv.json`) ? JSON.parse(readFileSync(`${path}.argv.json`, "utf8")) : []),
    log: () => (existsSync(`${path}.log`) ? readFileSync(`${path}.log`, "utf8").split("\n").filter(Boolean) : []),
  };
}
