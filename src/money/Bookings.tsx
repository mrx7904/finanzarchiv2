import { type KeyboardEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { newest } from "../answers";
import { type AccountRow, type BookingMonths, type BookingRow, type CategoryRow, type MonthColumn, commands } from "../bindings";
import { HandBooking, OpeningBalance, RemoveAccount } from "./HandDialogs";
import { AccountKind } from "./KindDialog";
import { appendMonths } from "./loaded";
import { PageImage } from "../documents/PageImage";
import { PageOrMail } from "../documents/MailText";
import { isKey } from "../keys";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { BarActions, Button, EdgeHill, columnStyle, DayStrip, DenseRow, readFlag, useColumn, writeLayout, Dialog, EmptyState, Failure, FilterMark, GroupHead, List, LoadingRows, Menu, SelectField, TextField, atLeast, cn, rampColor, useViewStep, type Step } from "../ui";
import type { BookingJump } from "../navigation";
import { BookingDetail } from "./BookingDetail";
import { useExport } from "../export/useExport";
import { pick } from "../documents/pick";
import { DIRECTIONS, DOCUMENT_CHOICES, bookingFilter, bookingWho, formatIsoDay, monthCount, monthsLine, periodChoices, periodLabel, periodRange } from "./describe";

// "Umsätze" as designed (#48, knowledge/decision-views.md) in four steps (#87, docs/entwurf-layout/Ums*.dc.html): at S
// one list of months under each other, from M on as many months side by side as the room holds, the newest at the left,
// each scrolling by itself, under a strip of their days. The head of a month, its shares and the days come from the
// core (`list_booking_months`), under the same filter as the rows. The search, the filters and the detail of the chosen
// booking stand as before. Money in carries a "+" and is not green (rule 13). A text a jump set stands as a mark with
// "×" (rule 9).

type BookingsProps = {
  account: { id: number; name: string } | null;
  onOpenDocument: (document: number) => void;
  /** A text a jump set, such as a party from the quick search. */
  text?: string;
  /** A period or a category a figure of Auswertungen set (#38). */
  filter?: BookingJump;
  onClearText?: () => void;
  /** Clears the period or the category a jump set, and only that (#59). */
  onClearFilter?: () => void;
  /** A booking a jump leads to (#58): the list loads around it with the row chosen and its detail open. */
  booking?: number;
  onRenamed?: (name: string) => void;
  /** The account went with "Konto entfernen …" (#123). */
  onRemoved?: () => void;
};

export function Bookings({ account, onOpenDocument, text: jumped = "", filter, onClearText, onClearFilter, booking, onRenamed, onRemoved }: BookingsProps) {
  /** "" (any time), a year, a month ("2026-03") or "range" with the two dates below (#64). */
  const [period, setPeriod] = useState("");
  const [rangeFrom, setRangeFrom] = useState("");
  const [rangeTo, setRangeTo] = useState("");
  const [direction, setDirection] = useState("");
  const [withDocument, setWithDocument] = useState("");
  const [years, setYears] = useState<number[]>([]);
  const loading = useRef(false);
  const replacing = useRef(0);
  const end = useRef<HTMLDivElement>(null);
  const [category, setCategory] = useState("");
  /** What stands in the field, and what is searched: the same 200 ms after the last key (#59). */
  const [typed, setTyped] = useState("");
  const [search, setSearch] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const [categoryFailure, setCategoryFailure] = useState<string | null>(null);
  const requests = useRef(newest());
  /** The months shown, their days and what lies before and after them (#87). */
  const [shown, setShown] = useState<BookingMonths | null>(null);
  /** The newest month shown, null for the newest with bookings. "Früher" and "Später" move it by one month. */
  const [anchor, setAnchor] = useState<string | null>(null);
  const [categories, setCategories] = useState<CategoryRow[]>([]);
  const [chosen, setChosenHere] = useState<number | null>(booking ?? null);
  /** Several bookings chosen by Strg and Umschalt (#72), which then take one category at once. */
  const [picked, setPicked] = useState<number[]>(booking !== undefined ? [booking] : []);
  const anchorRow = useRef<number | null>(booking ?? null);
  const mods = useRef({ toggle: false, range: false });
  /** A booking by hand just removed, with its "Rückgängig" (#130): it left the list, its offer stays here. */
  const [removal, setRemoval] = useState<{ change: number; booking: number } | null>(null);
  const setChosen = (id: number | null) => {
    if (id !== null) setRemoval(null);
    setChosenHere(id);
    setPicked(id === null ? [] : [id]);
    anchorRow.current = id;
  };
  const [many, setMany] = useState("");
  /** The booking a jump asked for is not in the list. */
  const [missing, setMissing] = useState(false);
  /** A day of the strip clicked: its rows are marked and its month scrolls to it. */
  const [markedDay, setMarkedDay] = useState<string | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [removing, setRemoving] = useState(false);
  // What the menu offers for the account (#68): its opening balance where its statements give none, bookings by hand.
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
  const list = useRef<HTMLDivElement>(null);
  /** The booking the next load is to stand around, once, so a later search does not jump back to it. */
  const around = useRef<number | undefined>(booking);
  const reveal = useRef(false);
  const step = useViewStep();
  const wide = atLeast(step, "M");
  const [width, divider] = useColumn({ key: "bookings.detail", initial: 340, least: 280, most: 520, side: "right", label: "Breite der Buchung" });
  /** The detail by step: as the owner sized it, the page of the document whole at L, small with its data at XL. */
  const detailWidth = step === "L" ? DETAIL_WITH_PAGE : step === "XL" ? DETAIL_SMALL : width;
  const [detailShown, setDetailShown] = useState(() => readFlag("bookings.detail.shown", true));
  const text = jumped || search;
  useEffect(() => {
    const timer = window.setTimeout(() => setSearch(typed), 200);
    return () => window.clearTimeout(timer);
  }, [typed]);

  // The months fit the room the view gives them: as many as stay at least 520 px wide, one list at S.
  const area = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState(0);
  useLayoutEffect(() => {
    const element = area.current;
    if (!element) return;
    const measure = () => setRoom(element.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const count = wide ? monthCount(room - (detailShown ? detailWidth + 16 : 0)) : S_MONTHS;
  // At S the list grows to the greatest width of a row and the detail takes what is left beside it (#101), so a window
  // between the steps leaves no room empty at the right; the line between them still sets the detail's least width.

  /** The filter of what the view shows now: its own choices and what a jump set. */
  const filterNow = (offset: number, limit?: number) => {
    const own = periodRange(period, rangeFrom, rangeTo);
    // A choice the owner makes after a jump wins over the jump's of the same kind (#131): its mark showed while the
    // jump's filter still held.
    const jumpCategory = filter?.withoutCategory ? "none" : filter?.category !== undefined ? String(filter.category) : "";
    const chosenCategory = category || jumpCategory;
    const from = period ? own.from : (filter?.from ?? own.from);
    const to = period ? own.to : (filter?.to ?? own.to);
    return { ...bookingFilter(account?.id ?? null, from, to, chosenCategory, text, offset, limit, direction || filter?.direction || "", withDocument), party: filter?.party ?? null, bookings: filter?.bookings ?? null, exceptCategories: filter?.exceptCategories ?? null };
  };
  const exporting = useExport();

  /**
   * Loads the months from `from` and shows them in place of, or at S after, those loaded; an answer that a newer search
   * or filter overtook is thrown away (#59). With a booking to stand around, its month comes first (#58).
   */
  const load = useCallback(
    async (from: string | null, how: "replace" | "append" = "replace", months?: number) => {
      const near = how === "replace" ? around.current : undefined;
      around.current = undefined;
      const isNewest = requests.current.begin();
      // While a change of filter loads, the end of the list loads no more of the old one (#131).
      if (how === "replace") replacing.current += 1;
      const result = await commands.listBookingMonths({ ...filterNow(0), around: near ?? null }, from, months ?? count).finally(() => {
        if (how === "replace") replacing.current -= 1;
      });
      if (!isNewest()) return;
      if (result.status !== "ok") {
        setFailure(result.error.message);
        return;
      }
      setFailure(null);
      setShown((before) =>
        how === "append" && before ? appendMonths(before, result.data) : result.data,
      );
      if (near !== undefined) {
        const found = result.data.months.some((month) => month.rows.some((row) => row.id === near));
        setMissing(!found);
        if (!found) setChosen(null);
        else reveal.current = true;
      }
    },
    [account, period, rangeFrom, rangeTo, direction, withDocument, category, text, filter, count],
  );
  // A change of a filter, the search, a jump or the account goes back to the newest months (#131): the month reached with
  // "Früher" stayed, so the list looked empty and "Später" was off.
  const filterKey = JSON.stringify([account?.id, period, rangeFrom, rangeTo, direction, withDocument, category, text, filter]);
  useEffect(() => {
    setAnchor(null);
    setRemoval(null);
  }, [filterKey]);
  useEffect(() => {
    around.current = booking;
    if (booking !== undefined) {
      setChosen(booking);
      setMissing(false);
      setAnchor(null);
    }
  }, [booking]);
  useEffect(() => {
    if (room > 0) void load(anchor);
  }, [load, booking, anchor, room > 0]);
  // The booking a jump led to stands in the middle of its month.
  useEffect(() => {
    if (!reveal.current) return;
    reveal.current = false;
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "center" });
  }, [shown]);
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
  /** The months shown are loaded again, the place scrolled to stays: at S as many as were loaded (#131). */
  const reloadLoaded = () => void load(anchor, "replace", wide ? undefined : Math.max(S_MONTHS, shown?.months.length ?? 0));
  useIntakeChanged(reloadLoaded);
  const rows = shown?.months.flatMap((month) => month.rows) ?? null;
  const choose = async (row: BookingRow, value: string, forParty: boolean) => {
    const result = await commands.chooseCategory(row.id, value === "" ? null : Number(value), forParty);
    setCategoryFailure(result.status === "error" ? result.error.message : null);
    if (result.status === "error") return;
    reloadLoaded();
  };
  const selected = rows?.find((row) => row.id === chosen) ?? null;
  /** One category for every booking chosen; a booking that refuses is named by its count. */
  const chooseMany = async (value: string) => {
    if (value === "") return;
    let refused = 0;
    for (const id of picked) {
      const result = await commands.chooseCategory(id, value === "none" ? null : Number(value), false);
      if (result.status === "error") refused += 1;
    }
    setCategoryFailure(refused > 0 ? `${refused} von ${picked.length} Buchungen blieben, wie sie waren` : null);
    setMany("");
    reloadLoaded();
  };

  // Every filter set is a mark with "×" above the list, all of them cleared at once from two on (#64).
  const categoryName = category === "none" ? "Ohne Kategorie" : categories.find((row) => String(row.id) === category)?.name;
  const marks = [
    jumped ? { key: "text", label: jumped, clear: () => onClearText?.() } : null,
    filter ? { key: "jump", label: filter.label, clear: () => onClearFilter?.() } : null,
    period ? { key: "period", label: periodLabel(period, rangeFrom, rangeTo), clear: () => setPeriod("") } : null,
    direction ? { key: "direction", label: DIRECTIONS.find((one) => one.value === direction)?.label ?? direction, clear: () => setDirection("") } : null,
    withDocument ? { key: "document", label: DOCUMENT_CHOICES.find((one) => one.value === withDocument)?.label ?? withDocument, clear: () => setWithDocument("") } : null,
    category ? { key: "category", label: categoryName ?? "Kategorie", clear: () => setCategory("") } : null,
  ].filter((mark) => mark !== null);
  const clearAll = () => {
    for (const mark of marks) mark.clear();
    setTyped("");
    setSearch("");
  };

  // At S the next months load as the end of the list comes near (#64).
  useEffect(() => {
    const target = end.current;
    const root = list.current;
    if (wide || !target || !root) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting) || loading.current || replacing.current > 0 || !shown?.older) return;
        loading.current = true;
        void load(shown.older, "append").finally(() => {
          loading.current = false;
        });
      },
      { root, rootMargin: "400px 0px" },
    );
    observer.observe(target);
    return () => observer.disconnect();
  }, [shown, load, wide]);

  // "Früher" and "Später" move the months by one (#87), by the keys of #72 too.
  const earlier = shown && shown.months.length > 1 ? (shown.months[1]?.month ?? null) : (shown?.older ?? null);
  const later = shown?.newer ?? null;
  useEffect(() => {
    if (!wide) return;
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (isKey("earlier", event) && earlier) setAnchor(earlier);
      else if (isKey("later", event) && later) setAnchor(later);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [wide, earlier, later]);

  const selectRow = (row: BookingRow) => {
    const next = pick({ chosen, picked, anchor: anchorRow.current }, row.id, mods.current, rows?.map((one) => one.id) ?? []);
    mods.current = { toggle: false, range: false };
    // Another row chosen ends the offer to take a removal back (#151).
    setRemoval(null);
    setChosenHere(next.chosen);
    setPicked(next.picked);
    anchorRow.current = next.anchor;
    setCategoryFailure(null);
    setMissing(false);
  };
  /** Left and right move the choice to the nearest day of the neighbor month (#87). */
  const sideways = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!wide || !shown || !selected || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
    const at = shown.months.findIndex((month) => month.rows.some((row) => row.id === selected.id));
    const neighbor = shown.months[at + (event.key === "ArrowRight" ? 1 : -1)];
    if (!neighbor || neighbor.rows.length === 0) return;
    event.preventDefault();
    const dayOf = (iso: string) => Number(iso.slice(8, 10));
    const nearest = neighbor.rows.reduce((best, row) => (Math.abs(dayOf(row.day) - dayOf(selected.day)) < Math.abs(dayOf(best.day) - dayOf(selected.day)) ? row : best));
    setChosen(nearest.id);
    requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(`[data-booking="${nearest.id}"] [role=option]`)?.focus());
  };
  /** A day of the strip: its month scrolls to it, its rows are marked. */
  const toDay = (day: string) => {
    setMarkedDay(day);
    list.current?.querySelector<HTMLElement>(`[data-day="${day}"] [role=option]`)?.scrollIntoView({ block: "start", behavior: "smooth" });
  };
  const categoryOf = (row: BookingRow) => (row.category === null ? null : (categories.find((one) => one.id === row.category)?.name ?? null));
  const partyCount = selected && wide ? (rows?.filter((row) => row.party !== null && row.party === selected.party).length ?? 0) : 0;
  const shownMonths = shown?.months ?? [];

  const monthRows = (month: MonthColumn) => (
    <List label={month.title} className="gap-0">
      {month.rows.map((row) => (
        <div
          key={row.id}
          data-booking={row.id}
          data-day={row.day}
          className={cn(markedDay === row.day && "rounded-row shadow-[inset_3px_0_0_var(--warn)]")}
          onClickCapture={(event) => {
            mods.current = { toggle: event.ctrlKey || event.metaKey, range: event.shiftKey };
          }}
        >
          <DenseRow
            lead={formatIsoDay(row.day).slice(0, 6)}
            title={bookingWho(row.party, row.otherSide, row.kind)}
            detail={[row.movement ? "Umbuchung" : row.purpose || row.kind, atLeast(step, "L") ? categoryOf(row) : null].filter(Boolean).join(" · ")}
            figure={`${row.incoming ? "+" : ""}${row.amount}`}
            selected={row.id === chosen || picked.includes(row.id)}
            onSelect={() => selectRow(row)}
          />
        </div>
      ))}
    </List>
  );

  return (
    <>
      {wide && (
        <BarActions>
          <Button kind="plain" disabled={!earlier} onClick={() => earlier && setAnchor(earlier)}>
            ‹ Früher
          </Button>
          <Button kind="plain" disabled={!later} onClick={() => later && setAnchor(later)}>
            Später ›
          </Button>
        </BarActions>
      )}
      <BarActions>
        {accountRow?.byHand && (
          <Button kind="plain" icon="plus" onClick={() => setAdding(true)}>
            Buchung von Hand …
          </Button>
        )}
      </BarActions>
      <BarActions>
        <Menu
          align="end"
          entries={[
            { label: "Als Tabelle exportieren …", icon: "upload", onSelect: () => void exporting.run(() => commands.exportBookings({ ...filterNow(0), around: null })) },
            ...(account ? [{ label: "Konto umbenennen …", onSelect: () => setRenaming(true) }] : []),
            ...(accountRow ? [{ label: "Kontoart …", onSelect: () => setKindOpen(true) }] : []),
            ...(accountRow?.openingFree ? [{ label: "Startsaldo …", onSelect: () => setOpening(true) }] : []),
            ...(accountRow?.byHand ? [{ label: "Konto entfernen …", icon: "trash" as const, danger: true, onSelect: () => setRemoving(true) }] : []),
          ]}
          trigger={(props) => <Button {...props} kind="plain" icon="more" label="Mehr" />}
        />
      </BarActions>
      <div
        ref={area}
        data-steps
        data-columns={wide ? shownMonths.length : 1}
        style={columnStyle("--detail", detailWidth)}
        className={cn("relative grid min-h-0 flex-1 gap-4 px-6 pt-4 pb-6", wide ? "grid-cols-[minmax(0,1fr)_auto]" : detailShown ? "grid-cols-[minmax(0,var(--row-most))_minmax(var(--detail),1fr)]" : "grid-cols-[minmax(0,var(--row-most))]")}
      >
        <section aria-label="Umsätze" className={cn("peer/list flex min-h-0 flex-col rounded-panel bg-surface shadow-panel", wide && "max-w-[calc(6*var(--month-most)+5*16px)]")} style={{ ["--month-most" as string]: "760px" }}>
          {/* The filters fold by the width of the list, not of the window (#107): all in one line where it holds them, the
              search above the four choices where the list is narrow, as on a small window beside a wide detail. Their
              left edge is the one of the rows below. */}
          <div className={cn("@container flex flex-col gap-2 border-b border-line py-3", wide ? "px-4.5" : "px-3.5")}>
            <div className="grid grid-cols-2 gap-2 @xl:grid-cols-[minmax(0,1fr)_180px_140px] @5xl:grid-cols-[minmax(0,28rem)_180px_140px_180px_140px] @5xl:justify-start">
              <TextField
                className="col-span-2 @xl:col-span-1"
                label="Suchen"
                value={typed}
                onChange={(value) => {
                  // Typing replaces a text a jump set.
                  if (jumped) onClearText?.();
                  setTyped(value);
                }}
                icon="search"
                clearable
                placeholder="Partner oder Zweck"
                data-search
              />
              <SelectField
                label="Kategorie"
                value={category}
                onChange={setCategory}
                options={[{ value: "", label: "Jede Kategorie" }, { value: "none", label: "Ohne Kategorie" }, { divider: true }, ...categories.map((row) => ({ value: String(row.id), label: row.name }))]}
              />
              <SelectField label="Zeitraum" value={period} onChange={setPeriod} options={periodChoices(years, period)} />
              <SelectField className="@xl:col-start-2 @5xl:col-start-auto" label="Richtung" value={direction} onChange={setDirection} options={DIRECTIONS} />
              <SelectField label="Beleg" value={withDocument} onChange={setWithDocument} options={DOCUMENT_CHOICES} />
            </div>
            {period === "range" && (
              <div className="grid max-w-md grid-cols-2 gap-2">
                <TextField label="Von" type="date" value={rangeFrom} onChange={setRangeFrom} />
                <TextField label="Bis" type="date" value={rangeTo} onChange={setRangeTo} />
              </div>
            )}
            <div className="flex flex-wrap items-center gap-2">
              {marks.map((mark) => (
                <FilterMark key={mark.key} label={mark.label} onClear={mark.clear} />
              ))}
              {marks.length >= 2 && (
                <Button size="small" kind="plain" onClick={clearAll}>
                  Alle Filter löschen
                </Button>
              )}
              <span className="text-small text-fg-muted tabular-nums">{shown && shown.total > 0 ? monthsLine(shown.total, shown.monthsWithHits) : ""}</span>
            </div>
          </div>
          {exporting.element}
          {wide && shown && shown.days.length > 0 && (
            <div className="border-b border-line px-4.5 pt-2 pb-1">
              <DayStrip
                title={shownMonths.length > 1 ? `${shownMonths.at(-1)?.title} bis ${shownMonths[0]?.title}` : (shownMonths[0]?.title ?? "")}
                height={64}
                days={shown.days.map((day) => ({ label: formatIsoDay(day.day).slice(0, 6), full: formatIsoDay(day.day), out: day.spending, income: day.income }))}
                chosen={markedDay && shown.days.some((day) => day.day === markedDay) ? shown.days.findIndex((day) => day.day === markedDay) : null}
                onChoose={(at) => {
                  const day = shown.days[at];
                  if (day) toDay(day.day);
                }}
              />
            </div>
          )}
          <div ref={list} onKeyDown={sideways} className={cn("min-h-0 flex-1", wide ? "grid gap-4 overflow-hidden p-1" : "overflow-y-auto")} style={wide ? { gridTemplateColumns: `repeat(${Math.max(1, shownMonths.length)}, minmax(0, var(--month-most)))` } : undefined}>
            {shown === null ? (
              <LoadingRows loading={failure === null} density="dense" rows={12} />
            ) : shownMonths.length === 0 && failure === null ? (
              // Nothing found says why and offers the way back to every booking (rule 14).
              marks.length > 0 || typed ? (
                <EmptyState icon="search" title="Keine Buchung passt" hint="Weniger Filter oder ein anderer Zeitraum zeigen mehr." actions={<Button onClick={clearAll}>Alle Filter löschen</Button>} className={wide ? "col-span-full" : undefined} />
              ) : (
                <EmptyState icon="card" title="Noch keine Buchungen" hint="Sie kommen mit dem ersten Kontoauszug eines Kontos." className={wide ? "col-span-full" : undefined} />
              )
            ) : wide ? (
              shownMonths.map((month) => (
                <div key={month.month} data-month={month.month} data-month-column className="flex min-h-0 min-w-0 flex-col border-line not-last:border-r">
                  <MonthHead month={month} step={step} />
                  <div className="min-h-0 flex-1 overflow-y-auto">{monthRows(month)}</div>
                </div>
              ))
            ) : (
              shownMonths.map((month) => (
                <div key={month.month} role="group" aria-label={month.title} data-month={month.month}>
                  {/* The head and the shares stand on the edge of the rows' text, 14 px into the panel. */}
                  <div className="px-1">
                    <GroupHead title={month.title} figures={<MonthFigures month={month} />} />
                    <Shares month={month} />
                  </div>
                  {monthRows(month)}
                </div>
              ))
            )}
            {failure && (
              <div className={cn("flex items-center gap-3 px-3.5 py-3", wide && "col-span-full")}>
                <Failure text={failure} />
                <Button size="small" onClick={reloadLoaded}>
                  Erneut versuchen
                </Button>
              </div>
            )}
            {/* At S the months go on loading as the list scrolls to its end (#64). */}
            {!wide && <div ref={end} aria-hidden className="h-px" />}
          </div>
        </section>
        <section aria-label="Buchung" style={wide ? { width: detailWidth } : undefined} className={`${detailShown ? "flex" : "hidden"} peer/detail relative min-h-0 flex-col gap-3 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel`}>
          {!wide || step === "M" ? divider : null}
          {picked.length > 1 ? (
            <div className="flex flex-col gap-3">
              <span className="text-title font-semibold tabular-nums">{picked.length} Buchungen</span>
              <SelectField
                label="Kategorie für alle"
                value={many}
                onChange={(value) => {
                  setMany(value);
                  void chooseMany(value);
                }}
                options={[{ value: "", label: "Wählen" }, { value: "none", label: "Keine" }, { divider: true }, ...categories.map((row) => ({ value: String(row.id), label: row.name }))]}
              />
              <Failure text={categoryFailure} />
            </div>
          ) : selected ? (
            <>
              {wide && selected.party !== null && (
                <p className="text-small text-fg-muted">
                  {partyCount} {partyCount === 1 ? "Buchung" : "Buchungen"} von {selected.party} in diesen Monaten
                </p>
              )}
              {atLeast(step, "L") && selected.documents[0] && <BookingPage step={step} document={selected.documents[0]} />}
              <BookingDetail
                key={selected.id}
                booking={selected.id}
                categories={categories}
                category={selected.category ?? null}
                categoryByParty={selected.categoryByParty}
                onCategory={(value, forParty) => void choose(selected, value, forParty)}
                onChanged={reloadLoaded}
                failure={categoryFailure}
                onOpenDocument={onOpenDocument}
                onRemoved={(change) => {
                  setRemoval({ change, booking: selected.id });
                  // The removed booking is chosen no more, also not among several (#151).
                  setPicked([]);
                  reloadLoaded();
                }}
              />
            </>
          ) : (
            removal ? (
              <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <span>Buchung gelöscht.</span>
                <Button
                  size="small"
                  kind="plain"
                  onClick={() =>
                    void commands.undoHandChange(removal.change).then((result) => {
                      if (result.status === "error") {
                        setCategoryFailure(result.error.message);
                        return;
                      }
                      const back = removal.booking;
                      setRemoval(null);
                      setChosen(back);
                      reloadLoaded();
                    })
                  }
                >
                  Rückgängig
                </Button>
              </div>
              {/* A "Rückgängig" refused says why where it was asked (#151). */}
              <Failure text={categoryFailure} />
              </div>
            ) : (
              <p className="text-fg-muted">{missing ? "Die Buchung gibt es nicht mehr" : "Keine Buchung gewählt"}</p>
            )
          )}
        </section>
        {/* The detail folds away by a hill on its edge and comes back by one on the list's, as the values of a document
            do (#119, #124). Placed in the grid area of its panel with both lines named, so it stands on that edge. */}
        <EdgeHill
          grows={detailShown ? "left" : "right"}
          points={detailShown ? "right" : "left"}
          fill="var(--surface)"
          label={detailShown ? "Buchung ausblenden" : "Buchung einblenden"}
          title={detailShown ? "Buchung ausblenden" : "Buchung einblenden"}
          onClick={() => {
            setDetailShown(!detailShown);
            writeLayout("bookings.detail.shown", detailShown ? false : null);
          }}
          className={detailShown ? "right-full col-start-2 col-end-3 row-start-1 row-end-2 peer-hover/detail:opacity-100" : "left-full col-start-1 col-end-2 row-start-1 row-end-2 peer-hover/list:opacity-100"}
        />
      </div>
      {account && <RenameAccount open={renaming} account={account} onClose={() => setRenaming(false)} onRenamed={(name) => onRenamed?.(name)} />}
      {accountRow && <AccountKind open={kindOpen} account={accountRow} onClose={() => setKindOpen(false)} onSaved={reloadLoaded} />}
      {account && accountRow?.byHand && <RemoveAccount open={removing} account={account} onClose={() => setRemoving(false)} onRemoved={() => onRemoved?.()} />}
      {account && <OpeningBalance open={opening} account={account} start={accountRow?.openingDay != null && accountRow.openingCents != null ? { day: accountRow.openingDay, cents: accountRow.openingCents } : null} byHand={accountRow?.byHand ?? false} onClose={() => setOpening(false)} onSaved={reloadLoaded} />}
      <HandBooking open={adding} account={account?.id ?? null} start={null} categories={categories} onClose={() => setAdding(false)} onSaved={reloadLoaded} />
    </>
  );
}

