// The geometry of Konten in four steps: how many months a row of an account shows, and how the table of statements
// shares its height.
import type { Step } from "../ui";

/** The months knowledge/decision-views.md, "Konten in four steps", gives each step. */
const MONTHS_OF_STEP: Record<Step, number> = { S: 12, M: 24, L: 60, XL: 60 };
const FIELD_LEAST_PX = 14;
const ROW_PX = { least: 30, most: 90 } as const;

/** The step's own count of months, fewer where a field would be narrower than 14 px. */
export function monthsFor(step: Step, width: number): number {
  return Math.max(1, Math.min(MONTHS_OF_STEP[step], Math.floor(width / FIELD_LEAST_PX)));
}

/** A table shares its height among its rows, each between 30 and 90 px, and shows as many as fit at the least height. */
export function tableRows(height: number, statements: number): { count: number; height: number } {
  const fit = Math.max(1, Math.floor(height / ROW_PX.least));
  const count = Math.max(0, Math.min(statements, fit));
  if (count === 0) return { count: 0, height: ROW_PX.least };
  return { count, height: Math.max(ROW_PX.least, Math.min(ROW_PX.most, Math.floor(height / count))) };
}
