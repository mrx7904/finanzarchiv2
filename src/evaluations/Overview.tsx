// "Auswertungen" in four steps (knowledge/decision-evaluations.md, "The four steps of Auswertungen"): S shows a year at a
// glance, M adds a fifth figure, the courses, the table "Wofür" and the salary, L the weeks, category by month, the
// bridge from balance to balance, the largest payees and the balance day by day, XL five years side by side. All of it
// is of the chosen months, a year or a period, and compares with the period before (`period.ts`). Every step shows what
// the one below shows (knowledge/decision-views.md, "The four steps of a view"). Every figure comes from the core and
// leads to the bookings it sums, with the arrow back.
//
// Every block is a function the grid calls in its order, so a block that stands in the place of another at the next
// step is the `Block` React keeps there.
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import type {
  BalanceDaysRow,
  HintRow,
  RecurringRow_Serialize as RecurringRow,
  PeriodRow_Serialize as PeriodRow,
  SalaryPeriodRow_Serialize as SalaryPeriodRow,
  StepsRow_Serialize as StepsRow,
} from "../bindings";
import { formatIsoDay } from "../money/describe";
import type { BookingJump } from "../navigation";
import { AreaLine, Bridge, Button, CategoryGrid, ChangeMark, Course, FigureBand, MonthDots, PairedBars, StackedBars, atLeast, cn, euros, rampColor, type Change, type KeyFigure, type MonthState, type Step, wholeEuros } from "../ui";
import { missingMonths, salaryMonthLabel } from "./derive";
import { NO_ADVICE } from "./Pages";
import { type Months, monthsOf, periodWords, shortMonth, wholeYear, yearMonths } from "./period";

export type OverviewData = {
  months: Months;
  steps: StepsRow;
  row: PeriodRow;
  salary: SalaryPeriodRow | null;
  recurring: RecurringRow[];
  hints: HintRow[];
  days: BalanceDaysRow | null;
  /** The balance over the five years of XL, loaded only there. */
  history: BalanceDaysRow | null;
};

type Handlers = {
  onBookings: (jump: BookingJump) => void;
  onBooking: (booking: number) => void;
  onRecurring: () => void;
  onSalary: () => void;
  onHints: () => void;
  onHint: (hint: HintRow) => void;
};

/** Below this a chart is not drawn, its block is too low for it. */
const CHART_LEAST_PX = 60;
/** What a chart leaves of its block's height for its legend and its axis. */
const BESIDE_BARS_PX = 52;
const BESIDE_BRIDGE_PX = 34;
const BESIDE_LINE_PX = 30;
/** The line day by day and the balances of the accounts under it. */
const BESIDE_DAILY_PX = 60;
/** The most labels under a chart of the months, of the days and of the years. */
const LABELS = { months: 12, days: 8, years: 5 };
/** The row of a recurring payment shows the months of the period, of a longer one its last twelve. */
const DOT_MONTHS = 12;
const SHOWN = { payeesXL: 12, payees: 8, payers: 4, recurringAtS: 5, hintsBelowL: 3, yearsOfCategories: 4 };
const ROW_BUTTON = "flex h-8 shrink-0 items-center gap-3 border-t border-line text-left text-small transition-quick hover:bg-hover";
const TABLE_HEAD = "flex items-center gap-3 pb-1.5 text-small text-fg-muted";

/** The places of the blocks at each step. */
const LAYOUT: Record<Step, { columns: string; rows: string; areas: string[] }> = {
  S: { columns: "minmax(0,1fr) minmax(0,1fr) minmax(0,1fr)", rows: "auto minmax(0,1.15fr) minmax(0,1fr)", areas: ["figures figures figures", "months months wofuer", "balance recurring notable"] },
  M: { columns: "repeat(4, minmax(0,1fr))", rows: "auto minmax(0,1.2fr) minmax(0,1fr)", areas: ["figures figures figures figures", "months months wofuer wofuer", "balance salary recurring notable"] },
  L: { columns: "repeat(4, minmax(0,1fr))", rows: "auto repeat(3, minmax(0,1fr))", areas: ["figures figures figures figures", "weeks weeks grid grid", "bridge bridge wofuer payees", "balance salary recurring notable"] },
  XL: { columns: "repeat(6, minmax(0,1fr))", rows: "auto repeat(3, minmax(0,1fr))", areas: ["figures figures figures figures figures figures", "weeks weeks grid grid years years", "bridge bridge wofuer payees categoryYears categoryYears", "balance history salary recurring notable notable"] },
};

