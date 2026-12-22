// The line of time of Start (knowledge/decision-views.md, "Start in four steps" and "Start expects in spans"): the
// balance of all accounts as a line of steps, booked up to the last statement with a soft area, expected after it
// dashed inside the band it may lie in, today one marked column. From M on the band of the months, the weekends and the
// expected days shaded, and under the balance the lanes of payments and documents; from L on the spending of each day by
// category. What is expected is dashed and named "erwartet" for the eye and the screen reader alike: a payment in the
// window of days its run kept, a payslip that is due in the window around its salary. Every entry leads on, and the
// days are walked by the keyboard.
import { type KeyboardEvent, type PointerEvent, useEffect, useState } from "react";
import type { StartDaysRow } from "../bindings";
import { MONTH_NAMES } from "../money/describe";
import { Axis, DrawnLine, RollingFigure, atLeast, axisTicks, cn, euros, rampColor, share, type Step, wholeEuros } from "../ui";
import { bandPath, placeRows, stepPath, windowWords } from "./line";

/** A day of the line: its booked balance up to the last statement, after it the expected one and its span. */
type Day = { day: string; balance: number | null; span: { low: number; high: number } | null; ahead: boolean; entries: Entry[]; spending: number[] };
type LaneName = "payments" | "documents";
/** An entry of a lane on its day `at`; an expected one may hold a window of days, `from` to `to`. */
type Entry = { key: string; lane: LaneName; name: string; detail: string; tone: "in" | "out" | "waits" | "plain"; expected: boolean; at: number; from: number; to: number; open: () => void };

type TimelineProps = {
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
  /** The entries of a day that find no row in their lane, more than one, folded into one mark. */
  onMore: (lane: LaneName, day: string, expected: boolean) => void;
};

/** The least height of the chart of the balance: below it the steps of the line are no longer read. */
const CHART_LEAST_PX = 120;
const LANE_PX = { large: 108, small: 84 };
const LANE_GAP_PX = 8;
const MONTH_BAND_PX = 26;
const DAY_ROW_PX = 24;
/** The balance above the chart at S; from M on the figures of today stand in their own band. */
const HEADLINE_PX = 60;
const CHART_GUTTER_PX = 64;
const ROW_PX = { large: 40, small: 26 };
const BOX_PX = { large: 36, small: 22 };
/** A box is as wide as its words need, at most this many days. */
const BOX_MOST_DAYS = 6;
const LETTER_PX = 6.6;
const BOX_PADDING_PX = 14;
/** How many days of the row under the line carry their number. */
const DAY_LABELS = { wide: 16, small: 6 };
const DAY_MS = 86_400_000;

const lanesAt = (step: Step): (LaneName | "spending")[] => (atLeast(step, "M") ? (atLeast(step, "L") ? ["payments", "documents", "spending"] : ["payments", "documents"]) : []);
const laneHeightAt = (step: Step) => (atLeast(step, "L") ? LANE_PX.large : LANE_PX.small);
/** What the figure takes beside the chart: the balance above it at S, the lanes with their gaps, the band of the months and the row of the days. */
const besideChart = (step: Step) => lanesAt(step).length * (laneHeightAt(step) + LANE_GAP_PX) + (atLeast(step, "M") ? MONTH_BAND_PX : HEADLINE_PX) + DAY_ROW_PX;

/**
 * The chart at its least and all that stands beside it: Start keeps this room for the line, so a long list beside it
 * never presses the chart out of its box.
 */
export function timelineLeast(step: Step): number {
  return CHART_LEAST_PX + besideChart(step);
}

