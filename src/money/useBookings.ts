// The state of "Umsätze": the filters, the bookings chosen, and the months loaded from the core under the filters. The
// view calls these hooks in the order they stand here, so the core is asked in the order the view always asked it.
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { newest } from "../answers";
import { type AccountRow, type BookingMonths, type BookingRow, type CategoryRow, commands } from "../bindings";
import { pick } from "../documents/pick";
import { isKey } from "../keys";
import type { BookingJump } from "../navigation";
import { bookingFilter, periodRange } from "./describe";
import { appendMonths } from "./loaded";

/** The words typed come to the search this long after the last key. */
const SEARCH_AFTER_MS = 200;
/** At S the next months load while the end of the list is this near. */
const LOAD_AHEAD = "400px 0px";

/** What the menu of the account offers: its opening balance where its statements give none, bookings by hand. */
export function useAccountMenu(account: { id: number } | null) {
  const [renaming, setRenaming] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [accountRow, setAccountRow] = useState<AccountRow | null>(null);
  const [opening, setOpening] = useState(false);
  const [adding, setAdding] = useState(false);
  const [kindOpen, setKindOpen] = useState(false);
  useEffect(() => {
    if (!account) {
      setAccountRow(null);
      return;
    }
    // failure: the menu offers only what every account has; the list itself says what failed.
    void commands.listAccounts().then((result) => setAccountRow(result.status === "ok" ? (result.data.find((row) => row.id === account.id) ?? null) : null));
  }, [account, opening, kindOpen]);
  return { renaming, setRenaming, removing, setRemoving, accountRow, opening, setOpening, adding, setAdding, kindOpen, setKindOpen };
}

