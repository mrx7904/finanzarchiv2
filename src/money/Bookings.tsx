import { type KeyboardEvent, useState } from "react";
import { type BookingRow, type CategoryRow, type Scope, commands } from "../bindings";
import { useExport } from "../export/useExport";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import type { BookingJump } from "../navigation";
import { BarActions, Button, EdgeHill, Menu, atLeast, cn, columnStyle, readFlag, useColumn, useViewStep, writeLayout } from "../ui";
import { FilterHead, filterMarks } from "./BookingFilters";
import { MonthDays, MonthList, MonthRows } from "./BookingMonths";
import { BookingSide, DETAIL_SMALL, DETAIL_WITH_PAGE } from "./BookingSide";
import { FOLLOW_PARTY, monthCount, severalAnswer } from "./describe";
import { ADD_VALUE } from "./Depot";
import { DepotValue, HandBooking, OpeningBalance, RemoveAccount } from "./HandDialogs";
import { AccountKind } from "./KindDialog";
import { RenameAccount } from "./RenameAccount";
import { type BookingChoice, type LoadedMonths, useAccountMenu, useBookingChoice, useBookingFilters, useBookingMonths, useCategoriesAndYears, useLoadAtEnd, useMonthKeys, useWidth } from "./useBookings";

// "Umsätze" in four steps (knowledge/decision-views.md, "Umsätze" in four steps): at S one list of months under each
// other, from M on as many months side by side as the room holds, the newest at the left, each scrolling by itself,
// under a strip of their days. The head of a month, its shares and the days come from the core, under the same filter
// as the rows.

type BookingsProps = {
  account: { id: number; name: string } | null;
  onOpenDocument: (document: number) => void;
  /** A text a jump set, such as a party from the quick search. */
  text?: string;
  /** A period or a category a figure of Auswertungen set. */
  filter?: BookingJump;
  onClearText?: () => void;
  /** Clears the period or the category a jump set, and only that. */
  onClearFilter?: () => void;
  /** The list loads around it with the row chosen and its detail open. */
  booking?: number;
  onRenamed?: (name: string) => void;
  /** The account went with "Konto entfernen …". */
  onRemoved?: () => void;
};

/** Months under each other at S, a little more than a screen. */
const S_MONTHS = 3;
const GAP_PX = 16;
const MONTH_MOST = "760px";

export function Bookings(props: BookingsProps) {
  const { account, booking } = props;
  const menu = useAccountMenu(account);
  const layout = useDetailLayout();
  const filters = useBookingFilters(account, props.text ?? "", props.filter, props.onClearText);
  const choice = useBookingChoice(booking);
  const [area, room] = useWidth();
  const count = layout.wide ? monthCount(room - (layout.detailShown ? layout.detailWidth + GAP_PX : 0)) : S_MONTHS;
  const exporting = useExport();
  const months = useBookingMonths({ account, filters, jump: props.filter, choice, booking, count, measured: room > 0 });
  const { categories, years } = useCategoriesAndYears(months.setFailure);
  /** The months shown are loaded again, the place scrolled to stays: at S as many as were loaded. */
  const reloadLoaded = () => void months.load(months.newestMonth, "replace", layout.wide ? undefined : Math.max(S_MONTHS, months.loaded?.months.length ?? 0));
  useIntakeChanged(reloadLoaded);
  useLoadAtEnd(months, layout.wide);
  const { earlier, later } = neighborMonths(months);
  useMonthKeys(layout.wide, earlier, later, months.setNewestMonth);

  const { marks, clearAll } = filterMarks(filters, categories, props);
  const rows = months.loaded?.months.flatMap((month) => month.rows) ?? null;
  const selected = rows?.find((row) => row.id === choice.chosen) ?? null;
  return (
    <>
      {layout.wide && <MonthButtons earlier={earlier} later={later} onMonth={months.setNewestMonth} />}
      <AccountBar account={account} menu={menu} onExport={() => void exporting.run(() => commands.exportBookings({ ...filters.filterNow(0), around: null }))} />
      <div ref={area} data-steps data-columns={layout.wide ? (months.loaded?.months.length ?? 0) : 1} style={columnStyle("--detail", layout.detailWidth)} className={cn("relative grid min-h-0 flex-1 gap-4 px-6 pt-4 pb-6", layout.wide ? "grid-cols-[minmax(0,1fr)_auto]" : layout.detailShown ? "grid-cols-[minmax(0,var(--row-most))_minmax(var(--detail),1fr)]" : "grid-cols-[minmax(0,var(--row-most))]")}>
        <section aria-label="Umsätze" className={cn("peer/list flex min-h-0 flex-col rounded-panel bg-surface shadow-panel", layout.wide && "max-w-[calc(6*var(--month-most)+5*16px)]")} style={{ ["--month-most" as string]: MONTH_MOST }}>
          <FilterHead filters={filters} categories={categories} years={years} marks={marks} onClearAll={clearAll} loaded={months.loaded} wide={layout.wide} />
          {exporting.element}
          {layout.wide && months.loaded && months.loaded.days.length > 0 && <MonthDays loaded={months.loaded} chosenDay={choice.markedDay} onDay={(day) => toDay(months, choice, day)} />}
          <MonthList
            months={months}
            filtered={marks.length > 0 || filters.typed !== ""}
            wide={layout.wide}
            step={layout.step}
            rows={(month) => <MonthRows month={month} choice={choice} step={layout.step} categories={categories} onSelect={(row) => choice.selectRow(row, rows)} />}
            onKeyDown={(event) => moveSideways(event, { wide: layout.wide, months, selected, choice })}
            onClearAll={clearAll}
            onRetry={reloadLoaded}
          />
        </section>
        <section aria-label="Buchung" style={layout.wide ? { width: layout.detailWidth } : undefined} className={`${layout.detailShown ? "flex" : "hidden"} peer/detail relative min-h-0 flex-col gap-3 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel`}>
          {!layout.wide || layout.step === "M" ? layout.divider : null}
          <BookingSide
            choice={choice}
            selected={selected}
            categories={categories}
            step={layout.step}
            rows={rows}
            onChanged={reloadLoaded}
            {...categoryActions(choice, reloadLoaded)}
            onOpenDocument={props.onOpenDocument}
          />
        </section>
        <DetailHill shown={layout.detailShown} onToggle={layout.toggleDetail} />
      </div>
      <AccountDialogs account={account} menu={menu} categories={categories} onChanged={reloadLoaded} onRenamed={props.onRenamed} onRemoved={props.onRemoved} />
    </>
  );
}

