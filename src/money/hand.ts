// The amounts of a booking by hand as the owner types them: "12,50", "1.234,56", "-3", "12.5". Whole cents, or null where
// the text is no amount. The direction comes from the choice "Ausgabe" or "Einnahme", never from a sign the owner forgot.

export function typedCents(text: string): number | null {
  const plain = text.replace(/\s|€/g, "").replace(/^[-+]/, "");
  if (!/^\d{1,3}(\.\d{3})*(,\d{1,2})?$|^\d+([.,]\d{1,2})?$/.test(plain)) return null;
  const normal = /,\d{1,2}$/.test(plain) || /^\d{1,3}(\.\d{3})+$/.test(plain) ? plain.replace(/\./g, "").replace(",", ".") : plain.replace(",", ".");
  const cents = Math.round(Number(normal) * 100);
  return Number.isFinite(cents) ? cents : null;
}

/** Out is negative, in positive. */
export function signed(cents: number, incoming: boolean): number {
  return incoming ? Math.abs(cents) : -Math.abs(cents);
}

/** The cents as the owner typed them back into the field: "1234,56". */
export function centsText(cents: number): string {
  const whole = Math.abs(cents);
  return `${Math.floor(whole / 100)},${String(whole % 100).padStart(2, "0")}`;
}

/** A balance or a value, which may be below zero: the sign the owner typed counts. */
export function typedSignedCents(text: string): number | null {
  const cents = typedCents(text);
  if (cents === null) return null;
  return text.trim().startsWith("-") ? -cents : cents;
}

/** A balance or a value back into its field, with its minus. */
export function signedCentsText(cents: number): string {
  return `${cents < 0 ? "-" : ""}${centsText(cents)}`;
}
