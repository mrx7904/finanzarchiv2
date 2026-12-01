import { useCallback, useEffect, useRef, useState } from "react";
import { newest } from "../answers";
import { type BookingPage, type BookingRow, type CategoryRow, commands } from "../bindings";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { BarActions, Button, columnStyle, DenseRow, readFlag, useColumn, writeLayout, Dialog, Failure, FilterMark, GroupHead, List, LoadingRows, Menu, SelectField, TextField } from "../ui";
import type { BookingJump } from "../navigation";
import { BookingDetail } from "./BookingDetail";
import { useExport } from "../export/useExport";
import { pick } from "../documents/pick";
import { DIRECTIONS, DOCUMENT_CHOICES, amountText, bookingFilter, bookingWho, formatIsoDay, monthGroups, periodChoices, periodLabel, periodRange, shownLine } from "./describe";

// "Umsätze" as designed (#48, knowledge/decision-views.md): dense rows grouped by month with the month's sums, newest
// first, the search, the category and the period in the head and one line with the count and the sums. The detail of
// the chosen booking stands beside the list. Money in carries a "+" and is not green (rule 13). A text a jump set
// stands as a mark with "×" (rule 9).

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
};

export function Bookings({ account, onOpenDocument, text: jumped = "", filter, onClearText, onClearFilter, booking, onRenamed }: BookingsProps) {
  /** "" (any time), a year, a month ("2026-03") or "range" with the two dates below (#64). */
  const [period, setPeriod] = useState("");
  const [rangeFrom, setRangeFrom] = useState("");
  const [rangeTo, setRangeTo] = useState("");
  const [direction, setDirection] = useState("");
  const [withDocument, setWithDocument] = useState("");
  const [years, setYears] = useState<number[]>([]);
  const loading = useRef(false);
  const end = useRef<HTMLDivElement>(null);
  const [category, setCategory] = useState("");
  /** What stands in the field, and what is searched: the same 200 ms after the last key (#59). */
  const [typed, setTyped] = useState("");
  const [search, setSearch] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const [categoryFailure, setCategoryFailure] = useState<string | null>(null);
  const requests = useRef(newest());
  const [page, setPage] = useState<BookingPage | null>(null);
  const [rows, setRows] = useState<BookingRow[] | null>(null);
  const [categories, setCategories] = useState<CategoryRow[]>([]);
  const [chosen, setChosenHere] = useState<number | null>(booking ?? null);
  /** Several bookings chosen by Strg and Umschalt (#72), which then take one category at once. */
  const [picked, setPicked] = useState<number[]>(booking !== undefined ? [booking] : []);
  const anchor = useRef<number | null>(booking ?? null);
  const mods = useRef({ toggle: false, range: false });
  const setChosen = (id: number | null) => {
    setChosenHere(id);
    setPicked(id === null ? [] : [id]);
    anchor.current = id;
  };
  const [many, setMany] = useState("");
  /** Where the rows loaded start in the whole list: above 0 after a jump to an older booking (#58). */
  const [start, setStart] = useState(0);
  /** The booking a jump asked for is not in the list. */
  const [missing, setMissing] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  /** The booking the next load is to stand around, once, so a later search does not jump back to it. */
  const around = useRef<number | undefined>(booking);
  const reveal = useRef(false);
  const [width, divider] = useColumn({ key: "bookings.detail", initial: 340, least: 280, most: 520, side: "right", label: "Breite der Buchung" });
  const [detailShown, setDetailShown] = useState(() => readFlag("bookings.detail.shown", true));
  const text = jumped || search;
  useEffect(() => {
    const timer = window.setTimeout(() => setSearch(typed), 200);
    return () => window.clearTimeout(timer);
  }, [typed]);

  /**
   * Loads from `offset` and puts the rows in place of, after or before those loaded; an answer that a newer search,
   * year or category overtook is thrown away (#59). With a booking to stand around, the core chooses the offset (#58).
   */
  /** The filter of what the view shows now: its own choices and what a jump set. */
  const filterNow = (offset: number, limit?: number) => {
    const own = periodRange(period, rangeFrom, rangeTo);
    const chosenCategory = filter?.withoutCategory ? "none" : filter?.category !== undefined ? String(filter.category) : category;
    return { ...bookingFilter(account?.id ?? null, filter?.from ?? own.from, filter?.to ?? own.to, chosenCategory, text, offset, limit, filter?.direction ?? direction, withDocument), party: filter?.party ?? null, bookings: filter?.bookings ?? null, exceptCategories: filter?.exceptCategories ?? null };
  };
  const exporting = useExport();

  const load = useCallback(
    async (offset: number, how: "replace" | "append" | "prepend" = "replace", limit?: number) => {
      const near = how === "replace" ? around.current : undefined;
      around.current = undefined;
      const isNewest = requests.current.begin();
      const result = await commands.listBookings({ ...filterNow(offset, limit), around: near ?? null });
      if (!isNewest()) return;
      if (result.status !== "ok") {
        setFailure(result.error.message);
        return;
      }
      setFailure(null);
      setPage(result.data);
      const loaded = result.data.rows;
      if (how === "append") setRows((before) => [...(before ?? []), ...loaded]);
      else {
        setRows((before) => (how === "prepend" ? [...loaded, ...(before ?? [])] : loaded));
        setStart(result.data.offset);
      }
      if (near !== undefined) {
        setMissing(result.data.missing);
        if (result.data.missing) setChosen(null);
        else reveal.current = true;
      }
    },
    [account, period, rangeFrom, rangeTo, direction, withDocument, category, text, filter],
  );
  useEffect(() => {
    around.current = booking;
    if (booking !== undefined) {
      setChosen(booking);
      setMissing(false);
    }
  }, [booking]);
  useEffect(() => {
    void load(0);
  }, [load, booking]);
  // The booking a jump led to stands in the middle of the list.
  useEffect(() => {
    if (!reveal.current) return;
    reveal.current = false;
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "center" });
  }, [rows]);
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
  /** The rows already loaded stay, and with them the place scrolled to: they are loaded again as many as they were. */
  const reloadLoaded = () => void load(start, "replace", Math.max(200, rows?.length ?? 0));
  useIntakeChanged(reloadLoaded);
  const choose = async (booking: BookingRow, value: string, forParty: boolean) => {
    const result = await commands.chooseCategory(booking.id, value === "" ? null : Number(value), forParty);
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

  // The next rows load as the end of the list comes near, in place of "Weitere laden" (#64).
  useEffect(() => {
    const target = end.current;
    const root = list.current;
    if (!target || !root) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting) || loading.current || !page || !rows || start + rows.length >= page.total) return;
        loading.current = true;
        void load(start + rows.length, "append").finally(() => {
          loading.current = false;
        });
      },
      { root, rootMargin: "400px 0px" },
    );
    observer.observe(target);
    return () => observer.disconnect();
  }, [page, rows, start, load]);

  return (
    <>
      <BarActions>
        <Button
          kind="plain"
          aria-pressed={detailShown}
          className={detailShown ? "bg-selected" : undefined}
          onClick={() => {
            setDetailShown(!detailShown);
            writeLayout("bookings.detail.shown", detailShown ? false : null);
          }}
        >
          Detail
        </Button>
      </BarActions>
      <BarActions>
        <Menu
          align="end"
          entries={[
            { label: "Als Tabelle exportieren …", icon: "upload", onSelect: () => void exporting.run(() => commands.exportBookings({ ...filterNow(0), around: null })) },
            ...(account ? [{ label: "Konto umbenennen …", onSelect: () => setRenaming(true) }] : []),
          ]}
          trigger={(props) => <Button {...props} kind="plain" icon="more" label="Mehr" />}
        />
      </BarActions>
      <div style={columnStyle("--detail", width)} className={`grid min-h-0 flex-1 gap-4 px-6 pt-4 pb-6 ${detailShown ? "grid-cols-[minmax(0,var(--row-most))_var(--detail)]" : "grid-cols-[minmax(0,var(--row-most))]"}`}>
        <section aria-label="Umsätze" className="flex min-h-0 flex-col rounded-panel bg-surface shadow-panel">
          <div className="flex flex-col gap-2 border-b border-line p-3">
            <div className="grid grid-cols-[minmax(0,1fr)_180px_140px] gap-2">
              <TextField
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
            </div>
            <div className="grid grid-cols-[minmax(0,1fr)_180px_140px] gap-2">
              {period === "range" ? (
                <div className="grid grid-cols-2 gap-2">
                  <TextField label="Von" type="date" value={rangeFrom} onChange={setRangeFrom} />
                  <TextField label="Bis" type="date" value={rangeTo} onChange={setRangeTo} />
                </div>
              ) : (
                <span />
              )}
              <SelectField label="Richtung" value={direction} onChange={setDirection} options={DIRECTIONS} />
              <SelectField label="Beleg" value={withDocument} onChange={setWithDocument} options={DOCUMENT_CHOICES} />
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {marks.map((mark) => (
                <FilterMark key={mark.key} label={mark.label} onClear={mark.clear} />
              ))}
              {marks.length >= 2 && (
                <Button size="small" kind="plain" onClick={clearAll}>
                  Alle Filter löschen
                </Button>
              )}
              <span className="text-small text-fg-muted tabular-nums">{page && rows ? `${shownLine(rows.length, page.total - start)} · +${page.income} · ${page.spending}` : ""}</span>
            </div>
          </div>
          {exporting.element}
          <div ref={list} className="min-h-0 flex-1 overflow-y-auto">
            {start > 0 && rows && (
              <div className="p-3">
                <Button onClick={() => void load(Math.max(0, start - 200), "prepend", start - Math.max(0, start - 200))}>Neuere laden</Button>
              </div>
            )}
            {rows === null ? (
              <LoadingRows loading={failure === null} density="dense" rows={12} />
            ) : (
              <List label="Umsätze" className="gap-0">
                {monthGroups(rows).map((group) => (
                  <div key={group.key} role="group" aria-label={group.title}>
                    <GroupHead
                      title={group.title}
                      figures={
                        <>
                          {group.income > 0 && <span>{amountText(group.income, true)}</span>}
                          {group.spending > 0 && <span>{amountText(group.spending, false)}</span>}
                        </>
                      }
                    />
                    {group.rows.map((booking) => (
                      <div
                        key={booking.id}
                        className="contents"
                        onClickCapture={(event) => {
                          mods.current = { toggle: event.ctrlKey || event.metaKey, range: event.shiftKey };
                        }}
                      >
                      <DenseRow
                        lead={formatIsoDay(booking.day).slice(0, 6)}
                        title={bookingWho(booking.party, booking.otherSide, booking.kind)}
                        detail={booking.movement ? "Umbuchung" : booking.purpose || booking.kind}
                        figure={`${booking.incoming ? "+" : ""}${booking.amount}`}
                        selected={booking.id === chosen || picked.includes(booking.id)}
                        onSelect={() => {
                  const next = pick({ chosen, picked, anchor: anchor.current }, booking.id, mods.current, rows?.map((row) => row.id) ?? []);
                  mods.current = { toggle: false, range: false };
                  setChosenHere(next.chosen);
                  setPicked(next.picked);
                  anchor.current = next.anchor;
                  setCategoryFailure(null);
                  setMissing(false);
                }}
                      />
                      </div>
                    ))}
                  </div>
                ))}
              </List>
            )}
            <Failure text={failure} className="p-3" />
            {/* The rows go on loading as the list scrolls to its end (#64). */}
            <div ref={end} aria-hidden className="h-px" />
          </div>
        </section>
        <section aria-label="Buchung" className={`${detailShown ? "flex" : "hidden"} relative min-h-0 flex-col gap-3 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel`}>
          {divider}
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
              />
          ) : (
            <p className="text-fg-muted">{missing ? "Die Buchung gibt es nicht mehr" : "Keine Buchung gewählt"}</p>
          )}
        </section>
      </div>
      {account && <RenameAccount open={renaming} account={account} onClose={() => setRenaming(false)} onRenamed={(name) => onRenamed?.(name)} />}
    </>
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
