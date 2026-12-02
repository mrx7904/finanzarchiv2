// "Auswertungen" in four steps (#86, docs/entwurf-layout/Ausw*.dc.html): S shows a year at a glance, M adds a fifth
// figure, the courses, the table "Wofür" and the salary, L the weeks, category by month, the bridge from balance to
// balance, the largest payees and the balance day by day, XL five years side by side. Since #112 all of it is of the
// chosen months, a year or a period, and compares with the period before (`period.ts`). Every step shows what the one
// below shows (knowledge/decision-views.md, "The four steps of a view"). Every figure comes from the core and leads to
// the bookings it sums, with the arrow back. Drawn with the pieces of #84 only.
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import type {
  BalanceDaysRow,
  HintRow,
  RecurringRow_Serialize as RecurringRow,
  PeriodRow_Serialize as PeriodRow,
  SalaryPeriodRow_Serialize as SalaryPeriodRow,
  StepsRow_Serialize as StepsRow,
} from "../bindings";
import type { BookingJump } from "../navigation";
import { AreaLine, Bridge, Button, CategoryGrid, ChangeMark, Course, FigureBand, MonthDots, PairedBars, StackedBars, atLeast, cn, euros, rampColor, type Change, type KeyFigure, type MonthState, type Step, wholeEuros } from "../ui";
import { salaryMonthLabel } from "./derive";
import { NO_ADVICE } from "./Pages";
import { type Months, monthsOf, periodWords, wholeYear } from "./period";

const MONTHS = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
const MONTH_NAMES = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

