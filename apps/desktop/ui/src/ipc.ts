// The chrome's way to the app (ADR-31): commands, the core's JSON door, and events, straight on
// window.__TAURI_INTERNALS__ (no @tauri-apps/api: docs/decisions/2026-12-08-desktop-ui-layer.md).

interface Internals {
  invoke(cmd: string, args?: Record<string, unknown>): Promise<unknown>;
  transformCallback(callback: (message: unknown) => void, once?: boolean): number;
  metadata: { currentWebview: { label: string } };
}

function tauri(): Internals {
  return (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
}

export function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return tauri().invoke(cmd, args) as Promise<T>;
}

/** The core's error: its kind (`InvalidInput`, `NotFound`, …) and message. */
export class CoreError extends Error {
  constructor(
    readonly kind: string,
    message: string,
  ) {
    super(message);
  }
}

/** A core method through ct_call: its `ok` value, or a CoreError with the core's kind and message. */
export async function core<T>(method: string, args: Record<string, unknown> = {}): Promise<T> {
  const raw = await call<string>("ct_call", { method, args: JSON.stringify(args) });
  const answer = JSON.parse(raw) as { ok?: T; err?: { kind: string; message: string } };
  if (answer.err) throw new CoreError(answer.err.kind, answer.err.message);
  return answer.ok as T;
}

/**
 * Calls `fn` with each payload of `event` sent to this chrome; the returned function stops
 * listening. Each window has its own chrome, and Tauri hands an `Any` listener events sent to any
 * webview, so the target is this one.
 */
export async function listen<T>(event: string, fn: (payload: T) => void): Promise<() => void> {
  const handler = tauri().transformCallback((message) => fn((message as { payload: T }).payload));
  const target = { kind: "Webview", label: tauri().metadata.currentWebview.label };
  const id = await call<number>("plugin:event|listen", { event, target, handler });
  return () => void call("plugin:event|unlisten", { event, eventId: id });
}