/** The search and the filters of the list, with the period, the category and the direction a jump set. */
export function useBookingFilters(account: { id: number } | null, jumped: string, jump: BookingJump | undefined, onClearText?: () => void) {
  /** "" (any time), a year, a month ("2026-03") or "range" with the two dates below. */
  const [period, setPeriod] = useState("");
  const [rangeFrom, setRangeFrom] = useState("");
  const [rangeTo, setRangeTo] = useState("");
  const [direction, setDirection] = useState("");
  const [withDocument, setWithDocument] = useState("");
  const [category, setCategory] = useState("");
  const [typed, setTyped] = useState("");
  const [search, setSearch] = useState("");
  const text = jumped || search;
  useEffect(() => {
    const timer = window.setTimeout(() => setSearch(typed), SEARCH_AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [typed]);
  const typeOverJump = (value: string) => {
    if (jumped) onClearText?.();
    setTyped(value);
  };
  const clearSearch = () => {
    setTyped("");
    setSearch("");
  };
  /** A choice the owner makes after a jump wins over the jump's of the same kind. */
  const filterNow = (offset: number) => {
    const own = periodRange(period, rangeFrom, rangeTo);
    const jumpCategory = jump?.withoutCategory ? "none" : jump?.category !== undefined ? String(jump.category) : "";
    const chosenCategory = category || jumpCategory;
    const from = period ? own.from : (jump?.from ?? own.from);
    const to = period ? own.to : (jump?.to ?? own.to);
    return { ...bookingFilter(account?.id ?? null, from, to, chosenCategory, text, offset, undefined, direction || jump?.direction || "", withDocument), party: jump?.party ?? null, bookings: jump?.bookings ?? null, exceptCategories: jump?.exceptCategories ?? null };
  };
  return { period, setPeriod, rangeFrom, setRangeFrom, rangeTo, setRangeTo, direction, setDirection, withDocument, setWithDocument, category, setCategory, typed, typeOverJump, clearSearch, text, filterNow };
}
export type BookingFilters = ReturnType<typeof useBookingFilters>;

/** The booking chosen, the several chosen by Strg and Umschalt, and a booking by hand just removed with its "Rückgängig". */
export function useBookingChoice(booking: number | undefined) {
  const [chosen, setChosenOnly] = useState<number | null>(booking ?? null);
  const [picked, setPicked] = useState<number[]>(booking !== undefined ? [booking] : []);
  const pickAnchor = useRef<number | null>(booking ?? null);
  const pickKeys = useRef({ toggle: false, range: false });
  /** It left the list, its offer stays here. */
  const [undoRemoval, setUndoRemoval] = useState<{ change: number; booking: number } | null>(null);
  const [forSeveral, setForSeveral] = useState("");
  /** The booking a jump asked for is not in the list. */
  const [missing, setMissing] = useState(false);
  /** A day of the strip clicked: its rows are marked. */
  const [markedDay, setMarkedDay] = useState<string | null>(null);
  const [categoryFailure, setCategoryFailure] = useState<string | null>(null);
  const chooseOnly = (id: number | null) => {
    if (id !== null) setUndoRemoval(null);
    setChosenOnly(id);
    setPicked(id === null ? [] : [id]);
    pickAnchor.current = id;
  };
  const selectRow = (row: BookingRow, rows: BookingRow[] | null) => {
    const next = pick({ chosen, picked, anchor: pickAnchor.current }, row.id, pickKeys.current, rows?.map((one) => one.id) ?? []);
    pickKeys.current = { toggle: false, range: false };
    // Another row chosen ends the offer to take a removal back.
    setUndoRemoval(null);
    setChosenOnly(next.chosen);
    setPicked(next.picked);
    pickAnchor.current = next.anchor;
    setCategoryFailure(null);
    setMissing(false);
  };
  return { chosen, picked, setPicked, pickKeys, undoRemoval, setUndoRemoval, forSeveral, setForSeveral, missing, setMissing, markedDay, setMarkedDay, categoryFailure, setCategoryFailure, chooseOnly, selectRow };
}
export type BookingChoice = ReturnType<typeof useBookingChoice>;

/** The width of an element, followed while it changes; 0 until it is measured. */
export function useWidth() {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const measure = () => setWidth(element.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return [box, width] as const;
}

type MonthsOf = { account: { id: number } | null; filters: BookingFilters; jump: BookingJump | undefined; choice: BookingChoice; booking: number | undefined; count: number; measured: boolean };

/** The months shown, their days and what lies before and after them, loaded from the newest month shown. */
export function useBookingMonths({ account, filters, jump, choice, booking, count, measured }: MonthsOf) {
  const loading = useRef(false);
  const replacing = useRef(0);
  const listEnd = useRef<HTMLDivElement>(null);
  const requests = useRef(newest());
  const [failure, setFailure] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<BookingMonths | null>(null);
  /** Null for the newest with bookings. "Früher" and "Später" move it by one month. */
  const [newestMonth, setNewestMonth] = useState<string | null>(null);
  const listBox = useRef<HTMLDivElement>(null);
  /** The booking the next load is to stand around, once, so a later search does not jump back to it. */
  const standAround = useRef<number | undefined>(booking);
  const revealChosen = useRef(false);
  const { period, rangeFrom, rangeTo, direction, withDocument, category, text } = filters;

  /** Shows the months from `from` in place of, or at S after, those loaded; an answer a newer filter overtook is thrown away. */
  const load = useCallback(
    async (from: string | null, how: "replace" | "append" = "replace", months?: number) => {
      const near = how === "replace" ? standAround.current : undefined;
      standAround.current = undefined;
      const isNewest = requests.current.begin();
      // While a change of filter loads, the end of the list loads no more of the old one.
      if (how === "replace") replacing.current += 1;
      const result = await commands.listBookingMonths({ ...filters.filterNow(0), around: near ?? null }, from, months ?? count).finally(() => {
        if (how === "replace") replacing.current -= 1;
      });
      if (!isNewest()) return;
      if (result.status !== "ok") {
        setFailure(result.error.message);
        return;
      }
      setFailure(null);
      setLoaded((before) => (how === "append" && before ? appendMonths(before, result.data) : result.data));
      if (near !== undefined) showAround(near, result.data, choice, revealChosen);
    },
    [account, period, rangeFrom, rangeTo, direction, withDocument, category, text, jump, count],
  );
  // A change of a filter, the search, a jump or the account goes back to the newest months.
  const filterKey = JSON.stringify([account?.id, period, rangeFrom, rangeTo, direction, withDocument, category, text, jump]);
  useEffect(() => {
    setNewestMonth(null);
    choice.setUndoRemoval(null);
  }, [filterKey]);
  useEffect(() => {
    standAround.current = booking;
    if (booking !== undefined) {
      choice.chooseOnly(booking);
      choice.setMissing(false);
      setNewestMonth(null);
    }
  }, [booking]);
  useEffect(() => {
    if (measured) void load(newestMonth);
  }, [load, booking, newestMonth, measured]);
  // The booking a jump led to stands in the middle of its month.
  useEffect(() => {
    if (!revealChosen.current) return;
    revealChosen.current = false;
    listBox.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "center" });
  }, [loaded]);
  return { loading, replacing, listEnd, listBox, failure, setFailure, loaded, newestMonth, setNewestMonth, load };
}
export type LoadedMonths = ReturnType<typeof useBookingMonths>;

/** The categories to choose from and the years of the filter "Zeitraum". */
export function useCategoriesAndYears(setFailure: (failure: string) => void) {
  const [categories, setCategories] = useState<CategoryRow[]>([]);
  const [years, setYears] = useState<number[]>([]);
  useEffect(() => {
    void commands.listCategories().then((result) => {
      if (result.status === "ok") setCategories(result.data);
      else setFailure(result.error.message);
    });
    void commands.evaluationYears().then((result) => {
      if (result.status === "ok") setYears(result.data);
      else setFailure(result.error.message);
    });
  }, []);
  return { categories, years };
}

/** At S the next months load as the end of the list comes near. */
export function useLoadAtEnd(months: LoadedMonths, wide: boolean) {
  const { listEnd, listBox, loading, replacing, loaded, load } = months;
  useEffect(() => {
    const target = listEnd.current;
    const root = listBox.current;
    if (wide || !target || !root) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting) || loading.current || replacing.current > 0 || !loaded?.older) return;
        loading.current = true;
        void load(loaded.older, "append").finally(() => {
          loading.current = false;
        });
      },
      { root, rootMargin: LOAD_AHEAD },
    );
    observer.observe(target);
    return () => observer.disconnect();
  }, [loaded, load, wide]);
}

/** "Früher" and "Später" move the months by one, by their keys too. */
export function useMonthKeys(wide: boolean, earlier: string | null, later: string | null, setNewestMonth: (month: string) => void) {
  useEffect(() => {
    if (!wide) return;
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (isKey("earlier", event) && earlier) setNewestMonth(earlier);
      else if (isKey("later", event) && later) setNewestMonth(later);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [wide, earlier, later]);
}

/** The booking a jump led to is chosen and revealed, or said to be missing. */
function showAround(near: number, months: BookingMonths, choice: BookingChoice, revealChosen: { current: boolean }) {
  const found = months.months.some((month) => month.rows.some((row) => row.id === near));
  choice.setMissing(!found);
  if (!found) choice.chooseOnly(null);
  else revealChosen.current = true;
}