export type OverviewData = {
  /** The chosen months: a year or a period (#112). */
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

/** The change from the period before as a mark: up is better for income, worse for spending. */
function change(now: number, before: number, upIsGood: boolean): Change | undefined {
  if (before === 0) return undefined;
  const percent = Math.round(((now - before) / Math.abs(before)) * 1000) / 10;
  const text = `${percent > 0 ? "+" : ""}${percent.toLocaleString("de-DE")} %`;
  return { text, tone: percent === 0 ? "same" : percent > 0 === upIsGood ? "better" : "worse" };
}

function day(iso: string): string {
  return iso.split("-").reverse().join(".");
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
      {height > 60 ? children(height) : null}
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

/** The places of the blocks at each step, as in the drafts. */
const LAYOUT: Record<Step, { columns: string; rows: string; areas: string[] }> = {
  S: { columns: "minmax(0,1fr) minmax(0,1fr) minmax(0,1fr)", rows: "auto minmax(0,1.15fr) minmax(0,1fr)", areas: ["figures figures figures", "months months wofuer", "balance recurring notable"] },
  M: { columns: "repeat(4, minmax(0,1fr))", rows: "auto minmax(0,1.2fr) minmax(0,1fr)", areas: ["figures figures figures figures", "months months wofuer wofuer", "balance salary recurring notable"] },
  L: { columns: "repeat(4, minmax(0,1fr))", rows: "auto repeat(3, minmax(0,1fr))", areas: ["figures figures figures figures", "weeks weeks grid grid", "bridge bridge wofuer payees", "balance salary recurring notable"] },
  XL: { columns: "repeat(6, minmax(0,1fr))", rows: "auto repeat(3, minmax(0,1fr))", areas: ["figures figures figures figures figures figures", "weeks weeks grid grid years years", "bridge bridge wofuer payees categoryYears categoryYears", "balance history salary recurring notable notable"] },
};

export function Overview({ data, step, ...on }: { data: OverviewData; step: Step } & Handlers) {
  const { steps, row, salary, recurring, hints, days } = data;
  const words = periodWords(data.months);
  const year = wholeYear(data.months);
  const to = steps.figures.to;
  /** Every month of the period, and those up to its end, which a running period has not reached. */
  const allMonths = monthsOf(data.months);
  const shownMonths = allMonths.filter((month) => month.first <= to);
  const last = shownMonths.length - 1;
  const until = (iso: string) => iso <= to;
  const yearRange = { from: steps.first, to };
  const shortOf = (key: string) => allMonths.find((month) => month.key === key)?.short ?? MONTHS[Number(key.slice(5, 7)) - 1] ?? key;
  const spending = steps.figures.spending.now;
  const ownGroups = steps.groups.filter((group) => !group.rest).flatMap((group) => (group.id === null ? [] : [group.id]));
  const groupNames = steps.groups.map((group) => group.name);
  /** The bookings of a group of a chart between two days: one category, or every other one as "Übrige". */
  const openGroup = (group: number, from: string, toDay: string, words: string) => {
    const chosen = steps.groups[group];
    if (!chosen) return;
    on.onBookings({ from, to: toDay, direction: "out", label: `${chosen.name} ${words}`, ...(chosen.rest ? { exceptCategories: ownGroups } : { category: chosen.id ?? undefined }) });
  };
  const openCategory = (id: number | null, name: string, from: string, toDay: string, words: string) =>
    on.onBookings({ from, to: toDay, direction: "out", label: `${name} ${words}`, ...(id === null ? { withoutCategory: true } : { category: id }) });
  const monthBounds = (month: number) => ({ first: shownMonths[month]?.first ?? yearRange.from, end: shownMonths[month]?.end ?? to });
  /** A label under every month up to twelve, else under every n-th. */
  const everyMonth = Math.max(1, Math.ceil(shownMonths.length / 12));

  // The band of key figures: four at S, the fixed costs from M, the spending without a document from L.
  const months = shownMonths.map((_, at) => at);
  const monthNames = shownMonths.map((month) => month.full);
  const monthEnds = days ? months.map((month) => days.total.filter((point) => point.day <= monthBounds(month).end).at(-1)?.cents ?? 0) : [];
  const f = steps.figures;
  const figures: (KeyFigure & { open?: () => void })[] = [
    { label: "Einnahmen", value: euros(f.income.now, true), change: change(f.income.now, f.income.before, true), note: words.compared, course: months.map((at) => row.income[at]?.cents ?? 0), courseLabels: monthNames, open: () => on.onBookings({ ...yearRange, direction: "in", label: `Einnahmen ${words.title}` }) },
    { label: "Ausgaben", value: euros(f.spending.now), change: change(f.spending.now, f.spending.before, false), note: words.compared, course: months.map((at) => row.spending[at]?.cents ?? 0), courseLabels: monthNames, open: () => on.onBookings({ ...yearRange, direction: "out", label: `Ausgaben ${words.title}` }) },
    { label: "Übrig", value: euros(f.left.now, true), change: change(f.left.now, f.left.before, true), note: words.compared },
    { label: "Kontostand", value: euros(f.balance.now), change: change(f.balance.now, f.balance.before, true), note: `am ${day(to)}`, course: monthEnds, courseLabels: monthNames },
    ...(atLeast(step, "M") ? [{ label: "Fixkosten", value: euros(f.fixed.now), change: change(f.fixed.now, f.fixed.before, false), note: "wiederkehrend", open: on.onRecurring }] : []),
    ...(atLeast(step, "L") ? [{ label: "Ohne Beleg", value: euros(f.withoutDocument.now), change: change(f.withoutDocument.now, f.withoutDocument.before, false), note: words.compared }] : []),
  ];

  // "Wofür": every category of spending, its swatch the gray of its group.
  const swatch = (id: number | null) => {
    const at = steps.groups.findIndex((group) => !group.rest && group.id !== null && group.id === id);
    return rampColor(at >= 0 ? at : steps.groups.length - 1);
  };
  const categories = steps.grid
    .map((cell) => {
      const part = row.categories.find((one) => !one.income && one.id === cell.id);
      return { id: cell.id, name: cell.name ?? "Ohne Kategorie", cents: part?.sum.cents ?? 0, count: part?.sum.count ?? 0, before: cell.before, months: cell.months.slice(0, last + 1) };
    })
    .filter((one) => one.cents !== 0 || one.before !== 0);
  const share = f.spending.now > 0 ? Math.round((f.fixed.now / f.spending.now) * 100) : null;

  const running = recurring.filter((one) => !one.incoming && !one.ended).sort((a, b) => Math.abs(b.perYearCents) - Math.abs(a.perYearCents));
  const shownRecurring = atLeast(step, "M") ? running : running.slice(0, 5);
  /** The months of a row of a recurring payment: those of the period, of a longer one its last twelve. */
  const dotMonths = allMonths.slice(-12);
  const statesOf = (payment: RecurringRow) =>
    dotMonths.map((month): { label: string; state: MonthState; cents: number | null; booking: number | null } => {
      const paid = payment.history.filter((point) => point.day.startsWith(month.key));
      const previous = payment.history.filter((point) => point.day < month.key).at(-1);
      const first = paid[0];
      if (first) return { label: month.full, state: previous && previous.cents !== first.cents ? "changed" : "paid", cents: Math.abs(first.cents), booking: first.booking };
      const due = payment.next !== null && payment.next.slice(0, 7) === month.key;
      return { label: month.full, state: month.first > to || due ? "open" : "none", cents: null, booking: null };
    });

  const layout = LAYOUT[step];
  const weekly = days ? days.total.filter((point, at, all) => until(point.day) && (new Date(`${point.day}T00:00:00Z`).getUTCDay() === 0 || at === all.length - 1)) : [];
  const daily = days ? days.total.filter((point) => until(point.day)) : [];
  const shownWeeks = steps.weeks.filter((week) => week.from <= to);
  const payees = row.parties.filter((part) => !part.income && part.id !== null).slice(0, atLeast(step, "XL") ? 12 : 8);
  const payers = row.parties.filter((part) => part.income && part.id !== null).slice(0, 4);
  const shownHints = atLeast(step, "L") ? hints : hints.slice(0, 3);

  return (
    <div data-steps className={cn("grid min-h-0 flex-1 px-6 pt-4 pb-6", atLeast(step, "M") ? "gap-5" : "gap-3.5")} style={{ gridTemplateColumns: layout.columns, gridTemplateRows: layout.rows, gridTemplateAreas: layout.areas.map((line) => `"${line}"`).join(" ") }}>
      <section data-block="figures" aria-label="Kennzahlen" style={{ gridArea: "figures" }} className="min-w-0 overflow-hidden rounded-panel bg-surface shadow-panel">
        <FigureBand step={step} figures={figures.map((figure) => ({ ...figure, inert: !figure.open }))} onChoose={(at) => figures[at]?.open?.()} />
      </section>

      {atLeast(step, "L") ? (
        <Block name="weeks" area="weeks" title="Ausgaben je Woche, nach Kategorie" figure={`bis ${day(to)}`}>
          <Fill>
            {(height) => (
              <StackedBars
                title={`Ausgaben je Woche ${words.title}`}
                categories={groupNames}
                height={height - 52}
                every={4}
                columns={shownWeeks.map((week) => ({ label: day(week.from).slice(0, 6), full: `${day(week.from)} bis ${day(week.to)}`, parts: week.parts, income: week.income }))}
                onChoosePart={(at, part) => {
                  const week = shownWeeks[at];
                  if (week) openGroup(part, week.from, week.to, `${day(week.from)} bis ${day(week.to)}`);
                }}
              />
            )}
          </Fill>
        </Block>
      ) : (
        <Block name="months" area="months" title="Ausgaben je Monat, nach Kategorie" figure={`bis ${day(to)}`}>
          <Fill>
            {(height) => (
              <StackedBars
                title={`Ausgaben je Monat ${words.title}`}
                categories={groupNames}
                height={height - 52}
                every={everyMonth}
                columns={shownMonths.map((month, at) => ({ label: month.short, full: month.full, parts: steps.months[at] ?? [], income: steps.monthIncome[at] ?? 0 }))}
                onChoosePart={(month, part) => {
                  const { first, end } = monthBounds(month);
                  openGroup(part, first, end, shownMonths[month]?.full ?? words.title);
                }}
              />
            )}
          </Fill>
        </Block>
      )}

      <Block name="wofuer" area="wofuer" title="Wofür" figure={`${categories.length} Kategorien · ${euros(spending)}`}>
        <div className="@container flex min-h-0 flex-1 flex-col overflow-y-auto">
          {atLeast(step, "M") && (
            <div className="flex items-center gap-3 pb-1.5 text-small text-fg-muted">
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
              <button key={one.id ?? "none"} type="button" onClick={() => openCategory(one.id, one.name, yearRange.from, yearRange.to, words.title)} className="flex h-8 shrink-0 items-center gap-3 border-t border-line text-left text-small transition-quick hover:bg-hover">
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

      {atLeast(step, "L") && (
        <Block name="grid" area="grid" title="Kategorie mal Monat" figure="in Euro">
          <div className="min-h-0 flex-1 overflow-y-auto">
            <CategoryGrid
              title={`Ausgaben ${words.title}, Kategorie mal Monat`}
              columns={shownMonths.map((month) => month.short)}
              rows={steps.grid.map((cell) => ({ name: cell.name ?? "Ohne Kategorie", values: cell.months.slice(0, last + 1) }))}
              onChoose={(rowAt, month) => {
                const cell = steps.grid[rowAt];
                const { first, end } = monthBounds(month);
                if (cell) openCategory(cell.id, cell.name ?? "Ohne Kategorie", first, end, shownMonths[month]?.full ?? words.title);
              }}
            />
          </div>
        </Block>
      )}

      {atLeast(step, "L") && (
        <Block name="bridge" area="bridge" title="Vom Kontostand zum Kontostand" figure={`${day(steps.bridge.startDay)} bis ${day(steps.bridge.endDay)}`}>
          <Fill>
            {(height) => (
              <Bridge
                title={`Vom Kontostand zum Kontostand ${words.title}`}
                height={height - 34}
                start={{ label: day(steps.bridge.startDay), cents: steps.bridge.start }}
                steps={steps.bridge.steps.map((one) => ({ name: one.name, cents: one.cents }))}
                end={{ label: day(steps.bridge.endDay), cents: steps.bridge.end }}
                onChoose={(at) => {
                  const one = steps.bridge.steps[at];
                  if (!one) return;
                  if (one.kind === "income") on.onBookings({ ...yearRange, direction: "in", label: `Einnahmen ${words.title}` });
                  else if (one.kind === "moves") on.onBookings({ ...yearRange, direction: "moves", label: `Umbuchungen ${words.title}` });
                  else if (one.kind === "spending") openCategory(one.category, one.name, yearRange.from, yearRange.to, words.title);
                }}
              />
            )}
          </Fill>
        </Block>
      )}

      {atLeast(step, "L") && (
        <Block name="payees" area="payees" title="Größte Empfänger" figure={`${payees.length} von ${row.parties.filter((part) => !part.income).length}`}>
          <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
            {[
              { title: null, parts: payees, direction: "out" as const },
              { title: "Einnahmen von", parts: payers, direction: "in" as const },
            ].map((side) => (
              <div key={side.direction} className="flex flex-col">
                {side.title && side.parts.length > 0 && <h3 className="pt-3 pb-1 text-small font-medium text-fg-muted">{side.title}</h3>}
                {side.parts.map((part) => (
                  <button key={part.id} type="button" onClick={() => on.onBookings({ ...yearRange, party: part.id ?? 0, direction: side.direction, label: `${part.name} ${words.title}` })} className="flex h-8 shrink-0 items-center gap-3 border-t border-line text-left text-small transition-quick hover:bg-hover">
                    <span className="min-w-0 flex-1 truncate">{part.name}</span>
                    <span className="w-16 text-right text-fg-muted tabular-nums">{part.sum.count} ×</span>
                    <span className="w-24 text-right font-medium tabular-nums">{side.direction === "in" ? euros(part.sum.cents, true) : euros(part.sum.cents)}</span>
                  </button>
                ))}
              </div>
            ))}
          </div>
        </Block>
      )}

      <Block name="balance" area="balance" title={atLeast(step, "L") ? "Kontostand, Tag für Tag" : "Kontostand, Woche für Woche"} figure={euros(f.balance.now)}>
        <Fill>
          {(height) =>
            atLeast(step, "L") ? (
              <div className="flex h-full flex-col gap-2">
                <AreaLine title={`Kontostand ${words.title} Tag für Tag`} height={height - 60} points={daily.map((point) => ({ label: day(point.day).slice(0, 6), full: day(point.day), cents: point.cents }))} every={Math.max(1, Math.ceil(daily.length / 8))} />
                <div className="flex flex-wrap gap-x-4 text-small text-fg-muted tabular-nums">
                  {days?.accounts.map((account) => (
                    <span key={account.id}>
                      {account.name} {euros(account.days.filter((point) => until(point.day)).at(-1)?.cents ?? 0)}
                    </span>
                  ))}
                </div>
              </div>
            ) : (
              <AreaLine title={`Kontostand ${words.title} Woche für Woche`} height={height - 30} points={weekly.map((point) => ({ label: day(point.day).slice(0, 6), full: day(point.day), cents: point.cents }))} every={atLeast(step, "M") ? Math.max(1, Math.ceil(weekly.length / 8)) : weekly.length} />
            )
          }
        </Fill>
      </Block>

      {atLeast(step, "M") && (
        <Block name="salary" area="salary" title="Gehalt" action={{ label: "Alle Beträge", onSelect: on.onSalary }} figure={salary && salary.missing > 0 ? `${salary.missing} ${salary.missing === 1 ? "Monat fehlt" : "Monate fehlen"}` : undefined}>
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
                    height={height - 52}
                    columns={salary.months.map((month) => ({ label: shortOf(month.month), full: salaryMonthLabel(month.month), parts: fields.map((one) => amount(month, one.field)) }))}
                    onChoose={() => on.onSalary()}
                  />
                );
              }
              return (
                <PairedBars
                  title={`Gehalt ${words.title}`}
                  names={["Brutto", "Netto"]}
                  height={height - 52}
                  columns={salary.months.map((month) => ({ label: shortOf(month.month), full: salaryMonthLabel(month.month), a: amount(month, "brutto"), b: amount(month, "netto") }))}
                  onChoose={() => on.onSalary()}
                />
              );
            }}
          </Fill>
        </Block>
      )}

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
            const states = statesOf(payment);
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

      {atLeast(step, "XL") && (
        <Block name="years" area="years" title={`${steps.years.length} Jahre nebeneinander`}>
          <div className="grid min-h-0 flex-1 gap-3" style={{ gridTemplateColumns: `repeat(${steps.years.length}, minmax(0, 1fr))` }}>
            {steps.years.map((past) => (
              <div key={past.year} className={cn("flex min-h-0 min-w-0 flex-col gap-1 rounded-control p-2", past.year === year && "shadow-[inset_0_0_0_1.5px_var(--fg)]")}>
                <span className="text-small font-semibold">{past.year}</span>
                <span className="text-small text-ok tabular-nums">{euros(past.income, true)}</span>
                <span className="text-small tabular-nums">{euros(past.spending)}</span>
                <Fill>{(height) => <StackedBars title={`Ausgaben ${past.year}`} legend={false} every={3} categories={groupNames} height={height - 30} columns={past.months.map((parts, month) => ({ label: MONTHS[month]?.slice(0, 1) ?? "", full: `${MONTH_NAMES[month]} ${past.year}`, parts }))} />}</Fill>
              </div>
            ))}
          </div>
        </Block>
      )}

      {atLeast(step, "XL") && (
        <Block name="categoryYears" area="categoryYears" title="Kategorien über die Jahre">
          <div className="min-h-0 flex-1 overflow-y-auto">
            <div className="flex items-center gap-3 pb-1.5 text-small text-fg-muted">
              <span className="flex-1">Kategorie</span>
              {steps.years.slice(0, 4).map((past) => (
                <span key={past.year} className="w-24 text-right">
                  {past.year}
                </span>
              ))}
            </div>
            {steps.grid.map((cell, at) => (
              <div key={cell.id ?? "none"} className="flex h-8 items-center gap-3 border-t border-line text-small">
                <span aria-hidden className="size-[9px] shrink-0 rounded-[2px]" style={{ background: swatch(cell.id) }} />
                <span className="min-w-0 flex-1 truncate">{cell.name ?? "Ohne Kategorie"}</span>
                {steps.years.slice(0, 4).map((past) => (
                  <span key={past.year} className="w-24 text-right tabular-nums">
                    {wholeEuros(past.categories[at] ?? 0)}
                  </span>
                ))}
              </div>
            ))}
          </div>
        </Block>
      )}

      {atLeast(step, "XL") && (
        <Block name="history" area="history" title={`Kontostand über ${steps.years.length} Jahre`}>
          <Fill>
            {(height) => {
              const points = (data.history?.total ?? []).filter((point, at, all) => new Date(`${point.day}T00:00:00Z`).getUTCDay() === 0 || at === all.length - 1);
              return <AreaLine title={`Kontostand über ${steps.years.length} Jahre`} height={height - 30} points={points.map((point) => ({ label: point.day.slice(0, 4), full: day(point.day), cents: point.cents }))} every={Math.max(1, Math.ceil(points.length / 5))} />;
            }}
          </Fill>
        </Block>
      )}
    </div>
  );
}