/** The detail by step: as the owner sized it, the page of the document whole at L, small with its data at XL. */
function useDetailLayout() {
  const step = useViewStep();
  const wide = atLeast(step, "M");
  const [width, divider] = useColumn({ key: "bookings.detail", initial: 340, least: 280, most: 520, side: "right", label: "Breite der Buchung" });
  const detailWidth = step === "L" ? DETAIL_WITH_PAGE : step === "XL" ? DETAIL_SMALL : width;
  const [detailShown, setDetailShown] = useState(() => readFlag("bookings.detail.shown", true));
  const toggleDetail = () => {
    setDetailShown(!detailShown);
    writeLayout("bookings.detail.shown", detailShown ? false : null);
  };
  return { step, wide, divider, detailWidth, detailShown, toggleDetail };
}

function neighborMonths({ loaded }: LoadedMonths) {
  const earlier = loaded && loaded.months.length > 1 ? (loaded.months[1]?.month ?? null) : (loaded?.older ?? null);
  return { earlier, later: loaded?.newer ?? null };
}

/** The category of one booking, of every booking of its party, or of the several chosen. */
function categoryActions(choice: BookingChoice, reloadLoaded: () => void) {
  const choose = async (row: BookingRow, value: string, scope: Scope) => {
    const result = value === FOLLOW_PARTY ? await commands.bookingFollowsParty(row.id) : await commands.chooseCategory(row.id, value === "" ? null : Number(value), scope);
    choice.setCategoryFailure(result.status === "error" ? result.error.message : null);
    if (result.status === "error") return;
    reloadLoaded();
  };
  /** A booking that refuses is named by its count. One that had the category already is no refusal. */
  const chooseForSeveral = async (value: string) => {
    if (value === "") return;
    let refused = 0;
    let unchanged = 0;
    for (const id of choice.picked) {
      const result = await commands.chooseCategory(id, value === "none" ? null : Number(value), "booking");
      if (result.status === "error" && result.error.kind === "unchanged") unchanged += 1;
      else if (result.status === "error") refused += 1;
    }
    choice.setCategoryFailure(severalAnswer(refused, unchanged, choice.picked.length));
    choice.setForSeveral("");
    reloadLoaded();
  };
  return {
    onCategory: (row: BookingRow, value: string) => void choose(row, value, "booking"),
    onCategoryForParty: (row: BookingRow, value: string) => void choose(row, value, "party"),
    onSeveral: (value: string) => void chooseForSeveral(value),
  };
}

