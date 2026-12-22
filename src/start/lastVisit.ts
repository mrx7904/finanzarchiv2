// When the owner looked at Start last, so "Neu seit" means since then. A visit is every look within a few hours: the
// news of the morning stay through the morning, and a glance at another view does not use them up. It belongs to the
// computer, as the width of a column does.
import { readText, write } from "../ui/layout";

const VISIT_MS = 3 * 60 * 60 * 1000;

type Store = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** The end of the visit before this one, null for the first; and remembers that the owner looks now. */
export function lookNow(now: Date, store?: Store | null): string | null {
  const seen = readText("start.seen", store);
  const at = seen === null ? Number.NaN : Date.parse(seen);
  let since = readText("start.since", store);
  if (Number.isNaN(at)) since = null;
  else if (now.getTime() - at > VISIT_MS) since = seen;
  write("start.since", since, store);
  write("start.seen", now.toISOString(), store);
  return since;
}

const DAY_MS = 24 * 60 * 60 * 1000;

const midnight = (at: Date) => new Date(at.getFullYear(), at.getMonth(), at.getDate()).getTime();

/** "Neu seit gestern", and what stands there when nothing came. */
export function newsTitle(since: string | null, came: boolean, now: Date): string {
  if (!came) return "Zuletzt gekommen";
  if (since === null) return "Neu in den letzten 7 Tagen";
  const at = new Date(since);
  // Rounded, since a day of the change of the clock has 23 or 25 hours.
  const days = Math.round((midnight(now) - midnight(at)) / DAY_MS);
  const two = (n: number) => String(n).padStart(2, "0");
  if (days <= 0) return `Neu seit ${two(at.getHours())}:${two(at.getMinutes())} Uhr`;
  if (days === 1) return "Neu seit gestern";
  return `Neu seit dem ${two(at.getDate())}.${two(at.getMonth() + 1)}.`;
}

export function moreDocuments(more: number): string {
  return more === 1 ? "und 1 weiteres Dokument" : `und ${more} weitere Dokumente`;
}
