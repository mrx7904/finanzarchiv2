// The owner's day (#130, #140): a day written as "YYYY-MM-DD" in local time, never the day of UTC, which just after
// midnight is yesterday.

/** The local day of a moment as "YYYY-MM-DD". */
export function localDay(at: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
}