/** Months under each other at S, a little more than a screen. */
const S_MONTHS = 3;
/** The detail at L holds the page of the document whole, at XL the document small with its data (#87). */
const DETAIL_WITH_PAGE = 1040;
const DETAIL_SMALL = 400;

function MonthFigures({ month }: { month: MonthColumn }) {
  return (
    <>
      {month.income > 0 && <span>{month.incomeText}</span>}
      {month.spending > 0 && <span>{month.spendingText}</span>}
    </>
  );
}

/** The spending of a month by category as one thin line, in the grays of the ramp. */
function Shares({ month }: { month: MonthColumn }) {
  if (month.spending <= 0) return null;
  const sentence = month.shares.map((share) => `${share.name} ${Math.round((share.cents / month.spending) * 100)} %`).join(", ");
  return (
    <div role="img" aria-label={`Ausgaben im ${month.title}: ${sentence}`} title={sentence} className="mx-2.5 mb-1 flex h-1 gap-px overflow-hidden rounded-full">
      {month.shares.map((share, at) => (
        <span key={share.id ?? "none"} style={{ flexGrow: share.cents, background: rampColor(at) }} />
      ))}
    </div>
  );
}

/** The head of a month column from M on: its title and count, money in, out and what is left, and its shares. */
function MonthHead({ month, step }: { month: MonthColumn; step: Step }) {
  return (
    <div className="flex flex-col gap-1.5 border-b border-line px-3.5 pt-2 pb-2">
      <div className="flex items-baseline justify-between gap-3">
        <span className="font-semibold">{month.title}</span>
        <span className="text-small text-fg-muted tabular-nums">
          {month.count} {month.count === 1 ? "Buchung" : "Buchungen"}
        </span>
      </div>
      <div className="flex gap-4 text-small text-fg-muted tabular-nums">
        <span>
          Ein <span className="text-fg">{month.incomeText}</span>
        </span>
        <span>
          Aus <span className="text-fg">{month.spendingText}</span>
        </span>
        <span>
          Saldo <span className="text-fg">{month.leftText}</span>
        </span>
      </div>
      <Shares month={month} />
      {atLeast(step, "XL") && month.shares.length > 0 && <span className="truncate text-small text-fg-muted">{month.shares.slice(0, 3).map((share) => share.name).join(", ")}</span>}
    </div>
  );
}

