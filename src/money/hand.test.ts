import { describe, expect, it } from "vitest";
import { removalGoes } from "./HandDialogs";
import { centsText, signed, typedCents } from "./hand";

describe("amounts typed for a booking by hand (#68)", () => {
  it("reads the ways a German amount is written, and nothing else", () => {
    expect(typedCents("12,50")).toBe(1250);
    expect(typedCents("1.234,56")).toBe(123456);
    expect(typedCents("1.234")).toBe(123400);
    expect(typedCents("12.5")).toBe(1250);
    expect(typedCents("3")).toBe(300);
    expect(typedCents(" 7,05 € ")).toBe(705);
    expect(typedCents("-3")).toBe(300);
    expect(typedCents("")).toBeNull();
    expect(typedCents("zwölf")).toBeNull();
    expect(typedCents("1,234")).toBeNull();
  });

  it("takes the direction from the choice, not from a sign", () => {
    expect(signed(1250, false)).toBe(-1250);
    expect(signed(-1250, true)).toBe(1250);
    expect(centsText(-123456)).toBe("1234,56");
  });
});

describe("removalGoes (#123)", () => {
  it("names the account, then its bookings and moves where it has any", () => {
    expect(removalGoes("Bargeld", { bookings: 0, moves: 0 })).toEqual(["Das Konto Bargeld"]);
    expect(removalGoes("Bargeld", { bookings: 1, moves: 1 })).toEqual(["Das Konto Bargeld", "Eine Buchung von Hand", "Eine Umbuchung in dieses Konto"]);
    expect(removalGoes("Bargeld", { bookings: 12, moves: 3 })).toEqual(["Das Konto Bargeld", "12 Buchungen von Hand", "3 Umbuchungen in dieses Konto"]);
  });
});
