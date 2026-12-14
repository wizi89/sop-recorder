import { vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

type Handler = (args: Record<string, unknown> | undefined) => unknown;

/** Answer `invoke` by command name; an unnamed command resolves to undefined.
 *  A handler that throws rejects the call. */
export function mockCommands(handlers: Record<string, Handler>) {
  vi.mocked(invoke).mockImplementation(async (cmd, args) =>
    handlers[cmd]?.(args as Record<string, unknown> | undefined),
  );
}

/** The command names `invoke` was called with, in order. */
export function commandsCalled(): string[] {
  return vi.mocked(invoke).mock.calls.map((c) => c[0]);
}