/** Days until `iso` from `today`, both ISO. */
export function daysBetween(today: string, iso: string): number {
  return Math.round((Date.parse(`${iso}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / DAY_MS);
}

export function Timeline({ data, step, width, height, ...on }: TimelineProps) {
  const wide = atLeast(step, "M");
  const line = daysOfLine(data, on);
  const { days, count, todayAt } = line;
  /** The last day the statements reach, as a place on the line; before its first day when they end earlier. */
  const known = Math.min(todayAt, daysBetween(line.first, data.knownUntil));
  const axis = axisTicks(days.flatMap((day) => (day.balance === null ? [] : [day.balance, ...(day.span ? [day.span.low, day.span.high] : [])])), wide ? 4 : 2);
  const [focus, setFocus] = useState(todayAt);
  // A narrower window has fewer days: a focus beyond them would take the line out of the reach of the keyboard.
  useEffect(() => {
    setFocus(todayAt);
  }, [todayAt, days.length]);
  const y = (cents: number) => 100 - share(cents, axis) * 100;
  const words = wordsOf(days, todayAt, known, data);
  const scrub = useScrub(count);
  const read = days[scrub.at ?? -1];
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const next = dayByKey(event.key, focus, count);
    if (next === null) return;
    event.preventDefault();
    const at = Math.max(0, Math.min(count - 1, next));
    setFocus(at);
    (event.currentTarget.querySelectorAll<HTMLElement>("[data-part]")[at] ?? null)?.focus();
  };
  const place = { count, dayPx: width / Math.max(1, count), days, step, today: data.today, onMore: on.onMore };
  const lanes = lanesAt(step);
  return (
    <figure data-chart="timeline" data-days-back={todayAt} data-days-ahead={count - 1 - todayAt} aria-label={words.sentence} className="m-0 flex min-w-0 flex-col gap-2">
      {wide ? <MonthBand days={days} count={count} /> : <Headline day={read ?? days[todayAt]} today={data.today} balanceText={known >= todayAt ? (data.balanceText ?? null) : null} />}
      <div className="pt-2" style={{ height: Math.max(CHART_LEAST_PX, height - besideChart(step)) }}>
        <Axis axis={axis}>
          {days.map((day, at) =>
            at === todayAt || (wide && (isWeekend(day.day) || at > known)) ? (
              <span key={day.day} aria-hidden className={cn("absolute inset-y-0", at === todayAt ? "bg-selected" : "bg-hover")} style={{ left: leftOf(at, count), width: `${100 / count}%` }} />
            ) : null,
          )}
          <LinePaths key={data.knownUntil} days={days} known={known} count={count} y={y} />
          {read && scrub.at !== null ? <ScrubMark day={read} at={scrub.at} count={count} y={y} named={wide} /> : <RestingMarks days={days} words={words} todayAt={todayAt} known={known} y={y} named={wide} />}
          <div className="absolute inset-0 flex" onKeyDown={onKeyDown} {...scrub.handlers}>
            {days.map((day, at) => (
              <button key={day.day} type="button" data-part aria-label={words.daySentence(day)} tabIndex={at === focus ? 0 : -1} onFocus={() => setFocus(at)} className="h-full min-w-0 flex-1 rounded-[3px] outline-offset-0" />
            ))}
          </div>
        </Axis>
      </div>
      <div className="flex flex-col gap-2" style={{ marginLeft: CHART_GUTTER_PX }}>
        {lanes.includes("payments") && <Lane name="payments" place={place} />}
        {lanes.includes("documents") && <Lane name="documents" place={place} />}
        {lanes.includes("spending") && <SpendingLane days={days} height={laneHeightAt(step)} onSpending={on.onSpending} />}
        <div aria-hidden className="flex text-[11px] leading-[14px] text-fg-muted tabular-nums">
          {days.map((day, at) => (
            <span key={day.day} className={cn("min-w-0 flex-1 text-center", at === todayAt && "font-semibold text-fg")}>
              {at === todayAt ? "heute" : at % Math.max(1, Math.ceil(count / (wide ? DAY_LABELS.wide : DAY_LABELS.small))) === 0 ? day.day.slice(8, 10) : ""}
            </span>
          ))}
        </div>
      </div>
    </figure>
  );
}

/** The balance of a day: exact where it is booked, "etwa" where it is expected. */
const balanceWords = (day: Day) => (day.balance === null ? "unbekannt" : day.span ? `etwa ${wholeEuros(day.balance)}` : euros(day.balance));

/** The day under the pointer, read off the line as the owner moves along it. */
function useScrub(count: number) {
  const [at, setAt] = useState<number | null>(null);
  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const day = Math.floor(((event.clientX - box.left) / Math.max(1, box.width)) * count);
    setAt(Math.max(0, Math.min(count - 1, day)));
  };
  return { at: at !== null && at < count ? at : null, handlers: { onPointerMove, onPointerLeave: () => setAt(null) } };
}

/** The balance at S in large digits: of today, and of the day under the pointer while the owner moves along the line. */
function Headline({ day, today, balanceText }: { day: Day | undefined; today: string; balanceText: string | null }) {
  if (!day) return null;
  const isToday = day.day === today;
  return (
    <div data-headline className="flex h-13 shrink-0 flex-col">
      <span className="text-small text-fg-muted">
        {isToday ? "Kontostand heute" : dayWords(day.day)}
        {!isToday && day.span ? " · erwartet" : ""}
      </span>
      <RollingFigure value={isToday && balanceText ? balanceText : balanceWords(day)} className="fa-follow text-[28px] leading-9 font-semibold tracking-tight" />
    </div>
  );
}

/** The day a key leads to from `focus`, null for a key that leads nowhere. */
function dayByKey(key: string, focus: number, count: number): number | null {
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  const delta = ({ ArrowRight: 1, ArrowLeft: -1 } as Record<string, number>)[key];
  return delta === undefined ? null : focus + delta;
}

type On = Omit<TimelineProps, "data" | "step" | "width" | "height">;

/** The days booked up to today with their entries, then the days expected after today, and the payslips that are due. */
function daysOfLine(data: StartDaysRow, on: On) {
  const todayAt = data.booked.length - 1;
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
      open: on.onRecurring,
    }));
  const days: Day[] = [
    ...data.booked.map((day, at) => {
      const expectedDay = day.day > data.knownUntil ? expectedOn.get(day.day) : undefined;
      return {
        day: day.day,
        balance: expectedDay ? expectedDay.expectedBalance : (day.balance ?? null),
        span: expectedDay ? { low: expectedDay.low, high: expectedDay.high } : null,
        ahead: false,
        spending: day.spending,
        entries: [
          ...day.booked.map((one): Entry => ({ key: `b${one.booking}`, lane: "payments", name: one.name, detail: one.text, tone: one.cents > 0 ? "in" : "out", expected: false, at, from: at, to: at, open: () => on.onBooking(one.booking) })),
          ...day.documents.map((one): Entry => ({ key: `d${one.document}`, lane: "documents", name: one.name, detail: one.line, tone: one.state === "waiting" ? "waits" : "plain", expected: false, at, from: at, to: at, open: () => on.onDocument(one.document, one.state === "waiting") })),
          ...paymentsOf(day.day, at),
        ],
      };
    }),
    ...data.expected
      .filter((day) => day.day > data.today)
      .map((day, n) => ({ day: day.day, balance: day.expectedBalance, span: { low: day.low, high: day.high }, ahead: true, spending: [], entries: paymentsOf(day.day, todayAt + 1 + n) })),
  ];
  for (const [n, one] of data.awaited.entries()) {
    const from = placeOf(one.earliest);
    days[from]?.entries.push({ key: `a${n}`, lane: "documents", name: one.name, detail: windowWords(one.earliest, one.latest), tone: "plain", expected: true, at: from, from, to: placeOf(one.latest), open: on.onAwaited });
  }
  return { days, count, todayAt, first };
}

function wordsOf(days: Day[], todayAt: number, known: number, data: StartDaysRow) {
  const lowest = days.find((day) => day.ahead && day.day === data.lowestAheadDay) ?? null;
  const todayBalance = days[todayAt]?.balance ?? null;
  const todayWords = todayBalance === null ? null : known < todayAt ? `heute etwa ${wholeEuros(todayBalance)}` : `heute ${data.balanceText ?? euros(todayBalance)}`;
  const spanOf = (day: Day) => (day.span && day.span.low < day.span.high ? `etwa ${wholeEuros(day.span.low)} bis ${wholeEuros(day.span.high)}` : `erwartet ${euros(day.balance ?? 0)}`);
  const sentence = `Kontostand vom ${dayWords(days[0]?.day ?? data.today)} bis ${dayWords(days.at(-1)?.day ?? data.today)}: ${todayWords ?? "heute unbekannt"}${lowest ? `, am niedrigsten ${spanOf(lowest)} am ${dayWords(lowest.day)}` : ""}.`;
  const daySentence = (day: Day) =>
    [
      `${dayWords(day.day)}${day.span ? ", erwartet" : ""}`,
      day.balance === null ? "kein Kontostand" : day.span ? `Kontostand ${spanOf(day)}` : `Kontostand ${euros(day.balance)}`,
      ...day.entries.map((entry) => `${entry.name} ${entry.detail}${entry.expected ? " erwartet" : ""}`),
    ].join(", ");
  return { lowest, todayBalance, todayWords, spanOf, sentence, daySentence };
}

function dayWords(iso: string): string {
  const [year, month, day] = iso.split("-").map(Number);
  return `${day}. ${MONTH_NAMES[(month ?? 1) - 1] ?? ""} ${year}`;
}

function isWeekend(iso: string): boolean {
  return [0, 6].includes(new Date(`${iso}T00:00:00Z`).getUTCDay());
}

const leftOf = (at: number, count: number) => `${(at / count) * 100}%`;

function MonthBand({ days, count }: { days: Day[]; count: number }) {
  const months = days.flatMap((day, at) => (at === 0 || day.day.endsWith("-01") ? [{ at, label: `${MONTH_NAMES[Number(day.day.slice(5, 7)) - 1]} ${day.day.slice(0, 4)}` }] : []));
  return (
    <div aria-hidden className="relative h-5 text-small text-fg-muted" style={{ marginLeft: CHART_GUTTER_PX }}>
      {months.map((month) => (
        <span key={month.at} className="absolute truncate border-l border-line pl-1.5" style={{ left: leftOf(month.at, count) }}>
          {month.label}
        </span>
      ))}
    </div>
  );
}

/**
 * A balance holds for its day and changes at the next. Booked up to the last statement, expected from that day on, so
 * the two meet, and the band of the span around what is expected.
 */
function LinePaths({ days, known, count, y }: { days: Day[]; known: number; count: number; y: (cents: number) => number }) {
  const heights = days.map((day) => (day.balance === null ? null : y(day.balance)));
  const bookedPath = stepPath(heights, 0, known);
  const expectedPath = stepPath(heights, Math.max(0, known), count - 1);
  const band = bandPath(
    days.map((day) => (day.span ? y(day.span.high) : null)),
    days.map((day) => (day.span ? y(day.span.low) : null)),
  );
  const firstBalance = days.findIndex((day) => day.balance !== null);
  const area = bookedPath && firstBalance >= 0 && firstBalance <= known ? `${bookedPath} L${known + 1},100 L${firstBalance},100 Z` : "";
  return (
    <DrawnLine box={{ width: count, height: 100 }} area={area}>
      {band && <path data-band d={band} fill="var(--cat-3)" fillOpacity={0.16} />}
      {bookedPath && <path d={bookedPath} fill="none" stroke="var(--cat-1)" strokeWidth={1.75} vectorEffect="non-scaling-stroke" />}
      {expectedPath && <path d={expectedPath} fill="none" stroke="var(--cat-3)" strokeWidth={1.5} strokeDasharray="5 4" vectorEffect="non-scaling-stroke" />}
    </DrawnLine>
  );
}

type Place = { count: number; dayPx: number; days: Day[]; step: Step; today: string; onMore: TimelineProps["onMore"] };

/**
 * The entries of one lane, set in rows. The entries of a day without a row: one is its own mark, more are one mark
 * together, so a crowded day does not pile its marks on one spot.
 */
function Lane({ name, place }: { name: LaneName; place: Place }) {
  const { count, dayPx, days, step } = place;
  const large = atLeast(step, "L");
  const entries = days.flatMap((day) => day.entries.filter((entry) => entry.lane === name).map((entry) => ({ entry, at: entry.at })));
  const wordsWide = (entry: Entry) => Math.min(BOX_MOST_DAYS, Math.max(1, Math.ceil(((large ? Math.max(entry.name.length, entry.detail.length) : entry.name.length) * LETTER_PX + BOX_PADDING_PX) / dayPx)));
  /** Never narrower than its window, and near the end of the line it ends with it. */
  const spanOf = (entry: Entry) => Math.max(1, Math.min(Math.max(wordsWide(entry), entry.to - entry.from + 1), count - entry.from));
  const rowPx = large ? ROW_PX.large : ROW_PX.small;
  const placed = placeRows(entries.map(({ entry }) => ({ day: entry.from, span: spanOf(entry) })), Math.max(1, Math.floor(laneHeightAt(step) / rowPx)));
  const leftOver = new Map<number, number>();
  entries.forEach(({ at }, index) => {
    if (placed[index] == null) leftOver.set(at, (leftOver.get(at) ?? 0) + 1);
  });
  const folded = new Set<number>();
  return (
    <div data-lane={name} role="group" aria-label={name === "payments" ? "Zahlungen" : "Dokumente"} className="relative" style={{ height: laneHeightAt(step) }}>
      {entries.map(({ entry, at }, index) => {
        const row = placed[index];
        const more = leftOver.get(at) ?? 0;
        if (row == null && more > 1) {
          if (folded.has(at)) return null;
          folded.add(at);
          const day = days[at];
          const together = `${more} weitere ${name === "payments" ? "Zahlungen" : "Dokumente"} am ${dayWords(day?.day ?? place.today)}`;
          return entryDot({ key: `more${at}`, words: together, at, place, onClick: () => place.onMore(name, day?.day ?? place.today, day?.ahead ?? false) });
        }
        const words = `${entry.name}, ${entry.detail}${entry.expected ? ", erwartet" : ""}`;
        if (row == null) return entryDot({ key: entry.key, words, at, place, onClick: entry.open });
        return entryBox({ entry, words, row, width: spanOf(entry), place });
      })}
    </div>
  );
}

/**
 * No row free: a mark that says its text on hover and to a screen reader. The mark and the box are called as functions,
 * so an entry that finds a row again stays the button React keeps.
 */
function entryDot({ key, words, at, place, onClick }: { key: string; words: string; at: number; place: Place; onClick: () => void }) {
  return <button key={key} type="button" data-entry aria-label={words} title={words} onClick={onClick} className="absolute bottom-0 size-2 -translate-x-1/2 rounded-full bg-cat-3" style={{ left: `calc(${leftOf(at, place.count)} + ${place.dayPx / 2}px)` }} />;
}

function entryBox({ entry, words, row, width, place }: { entry: Entry; words: string; row: number; width: number; place: Place }) {
  const large = atLeast(place.step, "L");
  const dot = entry.tone === "in" ? "bg-ok" : entry.tone === "waits" ? "bg-warn" : null;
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
      style={{ left: `calc(${leftOf(entry.from, place.count)} + 1px)`, width: width * place.dayPx - 3, top: row * (large ? ROW_PX.large : ROW_PX.small), height: large ? BOX_PX.large : BOX_PX.small }}
    >
      {entry.to > entry.from && <span aria-hidden className="absolute inset-y-0 left-0 bg-selected" style={{ width: (entry.to - entry.from + 1) * place.dayPx - 3 }} />}
      <span className="relative flex min-w-0 items-center gap-1">
        {dot && <span aria-hidden className={cn("size-1.5 shrink-0 rounded-full", dot)} />}
        <span className="truncate">{entry.name}</span>
      </span>
      {large && <span className="relative truncate text-fg-muted tabular-nums">{entry.detail}</span>}
    </button>
  );
}

const spendingOf = (day: Day) => day.spending.reduce((sum, cents) => sum + cents, 0);

function SpendingLane({ days, height, onSpending }: { days: Day[]; height: number; onSpending: (day: string) => void }) {
  const spendingTop = Math.max(1, ...days.map(spendingOf));
  return (
    <div data-lane="spending" role="group" aria-label="Ausgaben je Tag" className="relative flex items-end" style={{ height }}>
      {days.map((day) => {
        const total = spendingOf(day);
        return (
          <button key={day.day} type="button" disabled={total <= 0} aria-label={`${dayWords(day.day)}: Ausgaben ${euros(total)}`} title={`${dayWords(day.day)}: ${euros(total)}`} onClick={() => onSpending(day.day)} className="relative flex h-full min-w-0 flex-1 flex-col-reverse items-center">
            {day.spending.map((cents, group) =>
              cents > 0 ? <span key={group} className="w-[60%] max-w-3 shrink-0 first:rounded-b-[1px] last:rounded-t-[2px]" style={{ height: `${(cents / spendingTop) * 100}%`, background: rampColor(group) }} /> : null,
            )}
          </button>
        );
      })}
    </div>
  );
}

/** Near an end of the line its label stands inward, so it never runs out of the window. */
const LABEL_INWARD = { start: 0.15, end: 0.75 };

type MarkProps = { at: number; count: number; y: number; label: string | null; strong?: boolean };

type RestingMarksProps = { days: Day[]; words: ReturnType<typeof wordsOf>; todayAt: number; known: number; y: (cents: number) => number; named: boolean };

/** What the line marks while nobody moves along it: today, `named` where no headline says its balance, and the lowest day ahead. */
function RestingMarks({ days, words, todayAt, known, y, named }: RestingMarksProps) {
  const { lowest, todayBalance, todayWords } = words;
  return (
    <>
      {todayBalance !== null && todayWords && <Mark at={todayAt} count={days.length} y={y(todayBalance)} label={named ? todayWords : null} strong={known >= todayAt} />}
      {lowest && lowest.balance !== null && <Mark at={days.indexOf(lowest)} count={days.length} y={y(lowest.balance)} label={words.spanOf(lowest)} />}
    </>
  );
}

type ScrubMarkProps = { day: Day; at: number; count: number; y: (cents: number) => number; named: boolean };

/**
 * The day under the pointer: a hairline through the chart and a dot on the line, `named` with its day and balance where
 * no headline says them.
 */
function ScrubMark({ day, at, count, y, named }: ScrubMarkProps) {
  return (
    <>
      <span aria-hidden className="pointer-events-none absolute inset-y-0 w-px bg-line-strong" style={{ left: `${((at + 0.5) / count) * 100}%` }} />
      {day.balance !== null && <Mark at={at} count={count} y={y(day.balance)} label={named ? `${dayWords(day.day)}: ${balanceWords(day)}` : null} strong />}
    </>
  );
}

/** The balance of today and the lowest expected one. */
function Mark({ at, count, y, label, strong = false }: MarkProps) {
  const shift = at < count * LABEL_INWARD.start ? "translate-x-0" : at > count * LABEL_INWARD.end ? "-translate-x-full" : "-translate-x-1/2";
  return (
    <span aria-hidden data-mark className="pointer-events-none absolute" style={{ left: `${((at + 0.5) / count) * 100}%`, top: `${y}%` }}>
      <span className={cn("absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-surface", strong ? "bg-cat-1" : "bg-cat-3")} />
      {label && <span className={cn("absolute -translate-y-[calc(100%+8px)] rounded-[4px] bg-surface px-1 text-[11px] whitespace-nowrap tabular-nums", shift)}>{label}</span>}
    </span>
  );
}
