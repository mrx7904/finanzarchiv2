// The geometry of Konten in four steps (#91), pure and tested in konten.test.ts: how many months a row of an account
// shows, and how the table of statements shares its height.
import type { Step } from "../ui";

/** The months the table of #91 gives each step. */
const MONTHS: Record<Step, number> = { S: 12, M: 24, L: 60, XL: 60 };
/** A field of a month is at least this wide. */
export const FIELD_LEAST = 14;

/** The months that fit a row of `width` at a step: the step's own count, fewer where a field would be narrower than 14 px. */
export function monthsFor(step: Step, width: number): number {
  return Math.max(1, Math.min(MONTHS[step], Math.floor(width / FIELD_LEAST)));
}

/** A table shares its height among its rows, each between 30 and 90 px, and shows as many as fit at the least height. */
export const ROW = { least: 30, most: 90 } as const;
export function tableRows(height: number, statements: number): { count: number; height: number } {
  const fit = Math.max(1, Math.floor(height / ROW.least));
  const count = Math.max(0, Math.min(statements, fit));
  if (count === 0) return { count: 0, height: ROW.least };
  return { count, height: Math.max(ROW.least, Math.min(ROW.most, Math.floor(height / count))) };
}