export function Overview({ data, step, ...on }: { data: OverviewData; step: Step } & Handlers) {
  const view = viewOf(data, step, on);
  const layout = LAYOUT[step];
  return (
    <div data-steps className={cn("grid min-h-0 flex-1 px-6 pt-4 pb-6", atLeast(step, "M") ? "gap-5" : "gap-3.5")} style={{ gridTemplateColumns: layout.columns, gridTemplateRows: layout.rows, gridTemplateAreas: layout.areas.map((line) => `"${line}"`).join(" ") }}>
      <section data-block="figures" aria-label="Kennzahlen" style={{ gridArea: "figures" }} className="min-w-0 overflow-hidden rounded-panel bg-surface shadow-panel">
        <FigureBand step={step} figures={view.figures.map((figure) => ({ ...figure, inert: !figure.open }))} onChoose={(at) => view.figures[at]?.open?.()} />
      </section>
      {atLeast(step, "L") ? weeksBlock(view) : monthsBlock(view)}
      {wofuerBlock(view)}
      {atLeast(step, "L") && gridBlock(view)}
      {atLeast(step, "L") && bridgeBlock(view)}
      {atLeast(step, "L") && payeesBlock(view)}
      {balanceBlock(view)}
      {atLeast(step, "M") && salaryBlock(view)}
      {recurringBlock(view)}
      {notableBlock(view)}
      {atLeast(step, "XL") && yearsBlock(view)}
      {atLeast(step, "XL") && categoryYearsBlock(view)}
      {atLeast(step, "XL") && historyBlock(view)}
    </div>
  );
}

/** What every block reads: the data, the words and the months of the period, the figures and the ways to the bookings. */
function viewOf(data: OverviewData, step: Step, on: Handlers) {
  const base = baseOf(data, step, on);
  return { ...base, figures: figureList(base), swatch: swatchOf(data.steps) };
}
type View = ReturnType<typeof viewOf>;
type Base = ReturnType<typeof baseOf>;

function baseOf(data: OverviewData, step: Step, on: Handlers) {
  const { steps } = data;
  const words = periodWords(data.months);
  const to = steps.figures.to;
  /** Every month of the period, and of them those up to its end, which a running period has not reached. */
  const allMonths = monthsOf(data.months);
  const shownMonths = allMonths.filter((month) => month.first <= to);
  const yearRange = { from: steps.first, to };
  const ownGroups = steps.groups.filter((group) => !group.rest).flatMap((group) => (group.id === null ? [] : [group.id]));
  /** The bookings of a group of a chart between two days: one category, or every other one as "Übrige". */
  const openGroup = (group: number, range: { from: string; to: string }, label: string) => {
    const chosen = steps.groups[group];
    if (!chosen) return;
    on.onBookings({ ...range, direction: "out", label: `${chosen.name} ${label}`, ...(chosen.rest ? { exceptCategories: ownGroups } : { category: chosen.id ?? undefined }) });
  };
  const openCategory = (id: number | null, name: string, range: { from: string; to: string }, label: string) =>
    on.onBookings({ ...range, direction: "out", label: `${name} ${label}`, ...(id === null ? { withoutCategory: true } : { category: id }) });
  const monthBounds = (month: number) => ({ from: shownMonths[month]?.first ?? yearRange.from, to: shownMonths[month]?.end ?? to });
  return { ...data, step, on, words, year: wholeYear(data.months), to, until: (iso: string) => iso <= to, allMonths, shownMonths, last: shownMonths.length - 1, yearRange, groupNames: steps.groups.map((group) => group.name), openGroup, openCategory, monthBounds };
}

