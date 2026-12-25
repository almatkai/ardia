export type CommandEvent = { on: (listener: (event: { command: string }) => void) => unknown };

export function wireCommands(events: { command: CommandEvent; fired: CommandEvent }, run: (id: string) => void): void {
  events.command.on((event) => run(event.command));
}
