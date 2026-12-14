// The events of the stand-in of the core (src/dev/mock.ts): what the window listens to, and what the dev answers tell
// it, as the core tells it through Tauri. In the dev server only.
import type { Args } from "./mockArchive";

type Heard = (message: { event: string; payload: unknown; id: number }) => void;

const callbacks = new Map<number, Heard>();
const listeners = new Map<number, { event: string; callback: number }>();
let next = 0;

/** Keeps a function of the window under a number, as Tauri's `transformCallback` does. */
export function keepCallback(callback: Heard): number {
  next += 1;
  callbacks.set(next, callback);
  return next;
}

/** `plugin:event|listen`: the window listens to an event with a kept function. */
export function listen(args: Args): number {
  next += 1;
  listeners.set(next, { event: String(args?.event), callback: Number(args?.handler) });
  return next;
}

/** `plugin:event|unlisten`. */
export function unlisten(args: Args): void {
  listeners.delete(Number(args?.eventId));
}

/** Tells every listener of `event`. */
export function emit(event: string, payload: unknown): void {
  for (const [id, listener] of listeners) if (listener.event === event) callbacks.get(listener.callback)?.({ event, payload, id });
}
