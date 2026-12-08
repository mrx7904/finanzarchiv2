// The navigation of the app (knowledge/decision-views.md, "How one moves"): one state without a routing package. It
// holds the view, the place inside each view, and a stack of the places a jump left.
import type { BookingDirection, BookingParty } from "./bindings";
import type { ReviewAt } from "./review/Review";
import type { SettingsPageId } from "./settings/Settings";

/** A filter a jump from a figure sets on Umsätze: a period, a category, and the words of its mark. */
export type BookingJump = { from?: string; to?: string; category?: number; label: string; direction?: BookingDirection; withoutCategory?: boolean; /** A party, or "Ohne Partei". */ party?: BookingParty; /** Exactly these bookings, such as those of a savings hint. */ bookings?: number[]; /** Every category but these, as "Übrige" of a chart sums them. */ exceptCategories?: number[] };

export type EvaluationsPage = "gehalt" | "spartipps";

export type Places = {
  review: ReviewAt;
  /** The document chosen in Dokumente, whether its page "Bestellungen" is open, and a state a jump set. */
  documents: { focus: number | null; orders: boolean; state?: string };
  /** In Konten: the account whose bookings are open, all of them (null), or none open (undefined); and a text a jump set. */
  accounts: { bookingsOf: { id: number; name: string } | null | undefined; text: string; recurring?: boolean; filter?: BookingJump; booking?: number };
  /** The year of Auswertungen, null for the newest, and its page "Gehalt" or "Spartipps". */
  evaluations: { year: number | null; page?: EvaluationsPage };
  /** Start has no place of its own. */
  start: Record<string, never>;
  /** Steuern keeps its year inside the view. */
  taxes: Record<string, never>;
  /** The chat keeps the chosen chat inside the view. */
  chat: Record<string, never>;
  /** The page of Einstellungen. */
  settings: { page: SettingsPageId };
};

export type ViewId = keyof Places;

/** A view with its place. */
export type Spot = { [V in ViewId]: { view: V; place: Places[V] } }[ViewId];

export type Nav = { view: ViewId; places: Places; back: Spot[] };

export type NavAction =
  /** The sidebar: the view keeps its place, the way back of jumps is left. */
  | { type: "go"; view: ViewId }
  /** A move inside a view. */
  | { type: "set"; spot: Spot }
  /** A jump from a thing to the thing that belongs to it. */
  | { type: "jump"; to: Spot }
  | { type: "back" };

export const initialNav: Nav = {
  view: "documents",
  places: {
    review: { group: null, question: null },
    documents: { focus: null, orders: false },
    accounts: { bookingsOf: undefined, text: "" },
    settings: { page: "ordner" },
    evaluations: { year: null },
    start: {},
    taxes: {},
    chat: {},
  },
  back: [],
};

/** The place of one booking: all bookings, no filter, the booking chosen with its detail. */
export function bookingSpot(booking: number): Spot {
  return { view: "accounts", place: { bookingsOf: null, text: "", booking } };
}

/** How many places a jump keeps to go back to. */
export const BACK_LIMIT = 30;

export function navigate(nav: Nav, action: NavAction): Nav {
  switch (action.type) {
    case "go":
      return { ...nav, view: action.view, back: [] };
    case "set":
      return { ...put(nav, action.spot), view: nav.view };
    case "jump":
      return { ...put(nav, action.to), back: [...nav.back, here(nav)].slice(-BACK_LIMIT) };
    case "back": {
      const to = nav.back.at(-1);
      if (!to) return nav;
      return { ...put(nav, to), back: nav.back.slice(0, -1) };
    }
  }
}

function here(nav: Nav): Spot {
  return { view: nav.view, place: nav.places[nav.view] } as Spot;
}

function put(nav: Nav, spot: Spot): Nav {
  return { ...nav, view: spot.view, places: { ...nav.places, [spot.view]: spot.place } };
}

/**
 * The place a URL of the dev server names, for the check of the views: `view` (documents, review, accounts,
 * settings), `orders` for Bestellungen, `bookings` (`all` or an account id) for Umsätze, `page` for Einstellungen.
 * Anything else keeps the start. The release never reads it.
 */
export function navFromUrl(nav: Nav, search: string): Nav {
  const params = new URLSearchParams(search);
  const view = params.get("view");
  if (!isView(view)) return nav;
  const places = { ...nav.places };
  if (view === "documents") places.documents = { focus: params.has("focus") ? Number(params.get("focus")) : null, orders: params.has("orders") };
  if (view === "accounts") {
    const bookings = params.get("bookings");
    places.accounts = { bookingsOf: bookings === null ? undefined : bookings === "all" ? null : { id: Number(bookings), name: "Konto" }, text: "", recurring: params.has("recurring") };
  }
  if (view === "evaluations") {
    const page = params.get("page");
    places.evaluations = { year: null, page: page === "gehalt" || page === "spartipps" ? page : undefined };
  }
  if (view === "settings") places.settings = { page: (params.get("page") ?? "ordner") as Places["settings"]["page"] };
  return { ...nav, view, places };
}

function isView(name: string | null): name is ViewId {
  return name !== null && Object.keys(initialNav.places).includes(name);
}
