// The line of time of Start (#89, docs/entwurf-layout/Start*.dc.html): the balance of all accounts as a line of steps,
// booked up to the last statement with a soft area, expected after it dashed inside the band it may lie in (#172),
// today one marked column. From M on the band of the months, the weekends and the expected days shaded, and under the
// balance the lanes of payments and documents; from L on the spending of each day by category. What is expected is
// dashed and named "erwartet" for the eye and the screen reader alike: a payment in the window of days its run kept,
// a payslip that is due in the window around its salary. Every entry leads on, and the days are walked by the keyboard.
import { type KeyboardEvent, useEffect, useState } from "react";
import type { StartDaysRow } from "../bindings";
import { Axis, atLeast, axisTicks, cn, euros, rampColor, share, type Step, wholeEuros } from "../ui";
import { bandPath, placeRows, stepPath, windowWords } from "./line";

const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/** A day of the line: its booked balance up to the last statement, after it the expected one and its span. */
type Day = { day: string; balance: number | null; span: { low: number; high: number } | null; ahead: boolean; entries: Entry[]; spending: number[] };
/** An entry of a lane on its day `at`; an expected one may hold a window of days, `from` to `to`. */
type Entry = { key: string; lane: "payments" | "documents"; name: string; detail: string; tone: "in" | "out" | "waits" | "plain"; expected: boolean; at: number; from: number; to: number; open: () => void };

export type TimelineProps = {
  data: StartDaysRow;
  step: Step;
  width: number;
  height: number;
  onBooking: (booking: number) => void;
  onRecurring: () => void;
  /** A payslip that is due leads to the salary. */
  onAwaited: () => void;
  onDocument: (document: number, waiting: boolean) => void;
  onSpending: (day: string) => void;
  /** The entries of a day that find no row in their lane, more than one, folded into one mark (#95). */
  onMore: (lane: "payments" | "documents", day: string, expected: boolean) => void;
};

/** The least height of the chart of the balance: below it the steps of the line are no longer read. */
const CHART_LEAST = 120;
const lanesAt = (step: Step) => (atLeast(step, "M") ? (atLeast(step, "L") ? ["payments", "documents", "spending"] : ["payments", "documents"]) : []);
const laneHeightAt = (step: Step) => (atLeast(step, "L") ? 108 : 84);
/** What the figure takes beside the chart: the lanes with their gaps, the band of the months and the row of the days. */
const besideChart = (step: Step) => lanesAt(step).length * (laneHeightAt(step) + 8) + (atLeast(step, "M") ? 26 : 0) + 24;

/**
 * The least height of the line of time at `step` (#95): the chart at its least and all that stands beside it. Start
 * keeps this room for the line, so a long list beside it never presses the chart out of its box.
 */
export function timelineLeast(step: Step): number {
  return CHART_LEAST + besideChart(step);
}

function dayWords(iso: string): string {
  const [year, month, day] = iso.split("-").map(Number);
  return `${day}. ${MONTHS[(month ?? 1) - 1] ?? ""} ${year}`;
}