/** The change from the period before as a mark: up is better for income, worse for spending. */
function change(now: number, before: number, upIsGood: boolean): Change | undefined {
  if (before === 0) return undefined;
  const percent = Math.round(((now - before) / Math.abs(before)) * 1000) / 10;
  const text = `${percent > 0 ? "+" : ""}${percent.toLocaleString("de-DE")} %`;
  return { text, tone: percent === 0 ? "same" : percent > 0 === upIsGood ? "better" : "worse" };
}

/** A label under every one up to `most`, else under every n-th. */
function everyNth(count: number, most: number): number {
  return Math.max(1, Math.ceil(count / most));
}

/** The last balance of each week, and the last one of all. */
function isWeekEnd(point: { day: string }, at: number, all: unknown[]): boolean {
  return new Date(`${point.day}T00:00:00Z`).getUTCDay() === 0 || at === all.length - 1;
}

function balancePoints(points: { day: string; cents: number }[]) {
  return points.map((point) => ({ label: formatIsoDay(point.day).slice(0, 6), full: formatIsoDay(point.day), cents: point.cents }));
}

/** The band of key figures: four at S, the fixed costs from M, the spending without a document from L. */
function figureList({ steps, row, days, step, words, to, shownMonths, yearRange, on }: Base): (KeyFigure & { open?: () => void })[] {
  const monthPlaces = shownMonths.map((_, at) => at);
  const monthNames = shownMonths.map((month) => month.full);
  const monthEnds = days ? shownMonths.map((month) => days.total.filter((point) => point.day <= month.end).at(-1)?.cents ?? 0) : [];
  const figureRow = steps.figures;
  return [
    { label: "Einnahmen", value: euros(figureRow.income.now, true), change: change(figureRow.income.now, figureRow.income.before, true), note: words.compared, course: monthPlaces.map((at) => row.income[at]?.cents ?? 0), courseLabels: monthNames, open: () => on.onBookings({ ...yearRange, direction: "in", label: `Einnahmen ${words.title}` }) },
    { label: "Ausgaben", value: euros(figureRow.spending.now), change: change(figureRow.spending.now, figureRow.spending.before, false), note: words.compared, course: monthPlaces.map((at) => row.spending[at]?.cents ?? 0), courseLabels: monthNames, open: () => on.onBookings({ ...yearRange, direction: "out", label: `Ausgaben ${words.title}` }) },
    { label: "Übrig", value: euros(figureRow.left.now, true), change: change(figureRow.left.now, figureRow.left.before, true), note: words.compared },
    { label: "Kontostand", value: euros(figureRow.balance.now), change: change(figureRow.balance.now, figureRow.balance.before, true), note: `am ${formatIsoDay(to)}`, course: monthEnds, courseLabels: monthNames },
    ...(atLeast(step, "M") ? [{ label: "Fixkosten", value: euros(figureRow.fixed.now), change: change(figureRow.fixed.now, figureRow.fixed.before, false), note: "wiederkehrend", open: on.onRecurring }] : []),
    ...(atLeast(step, "L") ? [{ label: "Ohne Beleg", value: euros(figureRow.withoutDocument.now), change: change(figureRow.withoutDocument.now, figureRow.withoutDocument.before, false), note: words.compared }] : []),
  ];
}

/** The swatch of a category: the gray of its group. */
function swatchOf(steps: StepsRow) {
  return (id: number | null) => {
    const at = steps.groups.findIndex((group) => !group.rest && group.id !== null && group.id === id);
    return rampColor(at >= 0 ? at : steps.groups.length - 1);
  };
}

