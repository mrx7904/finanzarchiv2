import { describe, expect, it } from "vitest";
import { BACK_LIMIT, bookingSpot, initialNav, navFromUrl, navigate, type Nav } from "./navigation";

const account = { id: 3, name: "Girokonto" };

function inAccounts(): Nav {
  let nav = navigate(initialNav, { type: "go", view: "accounts" });
  nav = navigate(nav, { type: "set", spot: { view: "accounts", place: { bookingsOf: account, text: "" } } });
  return nav;
}

describe("a jump to one booking (#58)", () => {
  it("opens all bookings without a filter with the booking chosen, and goes back to where it began", () => {
    let nav = navigate(initialNav, { type: "go", view: "chat" });
    nav = navigate(nav, { type: "jump", to: bookingSpot(812) });
    expect(nav.view).toBe("accounts");
    expect(nav.places.accounts).toEqual({ bookingsOf: null, text: "", booking: 812 });
    nav = navigate(nav, { type: "back" });
    expect(nav.view).toBe("chat");
  });

  it("replaces a filter and a text that stood in Umsätze", () => {
    let nav = navigate(initialNav, { type: "set", spot: { view: "accounts", place: { bookingsOf: account, text: "Miete", filter: { from: "2026-01-01", label: "2026" } } } });
    nav = navigate(nav, { type: "jump", to: bookingSpot(5) });
    expect(nav.places.accounts.text).toBe("");
    expect(nav.places.accounts.filter).toBeUndefined();
    expect(nav.places.accounts.bookingsOf).toBeNull();
  });
});

describe("the navigation", () => {
  it("keeps the place of a view when the owner comes back by the sidebar", () => {
    let nav = inAccounts();
    nav = navigate(nav, { type: "go", view: "documents" });
    expect(nav.view).toBe("documents");
    nav = navigate(nav, { type: "go", view: "accounts" });
    expect(nav.places.accounts.bookingsOf).toEqual(account);
  });

  it("opens a jump in the target's view and goes back to where it came from", () => {
    let nav = inAccounts();
    nav = navigate(nav, { type: "jump", to: { view: "documents", place: { focus: 42, orders: false } } });
    expect(nav.view).toBe("documents");
    expect(nav.places.documents.focus).toBe(42);
    expect(nav.back).toHaveLength(1);
    nav = navigate(nav, { type: "back" });
    expect(nav.view).toBe("accounts");
    expect(nav.places.accounts.bookingsOf).toEqual(account);
    expect(nav.back).toHaveLength(0);
    // With the stack empty, back does nothing.
    expect(navigate(nav, { type: "back" })).toBe(nav);
  });

  it("goes back from a jump from a jump one place at a time", () => {
    let nav = inAccounts();
    nav = navigate(nav, { type: "jump", to: { view: "documents", place: { focus: 42, orders: false } } });
    nav = navigate(nav, { type: "jump", to: { view: "documents", place: { focus: 7, orders: false } } });
    expect(nav.back.map((spot) => spot.view)).toEqual(["accounts", "documents"]);
    nav = navigate(nav, { type: "back" });
    expect(nav.places.documents.focus).toBe(42);
    nav = navigate(nav, { type: "back" });
    expect(nav.view).toBe("accounts");
  });

  it("leaves the way back when the owner changes the view by the sidebar", () => {
    let nav = inAccounts();
    nav = navigate(nav, { type: "jump", to: { view: "documents", place: { focus: 42, orders: false } } });
    nav = navigate(nav, { type: "go", view: "review" });
    expect(nav.back).toHaveLength(0);
  });

  it("moves inside a view without a way back and keeps at most a limit of places", () => {
    let nav = navigate(initialNav, { type: "set", spot: { view: "documents", place: { focus: 1, orders: false } } });
    expect(nav.back).toHaveLength(0);
    for (let at = 0; at < BACK_LIMIT + 5; at += 1) nav = navigate(nav, { type: "jump", to: { view: "documents", place: { focus: at, orders: false } } });
    expect(nav.back).toHaveLength(BACK_LIMIT);
  });
});

describe("the place a URL of the dev server names (#51)", () => {
  it("opens a view, a sub page or a page of Einstellungen, and nothing else", () => {
    expect(navFromUrl(initialNav, "?view=accounts&bookings=all").places.accounts.bookingsOf).toBeNull();
    expect(navFromUrl(initialNav, "?view=accounts&bookings=3").places.accounts.bookingsOf?.id).toBe(3);
    expect(navFromUrl(initialNav, "?view=documents&orders").places.documents.orders).toBe(true);
    expect(navFromUrl(initialNav, "?view=settings&page=modell").places.settings.page).toBe("modell");
    expect(navFromUrl(initialNav, "?view=nothing")).toBe(initialNav);
  });
});
