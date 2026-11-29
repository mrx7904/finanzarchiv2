// The answers of the core in the window (#59): every failure is read, and an answer that a newer question overtook is
// thrown away.
import type { CommandError } from "./bindings";

export type Answer<T> = { status: "ok"; data: T } | { status: "error"; error: CommandError };

/** The data of an answer, or `null` after `failed` got the German message of the core. */
export function dataOr<T>(answer: Answer<T>, failed: (message: string) => void): T | null {
  if (answer.status === "ok") return answer.data;
  failed(answer.error.message);
  return null;
}

/**
 * Keeps the newest of overlapping requests: `begin()` marks a new one and returns a test that stays true only while no
 * later request began. A search, a year or a category that changed while the core still answered the old one so never
 * shows the old answer.
 */
export function newest() {
  let count = 0;
  return {
    begin() {
      count += 1;
      const mine = count;
      return () => mine === count;
    },
  };
}

/** Runs `run` once the input rested for `ms`, a newer input cancels the older (the search of Umsätze, 200 ms). */
export function settleAfter(ms: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (run: () => void) => {
    if (timer !== undefined) clearTimeout(timer);
    timer = setTimeout(run, ms);
  };
}

/** The message of the first answer that failed, for a view that shows what did load and says what did not. */
export function firstFailure(...answers: { status: "ok" | "error"; error?: CommandError }[]): string | null {
  for (const answer of answers) if (answer.status === "error" && answer.error) return answer.error.message;
  return null;
}