/** The document of a booking in its detail: the page whole at L, small with its name at XL. */
function BookingPage({ step, document }: { step: Step; document: { document: number; name: string; fileType: string } }) {
  return step === "L" ? (
    <PageOrMail document={document.document} fileType={document.fileType} large className="rounded-control">
      <PageImage document={document.document} page={1} width={DETAIL_WITH_PAGE - 32} label={`Seite 1 von ${document.name}`} className="rounded-control" />
    </PageOrMail>
  ) : (
    <div className="flex items-start gap-3">
      <PageOrMail document={document.document} fileType={document.fileType} large={false} className="h-32 w-24 shrink-0 rounded-[4px]">
        <PageImage document={document.document} page={1} width={96} label={`Seite 1 von ${document.name}`} className="w-24 shrink-0 rounded-[4px]" />
      </PageOrMail>
      <span className="min-w-0 text-small">
        <span className="block truncate font-medium">{document.name}</span>
      </span>
    </div>
  );
}

/** "Konto umbenennen …": the name only, bank and IBAN stay (decided by Fable 5.2 for the owner). */
function RenameAccount({ open, account, onClose, onRenamed }: { open: boolean; account: { id: number; name: string }; onClose: () => void; onRenamed: (name: string) => void }) {
  const [name, setName] = useState(account.name);
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (open) {
      setName(account.name);
      setError(undefined);
    }
  }, [open, account.name]);
  const save = async () => {
    const result = await commands.renameAccount(account.id, name);
    if (result.status === "ok") {
      onClose();
      onRenamed(name.trim());
    } else setError(result.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title="Wie soll das Konto heißen?"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void save()}>
            Umbenennen
          </Button>
        </>
      }
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <TextField label="Name" value={name} onChange={setName} hint="Bank und IBAN bleiben." error={error} />
      </form>
    </Dialog>
  );
}