/** The height a chart gets in its block, measured, so a block fills its row and the view fits without scrolling. */
function Fill({ children }: { children: (height: number) => ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(0);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const measure = () => setHeight(element.clientHeight);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return (
    <div ref={box} className="min-h-0 flex-1 overflow-hidden">
      {height > CHART_LEAST_PX ? children(height) : null}
    </div>
  );
}

function Block({ name, title, figure, action, area, children }: { name: string; title: string; figure?: ReactNode; action?: { label: string; onSelect: () => void }; area: string; children: ReactNode }) {
  return (
    <section data-block={name} aria-label={title} style={{ gridArea: area }} className="flex min-h-0 min-w-0 flex-col gap-3 rounded-panel bg-surface p-4 shadow-panel">
      <div className="flex min-w-0 items-baseline justify-between gap-3">
        {/* The title keeps its room, the figure beside it gives way first. */}
        <h2 className="max-w-full shrink-0 truncate text-heading font-semibold">{title}</h2>
        <span className="flex min-w-0 items-baseline gap-3">
          {figure && <span className="truncate text-small text-fg-muted tabular-nums">{figure}</span>}
          {action && (
            <Button size="small" kind="plain" onClick={action.onSelect}>
              {action.label}
            </Button>
          )}
        </span>
      </div>
      {children}
    </section>
  );
}

function weeksBlock({ steps, words, to, groupNames, openGroup }: View) {
  const shownWeeks = steps.weeks.filter((week) => week.from <= to);
  const span = (week: { from: string; to: string }) => `${formatIsoDay(week.from)} bis ${formatIsoDay(week.to)}`;
  return (
    <Block name="weeks" area="weeks" title="Ausgaben je Woche, nach Kategorie" figure={`bis ${formatIsoDay(to)}`}>
      <Fill>
        {(height) => (
          <StackedBars
            title={`Ausgaben je Woche ${words.title}`}
            categories={groupNames}
            height={height - BESIDE_BARS_PX}
            every={4}
            columns={shownWeeks.map((week) => ({ label: formatIsoDay(week.from).slice(0, 6), full: span(week), parts: week.parts, income: week.income }))}
            onChoosePart={(at, part) => {
              const week = shownWeeks[at];
              if (week) openGroup(part, { from: week.from, to: week.to }, span(week));
            }}
          />
        )}
      </Fill>
    </Block>
  );
}

function monthsBlock({ steps, words, to, shownMonths, groupNames, openGroup, monthBounds }: View) {
  return (
    <Block name="months" area="months" title="Ausgaben je Monat, nach Kategorie" figure={`bis ${formatIsoDay(to)}`}>
      <Fill>
        {(height) => (
          <StackedBars
            title={`Ausgaben je Monat ${words.title}`}
            categories={groupNames}
            height={height - BESIDE_BARS_PX}
            every={everyNth(shownMonths.length, LABELS.months)}
            columns={shownMonths.map((month, at) => ({ label: month.short, full: month.full, parts: steps.months[at] ?? [], income: steps.monthIncome[at] ?? 0 }))}
            onChoosePart={(month, part) => openGroup(part, monthBounds(month), shownMonths[month]?.full ?? words.title)}
          />
        )}
      </Fill>
    </Block>
  );
}

/** Every category of spending with its share, its count, its sum now and before, its change and its course. */
function categoryRows({ steps, row, last }: View) {
  return steps.grid
    .map((cell) => {
      const part = row.categories.find((one) => !one.income && one.id === cell.id);
      return { id: cell.id, name: cell.name ?? "Ohne Kategorie", cents: part?.sum.cents ?? 0, count: part?.sum.count ?? 0, before: cell.before, months: cell.months.slice(0, last + 1) };
    })
    .filter((one) => one.cents !== 0 || one.before !== 0);
}

function wofuerBlock(view: View) {
  const { steps, step, words, yearRange, swatch, openCategory } = view;
  const spending = steps.figures.spending.now;
  const categories = categoryRows(view);
  const share = spending > 0 ? Math.round((steps.figures.fixed.now / spending) * 100) : null;
  return (
    <Block name="wofuer" area="wofuer" title="Wofür" figure={`${categories.length} Kategorien · ${euros(spending)}`}>
      <div className="@container flex min-h-0 flex-1 flex-col overflow-y-auto">
        {atLeast(step, "M") && (
          <div className={TABLE_HEAD}>
            <span className="flex-1">Kategorie</span>
            <span className="w-11 text-right">Anteil</span>
            {atLeast(step, "L") && <span className="w-12 text-right">Buch.</span>}
            <span className="w-24 text-right">{words.now}</span>
            {atLeast(step, "L") && <span className="w-24 text-right">{words.before}</span>}
            <span className="w-16 text-right">{words.change}</span>
            <span className="w-[72px]">je Monat</span>
          </div>
        )}
        {categories.map((one) => {
          const moved = change(one.cents, one.before, false);
          return (
            <button key={one.id ?? "none"} type="button" onClick={() => openCategory(one.id, one.name, yearRange, words.title)} className={ROW_BUTTON}>
              <span aria-hidden className="size-[9px] shrink-0 rounded-[2px]" style={{ background: swatch(one.id) }} />
              <span className="min-w-[5rem] flex-1 truncate">{one.name}</span>
              {atLeast(step, "M") && <span className="w-11 text-right text-fg-muted tabular-nums">{spending > 0 ? `${Math.round((one.cents / spending) * 100)} %` : ""}</span>}
              {atLeast(step, "L") && <span className="w-12 text-right text-fg-muted tabular-nums">{one.count}</span>}
              <span className={cn("text-right font-medium whitespace-nowrap tabular-nums", atLeast(step, "M") && "w-24")}>{euros(one.cents)}</span>
              {atLeast(step, "L") && <span className="w-24 text-right text-fg-muted tabular-nums">{euros(one.before)}</span>}
              {/* In a column too narrow for it the change gives way, the amount stays. */}
              <span className={cn("text-right @max-[16rem]:hidden", atLeast(step, "M") && "w-16")}>{moved ? <ChangeMark change={moved} /> : null}</span>
              {atLeast(step, "M") && <Course title={one.name} values={one.months} width={72} height={20} hidden />}
            </button>
          );
        })}
        {share !== null && <p className="border-t border-line pt-2 text-small text-fg-muted">Wiederkehrend: {share} % der Ausgaben</p>}
      </div>
    </Block>
  );
}

function gridBlock({ steps, words, shownMonths, last, openCategory, monthBounds }: View) {
  return (
    <Block name="grid" area="grid" title="Kategorie mal Monat" figure="in Euro">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <CategoryGrid
          title={`Ausgaben ${words.title}, Kategorie mal Monat`}
          columns={shownMonths.map((month) => month.short)}
          rows={steps.grid.map((cell) => ({ name: cell.name ?? "Ohne Kategorie", values: cell.months.slice(0, last + 1) }))}
          onChoose={(rowAt, month) => {
            const cell = steps.grid[rowAt];
            if (cell) openCategory(cell.id, cell.name ?? "Ohne Kategorie", monthBounds(month), shownMonths[month]?.full ?? words.title);
          }}
        />
      </div>
    </Block>
  );
}

function bridgeBlock({ steps, words, yearRange, openCategory, on }: View) {
  const { bridge } = steps;
  return (
    <Block name="bridge" area="bridge" title="Vom Kontostand zum Kontostand" figure={`${formatIsoDay(bridge.startDay)} bis ${formatIsoDay(bridge.endDay)}`}>
      <Fill>
        {(height) => (
          <Bridge
            title={`Vom Kontostand zum Kontostand ${words.title}`}
            height={height - BESIDE_BRIDGE_PX}
            start={{ label: formatIsoDay(bridge.startDay), cents: bridge.start }}
            steps={bridge.steps.map((one) => ({ name: one.name, cents: one.cents }))}
            end={{ label: formatIsoDay(bridge.endDay), cents: bridge.end }}
            onChoose={(at) => {
              const one = bridge.steps[at];
              if (!one) return;
              if (one.kind === "income") on.onBookings({ ...yearRange, direction: "in", label: `Einnahmen ${words.title}` });
              else if (one.kind === "moves") on.onBookings({ ...yearRange, direction: "moves", label: `Umbuchungen ${words.title}` });
              else if (one.kind === "spending") openCategory(one.category, one.name, yearRange, words.title);
            }}
          />
        )}
      </Fill>
    </Block>
  );
}

function payeesBlock({ row, step, words, yearRange, on }: View) {
  const payees = row.parties.filter((part) => !part.income && part.id !== null).slice(0, atLeast(step, "XL") ? SHOWN.payeesXL : SHOWN.payees);
  const payers = row.parties.filter((part) => part.income && part.id !== null).slice(0, SHOWN.payers);
  return (
    <Block name="payees" area="payees" title="Größte Empfänger" figure={`${payees.length} von ${row.parties.filter((part) => !part.income).length}`}>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {[
          { title: null, parts: payees, direction: "out" as const },
          { title: "Einnahmen von", parts: payers, direction: "in" as const },
        ].map((side) => (
          <div key={side.direction} className="flex flex-col">
            {side.title && side.parts.length > 0 && <h3 className="pt-3 pb-1 text-small font-medium text-fg-muted">{side.title}</h3>}
            {side.parts.map((part) => (
              <button key={part.id} type="button" onClick={() => on.onBookings({ ...yearRange, party: part.id ?? 0, direction: side.direction, label: `${part.name} ${words.title}` })} className={ROW_BUTTON}>
                <span className="min-w-0 flex-1 truncate">{part.name}</span>
                <span className="w-16 text-right text-fg-muted tabular-nums">{part.sum.count} ×</span>
                <span className="w-24 text-right font-medium tabular-nums">{side.direction === "in" ? euros(part.sum.cents, true) : euros(part.sum.cents)}</span>
              </button>
            ))}
          </div>
        ))}
      </div>
    </Block>
  );
}

function balanceBlock({ steps, days, step, words, until }: View) {
  const weekly = days ? days.total.filter((point, at, all) => until(point.day) && isWeekEnd(point, at, all)) : [];
  const daily = days ? days.total.filter((point) => until(point.day)) : [];
  return (
    <Block name="balance" area="balance" title={atLeast(step, "L") ? "Kontostand, Tag für Tag" : "Kontostand, Woche für Woche"} figure={euros(steps.figures.balance.now)}>
      <Fill>
        {(height) =>
          atLeast(step, "L") ? (
            <div className="flex h-full flex-col gap-2">
              <AreaLine title={`Kontostand ${words.title} Tag für Tag`} height={height - BESIDE_DAILY_PX} points={balancePoints(daily)} every={everyNth(daily.length, LABELS.days)} />
              <div className="flex flex-wrap gap-x-4 text-small text-fg-muted tabular-nums">
                {days?.accounts.map((account) => (
                  <span key={account.id}>
                    {account.name} {euros(account.days.filter((point) => until(point.day)).at(-1)?.cents ?? 0)}
                  </span>
                ))}
              </div>
            </div>
          ) : (
            <AreaLine title={`Kontostand ${words.title} Woche für Woche`} height={height - BESIDE_LINE_PX} points={balancePoints(weekly)} every={atLeast(step, "M") ? everyNth(weekly.length, LABELS.days) : weekly.length} />
          )
        }
      </Fill>
    </Block>
  );
}

function salaryBlock({ salary, step, words, allMonths, on }: View) {
  const shortOf = (key: string) => allMonths.find((month) => month.key === key)?.short ?? shortMonth(key);
  return (
    <Block name="salary" area="salary" title="Gehalt" action={{ label: "Alle Beträge", onSelect: on.onSalary }} figure={salary && salary.missing > 0 ? missingMonths(salary.missing) : undefined}>
      <Fill>
        {(height) => {
          if (!salary) return <p className="text-small text-fg-muted">Keine Lohnabrechnung {words.within}</p>;
          const amount = (month: (typeof salary.months)[number], field: string) => month.amounts.find((one) => one.field === field)?.cents ?? 0;
          if (atLeast(step, "L")) {
            const fields = salary.totals.filter((one) => one.field !== "brutto");
            return (
              <StackedBars
                title={`Gehalt ${words.title}`}
                categories={fields.map((one) => one.label)}
                height={height - BESIDE_BARS_PX}
                columns={salary.months.map((month) => ({ label: shortOf(month.month), full: salaryMonthLabel(month.month), parts: fields.map((one) => amount(month, one.field)) }))}
                onChoose={() => on.onSalary()}
              />
            );
          }
          return (
            <PairedBars
              title={`Gehalt ${words.title}`}
              names={["Brutto", "Netto"]}
              height={height - BESIDE_BARS_PX}
              columns={salary.months.map((month) => ({ label: shortOf(month.month), full: salaryMonthLabel(month.month), a: amount(month, "brutto"), b: amount(month, "netto") }))}
              onChoose={() => on.onSalary()}
            />
          );
        }}
      </Fill>
    </Block>
  );
}

type Dot = { label: string; state: MonthState; cents: number | null; booking: number | null };

/** Each month of a payment: paid, paid with another amount than before, due, or nothing. */
function statesOf(payment: RecurringRow, dotMonths: View["allMonths"], to: string): Dot[] {
  return dotMonths.map((month): Dot => {
    const paid = payment.history.filter((point) => point.day.startsWith(month.key));
    const previous = payment.history.filter((point) => point.day < month.key).at(-1);
    const first = paid[0];
    if (first) return { label: month.full, state: previous && previous.cents !== first.cents ? "changed" : "paid", cents: Math.abs(first.cents), booking: first.booking };
    const due = payment.next !== null && payment.next.slice(0, 7) === month.key;
    return { label: month.full, state: month.first > to || due ? "open" : "none", cents: null, booking: null };
  });
}

function recurringBlock({ recurring, step, allMonths, to, on }: View) {
  const running = recurring.filter((one) => !one.incoming && !one.ended).sort((a, b) => Math.abs(b.perYearCents) - Math.abs(a.perYearCents));
  const shownRecurring = atLeast(step, "M") ? running : running.slice(0, SHOWN.recurringAtS);
  const dotMonths = allMonths.slice(-DOT_MONTHS);
  return (
    <Block name="recurring" area="recurring" title="Wiederkehrend" action={{ label: "Alle", onSelect: on.onRecurring }} figure={`${running.length} laufend`}>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {atLeast(step, "M") && (
          <div aria-hidden className="grid grid-cols-[minmax(0,7rem)_minmax(0,1fr)_5rem] gap-3 pb-1 text-[11px] text-fg-muted">
            <span />
            <span className="flex justify-between">
              {dotMonths.map((month) => (
                <span key={month.key} className="w-5 text-center">
                  {month.short.slice(0, 1)}
                </span>
              ))}
            </span>
            <span />
          </div>
        )}
        {shownRecurring.map((payment) => {
          const states = statesOf(payment, dotMonths, to);
          return (
            <div key={`${payment.party}-${payment.incoming}-${payment.rhythm}-${payment.since}`} className={cn("grid shrink-0 items-center border-t border-line py-1 text-small", atLeast(step, "M") ? "grid-cols-[minmax(0,7rem)_minmax(0,1fr)_5rem] gap-3" : "grid-cols-[minmax(0,1fr)_auto] gap-x-3")}>
              <span className="truncate">{payment.name}</span>
              {!atLeast(step, "M") && <span className="text-right tabular-nums">{payment.text}</span>}
              <div className={atLeast(step, "M") ? "min-w-0" : "col-span-2 min-w-0"}>
                <MonthDots
                  title={payment.name}
                  months={states}
                  onChoose={(month) => {
                    const booking = states[month]?.booking;
                    if (booking) on.onBooking(booking);
                  }}
                />
              </div>
              {atLeast(step, "M") && <span className="text-right tabular-nums">{payment.text}</span>}
            </div>
          );
        })}
      </div>
    </Block>
  );
}

function notableBlock({ hints, salary, step, on }: View) {
  const shownHints = atLeast(step, "L") ? hints : hints.slice(0, SHOWN.hintsBelowL);
  return (
    <Block name="notable" area="notable" title="Auffällig" figure={NO_ADVICE}>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {shownHints.map((hint) => (
          <button key={hint.key} type="button" disabled={hint.bookings.length === 0} onClick={() => on.onHint(hint)} className="flex shrink-0 flex-col border-t border-line py-1.5 text-left text-small transition-quick enabled:hover:bg-hover">
            <span className="font-medium">{hint.subject}</span>
            <span className="text-fg-muted">{hint.line}</span>
          </button>
        ))}
        <button type="button" onClick={on.onSalary} className="flex h-9 shrink-0 items-center justify-between border-t border-line text-left text-small transition-quick hover:bg-hover">
          <span>Gehalt</span>
          <span className="text-fg-muted">{salary ? `${salary.months.length - salary.missing} Monate gelesen` : "keine Lohnabrechnung"} ›</span>
        </button>
        <button type="button" onClick={on.onHints} className="flex h-9 shrink-0 items-center justify-between border-t border-line text-left text-small transition-quick hover:bg-hover">
          <span>Spartipps</span>
          <span className="text-fg-muted">{hints.length} ›</span>
        </button>
      </div>
    </Block>
  );
}

function yearsBlock({ steps, year, groupNames }: View) {
  return (
    <Block name="years" area="years" title={`${steps.years.length} Jahre nebeneinander`}>
      <div className="grid min-h-0 flex-1 gap-3" style={{ gridTemplateColumns: `repeat(${steps.years.length}, minmax(0, 1fr))` }}>
        {steps.years.map((past) => {
          const named = monthsOf(yearMonths(past.year));
          return (
            <div key={past.year} className={cn("flex min-h-0 min-w-0 flex-col gap-1 rounded-control p-2", past.year === year && "shadow-[inset_0_0_0_1.5px_var(--fg)]")}>
              <span className="text-small font-semibold">{past.year}</span>
              <span className="text-small text-ok tabular-nums">{euros(past.income, true)}</span>
              <span className="text-small tabular-nums">{euros(past.spending)}</span>
              <Fill>{(height) => <StackedBars title={`Ausgaben ${past.year}`} legend={false} every={3} categories={groupNames} height={height - BESIDE_LINE_PX} columns={past.months.map((parts, month) => ({ label: named[month]?.short.slice(0, 1) ?? "", full: named[month]?.full ?? "", parts }))} />}</Fill>
            </div>
          );
        })}
      </div>
    </Block>
  );
}

function categoryYearsBlock({ steps, swatch }: View) {
  const years = steps.years.slice(0, SHOWN.yearsOfCategories);
  return (
    <Block name="categoryYears" area="categoryYears" title="Kategorien über die Jahre">
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className={TABLE_HEAD}>
          <span className="flex-1">Kategorie</span>
          {years.map((past) => (
            <span key={past.year} className="w-24 text-right">
              {past.year}
            </span>
          ))}
        </div>
        {steps.grid.map((cell, at) => (
          <div key={cell.id ?? "none"} className="flex h-8 items-center gap-3 border-t border-line text-small">
            <span aria-hidden className="size-[9px] shrink-0 rounded-[2px]" style={{ background: swatch(cell.id) }} />
            <span className="min-w-0 flex-1 truncate">{cell.name ?? "Ohne Kategorie"}</span>
            {years.map((past) => (
              <span key={past.year} className="w-24 text-right tabular-nums">
                {wholeEuros(past.categories[at] ?? 0)}
              </span>
            ))}
          </div>
        ))}
      </div>
    </Block>
  );
}

function historyBlock({ steps, history }: View) {
  const title = `Kontostand über ${steps.years.length} Jahre`;
  return (
    <Block name="history" area="history" title={title}>
      <Fill>
        {(height) => {
          const points = (history?.total ?? []).filter(isWeekEnd);
          return <AreaLine title={title} height={height - BESIDE_LINE_PX} points={points.map((point) => ({ label: point.day.slice(0, 4), full: formatIsoDay(point.day), cents: point.cents }))} every={everyNth(points.length, LABELS.years)} />;
        }}
      </Fill>
    </Block>
  );
}