/** Days until `iso` from `today`, both ISO. */
export function daysBetween(today: string, iso: string): number {
  return Math.round((Date.parse(`${iso}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / 86_400_000);
}

export function Timeline({ data, step, width, height, onBooking, onRecurring, onAwaited, onDocument, onSpending, onMore }: TimelineProps) {
  const wide = atLeast(step, "M");
  const large = atLeast(step, "L");
  const today = data.booked.length - 1;
  const first = data.booked[0]?.day ?? data.today;
  const expectedOn = new Map(data.expected.map((day) => [day.day, day]));
  const count = data.booked.length + data.expected.filter((day) => day.day > data.today).length;
  /** The place of a day on the line, held inside it: a window may begin before the line or end after it. */
  const placeOf = (iso: string) => Math.max(0, Math.min(count - 1, daysBetween(first, iso)));
  const paymentsOf = (day: string, at: number): Entry[] =>
    (expectedOn.get(day)?.payments ?? []).map((one, n) => ({
      key: `e${day}${one.party}-${n}`,
      lane: "payments",
      name: one.name,
      detail: `${one.about ? "etwa " : ""}${one.text}, ${one.exact ? `am ${windowWords(day, day)}` : windowWords(one.earliest, one.latest)}`,
      tone: one.incoming ? "in" : "out",
      expected: true,
      at,
      from: one.exact ? at : placeOf(one.earliest),
      to: one.exact ? at : placeOf(one.latest),
      open: onRecurring,
    }));
  const days: Day[] = [
    ...data.booked.map((day, at) => {
      const expected = day.day > data.knownUntil ? expectedOn.get(day.day) : undefined;
      return {
        day: day.day,
        balance: expected ? expected.expectedBalance : (day.balance ?? null),
        span: expected ? { low: expected.low, high: expected.high } : null,
        ahead: false,
        spending: day.spending,
        entries: [
          ...day.booked.map((one): Entry => ({ key: `b${one.booking}`, lane: "payments", name: one.name, detail: one.text, tone: one.cents > 0 ? "in" : "out", expected: false, at, from: at, to: at, open: () => onBooking(one.booking) })),
          ...day.documents.map((one): Entry => ({ key: `d${one.document}`, lane: "documents", name: one.name, detail: one.line, tone: one.state === "waiting" ? "waits" : "plain", expected: false, at, from: at, to: at, open: () => onDocument(one.document, one.state === "waiting") })),
          ...paymentsOf(day.day, at),
        ],
      };
    }),
    ...data.expected
      .filter((day) => day.day > data.today)
      .map((day, n) => ({ day: day.day, balance: day.expectedBalance, span: { low: day.low, high: day.high }, ahead: true, spending: [], entries: paymentsOf(day.day, today + 1 + n) })),
  ];
  // The payslips that are due stand on the first day of their window and reach to its last.
  for (const [n, one] of data.awaited.entries()) {
    const from = placeOf(one.earliest);
    days[from]?.entries.push({ key: `a${n}`, lane: "documents", name: one.name, detail: windowWords(one.earliest, one.latest), tone: "plain", expected: true, at: from, from, to: placeOf(one.latest), open: onAwaited });
  }
  const dayWidth = width / Math.max(1, count);
  /** The last day the statements reach, as a place on the line; before its first day when they end earlier. */
  const known = Math.min(today, daysBetween(first, data.knownUntil));
  const axis = axisTicks(days.flatMap((day) => (day.balance === null ? [] : [day.balance, ...(day.span ? [day.span.low, day.span.high] : [])])), wide ? 4 : 2);
  const ahead = days.filter((day) => day.ahead && day.balance !== null);
  const lowest = ahead.reduce<Day | null>((low, day) => (low === null || (day.balance ?? 0) < (low.balance ?? 0) ? day : low), null);
  const lanes = lanesAt(step);
  const laneHeight = laneHeightAt(step);
  const chartHeight = Math.max(CHART_LEAST, height - besideChart(step));
  const [focus, setFocus] = useState(today);
  // A narrower window has fewer days (#141): a focus beyond them took the line out of the reach of the keyboard.
  useEffect(() => {
    setFocus(today);
  }, [today, days.length]);

  // The line of steps: a balance holds for its day and changes at the next. Booked up to the last statement, expected
  // from that day on, so the two meet, and the band of the span around what is expected.
  const y = (cents: number) => 100 - share(cents, axis) * 100;
  const heights = days.map((day) => (day.balance === null ? null : y(day.balance)));
  const booked = stepPath(heights, 0, known);
  const expected = stepPath(heights, Math.max(0, known), count - 1);
  const band = bandPath(
    days.map((day) => (day.span ? y(day.span.high) : null)),
    days.map((day) => (day.span ? y(day.span.low) : null)),
  );
  const firstBalance = days.findIndex((day) => day.balance !== null);
  const area = booked && firstBalance >= 0 && firstBalance <= known ? `${booked} L${known + 1},100 L${firstBalance},100 Z` : "";
  const todayBalance = days[today]?.balance ?? null;
  const todayWords = todayBalance === null ? null : known < today ? `heute etwa ${wholeEuros(todayBalance)}` : `heute ${data.balanceText ?? euros(todayBalance)}`;
  const spanWords = (day: Day) => (day.span && day.span.low < day.span.high ? `etwa ${wholeEuros(day.span.low)} bis ${wholeEuros(day.span.high)}` : `erwartet ${euros(day.balance ?? 0)}`);

  const sentence = `Kontostand vom ${dayWords(days[0]?.day ?? data.today)} bis ${dayWords(days.at(-1)?.day ?? data.today)}: ${todayWords ?? "heute unbekannt"}${lowest ? `, am niedrigsten ${spanWords(lowest)} am ${dayWords(lowest.day)}` : ""}.`;
  const daySentence = (day: Day) =>
    [
      `${dayWords(day.day)}${day.span ? ", erwartet" : ""}`,
      day.balance === null ? "kein Kontostand" : day.span ? `Kontostand ${spanWords(day)}` : `Kontostand ${euros(day.balance)}`,
      ...day.entries.map((entry) => `${entry.name} ${entry.detail}${entry.expected ? " erwartet" : ""}`),
    ].join(", ");
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const delta = ({ ArrowRight: 1, ArrowLeft: -1 } as Record<string, number>)[event.key];
    const next = event.key === "Home" ? 0 : event.key === "End" ? count - 1 : delta === undefined ? null : focus + delta;
    if (next === null) return;
    event.preventDefault();
    const at = Math.max(0, Math.min(count - 1, next));
    setFocus(at);
    (event.currentTarget.querySelectorAll<HTMLElement>("[data-part]")[at] ?? null)?.focus();
  };
  const left = (at: number) => `${(at / count) * 100}%`;
  const dayW = `${100 / count}%`;
  const weekend = (iso: string) => [0, 6].includes(new Date(`${iso}T00:00:00Z`).getUTCDay());
  const months = wide ? days.flatMap((day, at) => (at === 0 || day.day.endsWith("-01") ? [{ at, label: `${MONTHS[Number(day.day.slice(5, 7)) - 1]} ${day.day.slice(0, 4)}` }] : [])) : [];

  const lane = (name: "payments" | "documents") => {
    const entries = days.flatMap((day) => day.entries.filter((entry) => entry.lane === name).map((entry) => ({ entry, at: entry.at })));
    // A box is as wide as its words need, at most six days, and never narrower than its window.
    const wordsWide = (entry: Entry) => Math.min(6, Math.max(1, Math.ceil(((large ? Math.max(entry.name.length, entry.detail.length) : entry.name.length) * 6.6 + 14) / dayWidth)));
    const span = (entry: Entry) => Math.max(wordsWide(entry), entry.to - entry.from + 1);
    const rows = Math.max(1, Math.floor(laneHeight / (large ? 40 : 26)));
    // A box near the end of the line ends with it.
    const fits = (entry: Entry) => Math.max(1, Math.min(span(entry), count - entry.from));
    const placed = placeRows(entries.map(({ entry }) => ({ day: entry.from, span: fits(entry) })), rows);
    // The entries of a day without a row: one is its own mark, more are one mark together, so a crowded day does not
    // pile its marks on one spot (#95).
    const leftOver = new Map<number, number>();
    entries.forEach(({ at }, index) => {
      if (placed[index] === null || placed[index] === undefined) leftOver.set(at, (leftOver.get(at) ?? 0) + 1);
    });
    const folded = new Set<number>();
    return (
      <div data-lane={name} role="group" aria-label={name === "payments" ? "Zahlungen" : "Dokumente"} className="relative" style={{ height: laneHeight }}>
        {entries.map(({ entry, at }, index) => {
          const row = placed[index];
          const words = `${entry.name}, ${entry.detail}${entry.expected ? ", erwartet" : ""}`;
          const dot = entry.tone === "in" ? "bg-ok" : entry.tone === "waits" ? "bg-warn" : null;
          const more = leftOver.get(at) ?? 0;
          if ((row === null || row === undefined) && more > 1) {
            if (folded.has(at)) return null;
            folded.add(at);
            const day = days[at];
            const together = `${more} weitere ${name === "payments" ? "Zahlungen" : "Dokumente"} am ${dayWords(day?.day ?? data.today)}`;
            return <button key={`more${at}`} type="button" data-entry aria-label={together} title={together} onClick={() => onMore(name, day?.day ?? data.today, day?.ahead ?? false)} className="absolute bottom-0 size-2 -translate-x-1/2 rounded-full bg-cat-3" style={{ left: `calc(${left(at)} + ${dayWidth / 2}px)` }} />;
          }
          if (row === null || row === undefined) {
            // No row free: a mark that says its text on hover and to a screen reader.
            return <button key={entry.key} type="button" data-entry aria-label={words} title={words} onClick={entry.open} className="absolute bottom-0 size-2 -translate-x-1/2 rounded-full bg-cat-3" style={{ left: `calc(${left(at)} + ${dayWidth / 2}px)` }} />;
          }
          return (
            <button
              key={entry.key}
              type="button"
              data-entry
              aria-label={words}
              title={words}
              onClick={entry.open}
              data-window={entry.to > entry.from ? entry.to - entry.from + 1 : undefined}
              className={cn("absolute flex min-w-0 flex-col justify-center overflow-hidden rounded-[6px] bg-surface px-1.5 text-left text-[11px] leading-[14px] transition-quick hover:bg-hover", entry.expected ? "border border-dashed border-line-strong" : "shadow-[inset_0_0_0_1px_var(--line)]")}
              style={{ left: `calc(${left(entry.from)} + 1px)`, width: fits(entry) * dayWidth - 3, top: row * (large ? 40 : 26), height: large ? 36 : 22 }}
            >
              {/* The days of the window, tinted: the box may be wider for its words. */}
              {entry.to > entry.from && <span aria-hidden className="absolute inset-y-0 left-0 bg-selected" style={{ width: (entry.to - entry.from + 1) * dayWidth - 3 }} />}
              <span className="relative flex min-w-0 items-center gap-1">
                {dot && <span aria-hidden className={cn("size-1.5 shrink-0 rounded-full", dot)} />}
                <span className="truncate">{entry.name}</span>
              </span>
              {large && <span className="relative truncate text-fg-muted tabular-nums">{entry.detail}</span>}
            </button>
          );
        })}
      </div>
    );
  };

  const spendingTop = Math.max(1, ...days.map((day) => day.spending.reduce((sum, cents) => sum + cents, 0)));
  return (
    <figure data-chart="timeline" data-days-back={today} data-days-ahead={count - 1 - today} aria-label={sentence} className="m-0 flex min-w-0 flex-col gap-2">
      {wide && (
        <div aria-hidden className="relative h-5 text-small text-fg-muted" style={{ marginLeft: 64 }}>
          {months.map((month) => (
            <span key={month.at} className="absolute truncate border-l border-line pl-1.5" style={{ left: left(month.at) }}>
              {month.label}
            </span>
          ))}
        </div>
      )}
      <div className="pt-2" style={{ height: chartHeight }}>
        <Axis axis={axis}>
          {/* The weekends and the expected days shaded from M on, today marked at every step. */}
          {days.map((day, at) =>
            at === today || (wide && (weekend(day.day) || at > known)) ? (
              <span key={day.day} aria-hidden className={cn("absolute inset-y-0", at === today ? "bg-selected" : "bg-hover")} style={{ left: left(at), width: dayW }} />
            ) : null,
          )}
          <svg aria-hidden viewBox={`0 0 ${count} 100`} preserveAspectRatio="none" className="absolute inset-0 size-full overflow-visible">
            {area && <path d={area} fill="var(--cat-1)" fillOpacity={0.07} />}
            {band && <path data-band d={band} fill="var(--cat-3)" fillOpacity={0.16} />}
            {booked && <path d={booked} fill="none" stroke="var(--cat-1)" strokeWidth={1.75} vectorEffect="non-scaling-stroke" />}
            {expected && <path d={expected} fill="none" stroke="var(--cat-3)" strokeWidth={1.5} strokeDasharray="5 4" vectorEffect="non-scaling-stroke" />}
          </svg>
          {todayBalance !== null && todayWords && <Mark at={today} count={count} y={y(todayBalance)} label={todayWords} strong={known >= today} />}
          {lowest && lowest.balance !== null && <Mark at={days.indexOf(lowest)} count={count} y={y(lowest.balance)} label={spanWords(lowest)} />}
          {/* The days, one stop for the keyboard, each saying its sentence. */}
          <div className="absolute inset-0 flex" onKeyDown={onKeyDown}>
            {days.map((day, at) => (
              <button key={day.day} type="button" data-part aria-label={daySentence(day)} tabIndex={at === focus ? 0 : -1} onFocus={() => setFocus(at)} className="h-full min-w-0 flex-1 rounded-[3px] outline-offset-0" />
            ))}
          </div>
        </Axis>
      </div>
      <div className="flex flex-col gap-2" style={{ marginLeft: 64 }}>
        {lanes.includes("payments") && lane("payments")}
        {lanes.includes("documents") && lane("documents")}
        {lanes.includes("spending") && (
          <div data-lane="spending" role="group" aria-label="Ausgaben je Tag" className="relative flex items-end" style={{ height: laneHeight }}>
            {days.map((day) => {
              const total = day.spending.reduce((sum, cents) => sum + cents, 0);
              return (
                <button key={day.day} type="button" disabled={total <= 0} aria-label={`${dayWords(day.day)}: Ausgaben ${euros(total)}`} title={`${dayWords(day.day)}: ${euros(total)}`} onClick={() => onSpending(day.day)} className="relative flex h-full min-w-0 flex-1 flex-col-reverse items-center">
                  {day.spending.map((cents, group) =>
                    cents > 0 ? <span key={group} className="w-[60%] max-w-3 shrink-0 first:rounded-b-[1px] last:rounded-t-[2px]" style={{ height: `${(cents / spendingTop) * 100}%`, background: rampColor(group) }} /> : null,
                  )}
                </button>
              );
            })}
          </div>
        )}
        <div aria-hidden className="flex text-[11px] leading-[14px] text-fg-muted tabular-nums">
          {days.map((day, at) => (
            <span key={day.day} className={cn("min-w-0 flex-1 text-center", at === today && "font-semibold text-fg")}>
              {at === today ? "heute" : at % Math.max(1, Math.ceil(count / (wide ? 16 : 6))) === 0 ? day.day.slice(8, 10) : ""}
            </span>
          ))}
        </div>
      </div>
    </figure>
  );
}

/** A mark on the line with its label: the balance of today, the lowest expected one. */
function Mark({ at, count, y, label, strong = false }: { at: number; count: number; y: number; label: string; strong?: boolean }) {
  // Near an end of the line the label stands inward, so it never runs out of the window.
  const shift = at < count * 0.15 ? "translate-x-0" : at > count * 0.75 ? "-translate-x-full" : "-translate-x-1/2";
  return (
    <span aria-hidden data-mark className="pointer-events-none absolute" style={{ left: `${((at + 0.5) / count) * 100}%`, top: `${y}%` }}>
      <span className={cn("absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-surface", strong ? "bg-cat-1" : "bg-cat-3")} />
      <span className={cn("absolute -translate-y-[calc(100%+8px)] rounded-[4px] bg-surface px-1 text-[11px] whitespace-nowrap tabular-nums", shift)}>{label}</span>
    </span>
  );
}
