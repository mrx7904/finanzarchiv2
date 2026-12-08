// The moves of the frame between the views, each one action of `navigate`: a jump can be gone back, a set cannot.
import type { Dispatch } from "react";
import type { JoinedCard } from "./bindings";
import { bookingSpot, type BookingJump, type EvaluationsPage, type Nav, type NavAction, type Places, type Spot } from "./navigation";
import type { SettingsPageId } from "./settings/Settings";

/** Konten with no bookings open. */
export function accountsOverview(): Places["accounts"] {
  return { bookingsOf: undefined, text: "" };
}

export type Jumps = ReturnType<typeof jumpsOf>;

export function jumpsOf(dispatch: Dispatch<NavAction>, nav: Nav) {
  const openDocument = (focus: number) => dispatch({ type: "jump", to: { view: "documents", place: { focus, orders: false } } });
  /** Chosen in "Umsätze" with its detail. */
  const openBooking = (booking: number) => dispatch({ type: "jump", to: bookingSpot(booking) });
  const openFiltered = (filter: BookingJump) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter } } });
  /** The bookings of a party, all of them. */
  const openParty = (party: number, name: string) => openFiltered({ party: { of: party }, label: name });
  const openSettings = (page: SettingsPageId) => {
    dispatch({ type: "set", spot: { view: "settings", place: { page } } });
    dispatch({ type: "go", view: "settings" });
  };
  return {
    go: (view: Nav["view"]) => dispatch({ type: "go", view }),
    set: (spot: Spot) => dispatch({ type: "set", spot }),
    jump: (to: Spot) => dispatch({ type: "jump", to }),
    openDocument,
    openBooking,
    openFiltered,
    openParty,
    openSettings,
    openBookings: (bookingsOf: { id: number; name: string } | null, text: string) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf, text } } }),
    openRecurring: () => dispatch({ type: "jump", to: { view: "accounts", place: { ...accountsOverview(), recurring: true } } }),
    /** A card of the picture "Zusammenhang": the thing in its view, the arrow leads back. */
    openJoined: (card: JoinedCard) => {
      if (card.document != null) openDocument(card.document);
      else if (card.booking != null) openBooking(card.booking);
      else if (card.account != null) dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: { id: card.account, name: card.name }, text: "" } } });
      else if (card.party != null) openParty(card.party, card.name);
    },
    /** The page is a move inside the view, the arrow leads back. */
    openEvaluations: (page: EvaluationsPage | undefined) => {
      if (nav.view === "evaluations") dispatch({ type: "set", spot: { view: "evaluations", place: { ...nav.places.evaluations, page } } });
      else dispatch({ type: "jump", to: { view: "evaluations", place: { ...nav.places.evaluations, page } } });
    },
  };
}
