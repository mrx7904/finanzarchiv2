import type { KeyboardEvent } from "react";
import type { BookingMonths, BookingRow, CategoryRow, MonthColumn } from "../bindings";
import { Button, DayStrip, DenseRow, EmptyState, Failure, GroupHead, List, LoadingRows, atLeast, cn, rampColor, type Step } from "../ui";
import { bookingWho, bookingsWord, formatIsoDay, signedAmount } from "./describe";
import type { BookingChoice, LoadedMonths } from "./useBookings";

const DAY_STRIP_PX = 64;

/** "26.11." of a day. */
const shortDay = (iso: string) => formatIsoDay(iso).slice(0, 6);

type RowsProps = { month: MonthColumn; choice: BookingChoice; step: Step; categories: CategoryRow[]; onSelect: (row: BookingRow) => void };

/** The rows of one month; Strg and Umschalt on a click add to the choice. */
export function MonthRows({ month, choice, step, categories, onSelect }: RowsProps) {
  const categoryOf = (row: BookingRow) => (row.category === null ? null : (categories.find((one) => one.id === row.category)?.name ?? null));
  return (
    <List label={month.title} className="gap-0">
      {month.rows.map((row) => (
        <div
          key={row.id}
          data-booking={row.id}
          data-day={row.day}
          className={cn(choice.markedDay === row.day && "rounded-row shadow-[inset_3px_0_0_var(--warn)]")}
          onClickCapture={(event) => {
            choice.pickKeys.current = { toggle: event.ctrlKey || event.metaKey, range: event.shiftKey };
          }}
        >
          <DenseRow
            lead={shortDay(row.day)}
            title={bookingWho(row.party, row.otherSide, row.kind)}
            detail={[row.movement ? "Umbuchung" : row.purpose || row.kind, atLeast(step, "L") ? categoryOf(row) : null].filter(Boolean).join(" · ")}
            figure={signedAmount(row)}
            selected={row.id === choice.chosen || choice.picked.includes(row.id)}
            onSelect={() => onSelect(row)}
          />
        </div>
      ))}
    </List>
  );
}

/** The strip of the days of the months shown, from M on; a day clicked scrolls its month to it. */
export function MonthDays({ loaded, chosenDay, onDay }: { loaded: BookingMonths; chosenDay: string | null; onDay: (day: string) => void }) {
  const months = loaded.months;
  return (
    <div className="border-b border-line px-4.5 pt-2 pb-1">
      <DayStrip
        title={months.length > 1 ? `${months.at(-1)?.title} bis ${months[0]?.title}` : (months[0]?.title ?? "")}
        height={DAY_STRIP_PX}
        days={loaded.days.map((day) => ({ label: shortDay(day.day), full: formatIsoDay(day.day), out: day.spending, income: day.income }))}
        chosen={chosenDay && loaded.days.some((day) => day.day === chosenDay) ? loaded.days.findIndex((day) => day.day === chosenDay) : null}
        onChoose={(at) => {
          const day = loaded.days[at];
          if (day) onDay(day.day);
        }}
      />
    </div>
  );
}

type ListProps = {
  months: LoadedMonths;
  filtered: boolean;
  wide: boolean;
  step: Step;
  rows: (month: MonthColumn) => React.ReactNode;
  onKeyDown: (event: KeyboardEvent<HTMLDivElement>) => void;
  onClearAll: () => void;
  onRetry: () => void;
};

/** The months side by side from M on, each scrolling by itself, at S under each other with the next loading at the end. */
export function MonthList({ months: { listBox, listEnd, loaded, failure }, filtered, wide, step, rows, onKeyDown, onClearAll, onRetry }: ListProps) {
  const months = loaded?.months ?? [];
  return (
    <div ref={listBox} onKeyDown={onKeyDown} className={cn("min-h-0 flex-1", wide ? "grid gap-4 overflow-hidden p-1" : "overflow-y-auto")} style={wide ? { gridTemplateColumns: `repeat(${Math.max(1, months.length)}, minmax(0, var(--month-most)))` } : undefined}>
      {loaded === null ? (
        <LoadingRows loading={failure === null} density="dense" rows={12} />
      ) : months.length === 0 && failure === null ? (
        // Nothing found says why and offers the way back to every booking.
        filtered ? (
          <EmptyState icon="search" title="Keine Buchung passt" hint="Weniger Filter oder ein anderer Zeitraum zeigen mehr." actions={<Button onClick={onClearAll}>Alle Filter löschen</Button>} className={wide ? "col-span-full" : undefined} />
        ) : (
          <EmptyState icon="card" title="Noch keine Buchungen" hint="Sie kommen mit dem ersten Kontoauszug eines Kontos." className={wide ? "col-span-full" : undefined} />
        )
      ) : wide ? (
        months.map((month) => (
          <div key={month.month} data-month={month.month} data-month-column className="flex min-h-0 min-w-0 flex-col border-line not-last:border-r">
            <MonthHead month={month} step={step} />
            <div className="min-h-0 flex-1 overflow-y-auto">{rows(month)}</div>
          </div>
        ))
      ) : (
        months.map((month) => (
          <div key={month.month} role="group" aria-label={month.title} data-month={month.month}>
            {/* The head and the shares stand on the edge of the rows' text, 14 px into the panel. */}
            <div className="px-1">
              <GroupHead title={month.title} figures={<MonthFigures month={month} />} />
              <Shares month={month} />
            </div>
            {rows(month)}
          </div>
        ))
      )}
      {failure && (
        <div className={cn("flex items-center gap-3 px-3.5 py-3", wide && "col-span-full")}>
          <Failure text={failure} />
          <Button size="small" onClick={onRetry}>
            Erneut versuchen
          </Button>
        </div>
      )}
      {!wide && <div ref={listEnd} aria-hidden className="h-px" />}
    </div>
  );
}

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

/** From M on: the title and count, money in, out and what is left, and the shares; at XL the first three categories. */
function MonthHead({ month, step }: { month: MonthColumn; step: Step }) {
  return (
    <div className="flex flex-col gap-1.5 border-b border-line px-3.5 pt-2 pb-2">
      <div className="flex items-baseline justify-between gap-3">
        <span className="font-semibold">{month.title}</span>
        <span className="text-small text-fg-muted tabular-nums">
          {month.count} {bookingsWord(month.count)}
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