/** Left and right move the choice to the nearest day of the neighbor month. */
function moveSideways(event: KeyboardEvent<HTMLDivElement>, { wide, months, selected, choice }: { wide: boolean; months: LoadedMonths; selected: BookingRow | null; choice: BookingChoice }) {
  const { loaded, listBox } = months;
  if (!wide || !loaded || !selected || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
  const at = loaded.months.findIndex((month) => month.rows.some((row) => row.id === selected.id));
  const neighbor = loaded.months[at + (event.key === "ArrowRight" ? 1 : -1)];
  if (!neighbor || neighbor.rows.length === 0) return;
  event.preventDefault();
  const dayOf = (iso: string) => Number(iso.slice(8, 10));
  const nearest = neighbor.rows.reduce((best, row) => (Math.abs(dayOf(row.day) - dayOf(selected.day)) < Math.abs(dayOf(best.day) - dayOf(selected.day)) ? row : best));
  choice.chooseOnly(nearest.id);
  requestAnimationFrame(() => listBox.current?.querySelector<HTMLElement>(`[data-booking="${nearest.id}"] [role=option]`)?.focus());
}

/** A day of the strip: its month scrolls to it, its rows are marked. */
function toDay({ listBox }: LoadedMonths, choice: BookingChoice, day: string) {
  choice.setMarkedDay(day);
  listBox.current?.querySelector<HTMLElement>(`[data-day="${day}"] [role=option]`)?.scrollIntoView({ block: "start", behavior: "smooth" });
}

function MonthButtons({ earlier, later, onMonth }: { earlier: string | null; later: string | null; onMonth: (month: string) => void }) {
  return (
    <BarActions>
      <Button kind="plain" disabled={!earlier} onClick={() => earlier && onMonth(earlier)}>
        ‹ Früher
      </Button>
      <Button kind="plain" disabled={!later} onClick={() => later && onMonth(later)}>
        Später ›
      </Button>
    </BarActions>
  );
}

type AccountMenu = ReturnType<typeof useAccountMenu>;

function AccountBar({ account, menu, onExport }: { account: { id: number; name: string } | null; menu: AccountMenu; onExport: () => void }) {
  const { accountRow } = menu;
  return (
    <>
      <BarActions>
        {accountRow?.byHand && (
          <Button kind="plain" icon="plus" onClick={() => menu.setAdding(true)}>
            Buchung von Hand …
          </Button>
        )}
        {accountRow?.depot && (
          <Button kind="plain" onClick={() => menu.setValuing(true)}>
            {ADD_VALUE}
          </Button>
        )}
      </BarActions>
      <BarActions>
        <Menu
          align="end"
          entries={[
            { label: "Als Tabelle exportieren …", icon: "download", onSelect: onExport },
            ...(account ? [{ label: "Konto umbenennen …", onSelect: () => menu.setRenaming(true) }] : []),
            ...(accountRow ? [{ label: "Kontoart …", onSelect: () => menu.setKindOpen(true) }] : []),
            ...(accountRow?.openingFree ? [{ label: "Startsaldo …", onSelect: () => menu.setOpening(true) }] : []),
            ...(accountRow?.byHand ? [{ label: "Konto entfernen …", icon: "trash" as const, danger: true, onSelect: () => menu.setRemoving(true) }] : []),
          ]}
          trigger={(props) => <Button {...props} kind="plain" icon="more" label="Mehr" />}
        />
      </BarActions>
    </>
  );
}

/** The detail folds away by a hill on its edge and comes back by one on the list's (rule 25 of knowledge/decision-views.md). */
function DetailHill({ shown, onToggle }: { shown: boolean; onToggle: () => void }) {
  // Placed in the grid area of its panel with both lines named, so it stands on that edge.
  return (
    <EdgeHill
      grows={shown ? "left" : "right"}
      points={shown ? "right" : "left"}
      fill="var(--surface)"
      label={shown ? "Buchung ausblenden" : "Buchung einblenden"}
      title={shown ? "Buchung ausblenden" : "Buchung einblenden"}
      onClick={onToggle}
      className={shown ? "right-full col-start-2 col-end-3 row-start-1 row-end-2 peer-hover/detail:opacity-100" : "left-full col-start-1 col-end-2 row-start-1 row-end-2 peer-hover/list:opacity-100"}
    />
  );
}

type DialogsProps = { account: { id: number; name: string } | null; menu: AccountMenu; categories: CategoryRow[]; onChanged: () => void; onRenamed?: (name: string) => void; onRemoved?: () => void };

function AccountDialogs({ account, menu, categories, onChanged, onRenamed, onRemoved }: DialogsProps) {
  const { accountRow } = menu;
  return (
    <>
      {account && <RenameAccount open={menu.renaming} account={account} onClose={() => menu.setRenaming(false)} onRenamed={(name) => onRenamed?.(name)} />}
      {accountRow && <AccountKind open={menu.kindOpen} account={accountRow} onClose={() => menu.setKindOpen(false)} onSaved={onChanged} />}
      {account && accountRow?.byHand && <RemoveAccount open={menu.removing} account={account} onClose={() => menu.setRemoving(false)} onRemoved={() => onRemoved?.()} />}
      {account && <OpeningBalance open={menu.opening} account={account} opening={accountRow?.openingDay != null && accountRow.openingCents != null ? { day: accountRow.openingDay, cents: accountRow.openingCents } : null} byHand={accountRow?.byHand ?? false} onClose={() => menu.setOpening(false)} onSaved={onChanged} />}
      {accountRow?.depot && <DepotValue open={menu.valuing} account={accountRow} start={null} last={accountRow.depot.values[0] ?? null} onClose={() => menu.setValuing(false)} onSaved={onChanged} />}
      <HandBooking open={menu.adding} account={account?.id ?? null} start={null} categories={categories} onClose={() => menu.setAdding(false)} onSaved={onChanged} />
    </>
  );
}
