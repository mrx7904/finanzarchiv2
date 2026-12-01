// How the window writes an amount of whole cents. One place, so a chart, a list and a figure read alike.

/** Cents as the window shows them; money in with a "+" when asked. */
export function euros(cents: number, plus = false): string {
  const magnitude = Math.abs(cents);
  const text = `${Math.floor(magnitude / 100).toLocaleString("de-DE")},${String(magnitude % 100).padStart(2, "0")} €`;
  return cents < 0 ? `-${text}` : plus ? `+${text}` : text;
}

/** Whole euros, for the labels of an axis and the figures in a small cell. */
export function wholeEuros(cents: number): string {
  const rounded = Math.round(cents / 100);
  return `${rounded < 0 ? "-" : ""}${Math.abs(rounded).toLocaleString("de-DE")} €`;
}
