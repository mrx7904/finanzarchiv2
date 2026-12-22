// "Verfügbar", the first thing of Start: what is left on the current accounts until the next salary, what that is made
// of, and the way there as a course over the days on an axis of euros. It steps down at every payment, which stands
// under it with its name. The pointer, the arrow keys or a payment in focus ask for a day: the figure and its parts
// above say that day. Drawn for this app. It runs once from today to the salary when Start opens.
import { useMemo, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow } from "../bindings";
import { useBox } from "../money/useBox";
import { RollingFigure, cn, useViewStep, wholeEuros, type Step } from "../ui";
import { axisTicks, share } from "../ui/chartGeometry";
import { aboutEuros, availableTitle, corners, course, dayOfWeek, dueSentence, mondays, partsOf, placeTags, placeValues, placesOf, spanSentence, tagOf, windowWords, type Tone } from "./course";

const PLOT_PX: Record<Step, number> = { S: 124, M: 190, L: 260, XL: 300 };
const TAG_ROWS: Record<Step, number> = { S: 3, M: 3, L: 4, XL: 4 };
const TAG_PX = 188;
const TAG_ROW_PX = 44;
/** The amounts of the axis stand left of the plot. */
const AXIS_PX = 60;
/** A salary on the last day rises inside the plot, not on its edge. */
const END_PX = 6;
/** The row of the dates under the plot. */
const DATES_PX = 24;
/** Two dates of the axis, or a date and "heute", keep this apart. */
const DATE_APART_PX = 78;
/** An amount on the course: "2.410 €" in the small size. */
const VALUE_BOX = { width: 54, height: 16 };

type AvailableProps = { ahead: AheadRow; onRecurring: () => void; onAccounts: () => void; onSalary: () => void };

export function Available({ ahead, onRecurring, onAccounts, onSalary }: AvailableProps) {
  const [at, setAt] = useState<number | null>(null);
  const day = at === null ? null : ahead.days[at];
  const shown = day ?? ahead.lowest;
  const short = shown.balance < 0;
  const title = day ? (day.day === ahead.today ? "Heute etwa" : `Am ${windowWords(day.day, day.day)} noch`) : availableTitle(ahead);
  const amount = short && !day ? aboutEuros(-shown.balance, "near") : aboutEuros(shown.balance);
  return (
    <section data-block="ahead" aria-label="Verfügbar" className="flex flex-col gap-4 rounded-panel bg-surface px-6 pt-5 pb-4 shadow-panel">
      <div className="flex flex-wrap items-end gap-x-10 gap-y-2">
        <div className="flex min-w-72 flex-col">
          <span className="text-fg-muted">{title}</span>
          <span className={cn("text-[44px] leading-[52px] font-semibold tracking-tight", short && "text-danger")}>
            <span className="mr-2 text-title font-normal tracking-normal text-fg-muted">etwa</span>
            <RollingFigure value={amount} />
          </span>
        </div>
        <div className="flex flex-col gap-1 pb-1">
          <Reckoning ahead={ahead} at={ahead.days.findIndex((one) => one.day === shown.day)} />
          <p className="min-h-5 text-fg-muted">{spanSentence(shown)}</p>
        </div>
      </div>
      <Way ahead={ahead} at={at} onAt={setAt} onRecurring={onRecurring} onAccounts={onAccounts} onSalary={onSalary} />
    </section>
  );
}

/** What the figure is made of, as a sum read from left to right. */
function Reckoning({ ahead, at }: { ahead: AheadRow; at: number }) {
  const { incoming, paid, payments, everyday } = partsOf(ahead, at);
  return (
    <dl className="flex gap-x-8">
      <Part name={ahead.known < ahead.today ? `Stand ${windowWords(ahead.known, ahead.known)}` : "Stand heute"} value={wholeEuros(ahead.balance)} />
      {incoming > 0 && <Part name="Eingänge" value={`+${wholeEuros(incoming)}`} />}
      <Part name={payments === 1 ? "1 Zahlung" : `${payments} Zahlungen`} value={wholeEuros(-paid)} hint={dueSentence(ahead)} />
      <Part name="Alltag, etwa" value={aboutEuros(-everyday, "near")} />
    </dl>
  );
}

function Part({ name, value, hint }: { name: string; value: string; hint?: string | null }) {
  return (
    <div title={hint ?? undefined} className="flex min-w-20 flex-col">
      <dt className="text-small text-fg-muted">{name}</dt>
      <dd className="text-bar-title font-medium">
        <RollingFigure value={value} />
      </dd>
    </div>
  );
}

type Chosen = { at: number | null; onAt: (at: number | null) => void };
type Drawn = ReturnType<typeof layOut>;

function Way({ ahead, at, onAt, onRecurring, onAccounts, onSalary }: AvailableProps & Chosen) {
  const [box, room] = useBox();
  const step = useViewStep();
  const height = PLOT_PX[step];
  const drawn = useMemo(() => layOut(ahead, room.width, height, TAG_ROWS[step]), [ahead, room.width, height, step]);
  const rows = Math.max(0, ...drawn.tags.map((tag) => (tag.row ?? -1) + 1));
  return (
    <div className="flex flex-col gap-2">
      <Salaries drawn={drawn} onSalary={onSalary} />
      <figure ref={box} data-chart="ahead" className="relative m-0" style={{ height: height + DATES_PX + rows * TAG_ROW_PX }}>
        {room.width > 0 && (
          <>
            <Axis drawn={drawn} />
            <Course drawn={drawn} width={room.width} height={height} />
            {drawn.tags.map((tag) => (
              <PaymentTag key={tag.at} tag={tag} width={room.width} height={height} onAt={onAt} onOpen={tag.moved ? onAccounts : onRecurring} />
            ))}
            <Dates ahead={ahead} drawn={drawn} height={height} />
            {drawn.values.map((value) => (
              <span key={value.at} aria-hidden className={cn("fa-settle pointer-events-none absolute bg-surface px-0.5 text-small tabular-nums transition-quick", value.lowest ? "font-semibold" : "text-fg-muted", at !== null && "opacity-0")} style={{ left: value.left, top: value.top }}>
                {value.text}
              </span>
            ))}
          </>
        )}
        <Days days={ahead.days} drawn={drawn} height={height} at={at} onAt={onAt} />
      </figure>
    </div>
  );
}

/** The line above the course: each salary over the day it comes. */
function Salaries({ drawn, onSalary }: { drawn: Drawn; onSalary: () => void }) {
  if (drawn.salaries.length === 0) return null;
  return (
    <div className="relative h-5 text-small text-fg-muted">
      {drawn.salaries.map((one) => (
        <button key={one.day} type="button" onClick={onSalary} className="absolute top-0 rounded-control px-1.5 whitespace-nowrap transition-quick hover:bg-hover" style={one.ends ? { right: -6 } : { left: one.x - 6 }}>
          {windowWords(one.day, one.day)} Gehalt <span className="font-medium text-ok tabular-nums">+{wholeEuros(one.cents)}</span>
        </button>
      ))}
    </div>
  );
}

function Axis({ drawn }: { drawn: Drawn }) {
  return (
    <div data-axis aria-hidden>
      {drawn.ticks.map((tick) => (
        <span key={tick.cents}>
          <span className="absolute left-0 -translate-y-1/2 text-right text-small whitespace-nowrap text-fg-muted tabular-nums" style={{ top: tick.y, width: AXIS_PX - 10 }}>
            {wholeEuros(tick.cents)}
          </span>
          <span className={cn("absolute right-0 h-px", tick.cents === 0 ? "bg-line-strong" : "bg-line")} style={{ top: tick.y, left: AXIS_PX }} />
        </span>
      ))}
    </div>
  );
}

const TONES: Record<Tone, string> = { left: "var(--cat-2)", short: "var(--danger)", salary: "var(--ok)" };

function Course({ drawn, width, height }: { drawn: Drawn; width: number; height: number }) {
  return (
    <span aria-hidden className="fa-uncover pointer-events-none absolute inset-x-0 top-0" style={{ height }}>
      <span className="absolute inset-0">
        <svg width={width} height={height} className="absolute inset-0 overflow-visible">
          <path d={drawn.course.left} fill="var(--cat-6)" fillOpacity={0.4} />
          <path d={drawn.course.missing} fill="var(--danger)" fillOpacity={0.14} />
          {drawn.course.lines.map((line) => (
            <path key={line.path} d={line.path} stroke={TONES[line.tone]} strokeWidth={2} strokeLinejoin="round" fill="none" />
          ))}
          {drawn.lowest && <circle cx={drawn.lowest.x} cy={drawn.lowest.y} r={4} fill={drawn.lowest.short ? "var(--danger)" : "var(--cat-1)"} stroke="var(--surface)" strokeWidth={2} />}
        </svg>
      </span>
    </span>
  );
}

function Dates({ ahead, drawn, height }: { ahead: AheadRow; drawn: Drawn; height: number }) {
  const last = ahead.days[ahead.days.length - 1];
  return (
    <div aria-hidden className="pointer-events-none text-small text-fg-muted tabular-nums">
      <span className="absolute bg-surface pr-1" style={{ left: AXIS_PX, top: height + 4 }}>
        heute
      </span>
      {drawn.mondays.map((one) => (
        <span key={one.day} className="absolute -translate-x-1/2 bg-surface px-1 whitespace-nowrap" style={{ left: one.x, top: height + 4 }}>
          {dayOfWeek(one.day)}
        </span>
      ))}
      {last && (
        <span className="absolute right-0 bg-surface pl-1" style={{ top: height + 4 }}>
          {dayOfWeek(last.day)}
        </span>
      )}
    </div>
  );
}

type DaysProps = Chosen & { days: ExpectedDayRow[]; drawn: Drawn; height: number };

/** The plot as one control: the pointer and the arrows go from day to day, Escape lets go. */
function Days({ days, drawn, height, at, onAt }: DaysProps) {
  const held = (day: number) => Math.min(days.length - 1, Math.max(0, day));
  const dayAt = (event: PointerEvent<HTMLElement>) => {
    const plot = event.currentTarget.getBoundingClientRect();
    return held(Math.round(((event.clientX - plot.left) / Math.max(1, plot.width)) * (days.length - 1)));
  };
  const onKey = (event: KeyboardEvent) => {
    const by = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (event.key === "Escape") onAt(null);
    if (by === 0) return;
    event.preventDefault();
    onAt(at === null ? 0 : held(at + by));
  };
  const day = at === null ? undefined : days[at];
  return (
    <>
      {at !== null && day && <Mark day={day} x={drawn.xs[at] ?? 0} y={drawn.y(day.balance)} height={height} toLeft={at > days.length / 2} />}
      <div
        role="slider"
        tabIndex={0}
        aria-label="Was an einem Tag noch übrig ist"
        aria-valuemin={0}
        aria-valuemax={days.length - 1}
        aria-valuenow={at ?? 0}
        aria-valuetext={dayWords(days[at ?? 0])}
        onPointerMove={(event) => onAt(dayAt(event))}
        onPointerLeave={() => onAt(null)}
        onBlur={() => onAt(null)}
        onKeyDown={onKey}
        className="absolute top-0 rounded-control"
        style={{ left: AXIS_PX, right: END_PX, height }}
      />
    </>
  );
}

/** The chosen day on the course: its line, its point, and a slip with its amount and what is due on it. */
function Mark({ day, x, y, height, toLeft }: { day: ExpectedDayRow; x: number; y: number; height: number; toLeft: boolean }) {
  return (
    <span aria-hidden className="pointer-events-none">
      <span className="absolute top-0 w-px bg-cat-4" style={{ left: x, height }} />
      <span className={cn("absolute size-2.5 -translate-1/2 rounded-full border-2 border-surface", day.balance < 0 ? "bg-danger" : "bg-cat-1")} style={{ left: x, top: y }} />
      <span className={cn("absolute z-10 flex max-w-64 flex-col rounded-control border border-line-strong bg-surface px-2.5 py-1.5 text-small whitespace-nowrap shadow-raised", toLeft && "-translate-x-full")} style={{ left: toLeft ? x - 10 : x + 10, top: 0 }}>
        <span className="flex justify-between gap-4">
          <span className="text-fg-muted">{dayOfWeek(day.day)}</span>
          <span className={cn("font-semibold tabular-nums", day.balance < 0 && "text-danger")}>{aboutEuros(day.balance)}</span>
        </span>
        {day.payments.map((one, n) => (
          <span key={n} className="flex justify-between gap-4 text-fg-muted">
            <span className="truncate">{one.name}</span>
            <span className={cn("tabular-nums", one.incoming && "text-ok")}>{`${one.incoming ? "+" : ""}${wholeEuros(one.cents)}`}</span>
          </span>
        ))}
      </span>
    </span>
  );
}

type PaymentTagProps = { tag: Drawn["tags"][number]; width: number; height: number; onAt: (at: number | null) => void; onOpen: () => void };

/** What a day takes, under the line that runs down from its step, or a dot on the step where it finds no room. */
function PaymentTag({ tag, width, height, onAt, onOpen }: PaymentTagProps) {
  const arrives = { animationDelay: `calc(var(--duration-tell) * ${(tag.x / Math.max(1, width)).toFixed(2)})` } as CSSProperties;
  if (tag.row === null) return <span aria-hidden className="fa-settle absolute size-1.5 -translate-1/2 rounded-full bg-cat-3" style={{ left: tag.x, top: tag.y, ...arrives }} />;
  const top = height + DATES_PX + tag.row * TAG_ROW_PX;
  const ends = tag.left < tag.x;
  return (
    <span className="fa-settle" style={arrives}>
      <span aria-hidden className="pointer-events-none absolute w-px bg-line-strong" style={{ left: tag.x, top: tag.y + 1, height: top - tag.y + (ends ? 0 : TAG_ROW_PX - 8) }} />
      <button
        type="button"
        data-entry
        title={tag.payments}
        onClick={onOpen}
        onPointerEnter={() => onAt(tag.at)}
        onPointerLeave={() => onAt(null)}
        onFocus={() => onAt(tag.at)}
        onBlur={() => onAt(null)}
        className={cn("absolute flex flex-col justify-center rounded-control px-2 transition-quick hover:bg-hover", ends ? "items-end text-right" : "items-start text-left")}
        style={{ left: tag.left, top, width: TAG_PX, height: TAG_ROW_PX - 4 }}
      >
        <span className="w-full truncate font-medium">{tag.name}</span>
        <span className="w-full truncate text-small text-fg-muted tabular-nums">
          <span className={cn(tag.incoming && "text-ok")}>{tag.amount}</span> {tag.when}
        </span>
      </button>
    </span>
  );
}

function dayWords(day: ExpectedDayRow | undefined): string {
  return day ? `${windowWords(day.day, day.day)} etwa ${aboutEuros(day.balance)}` : "";
}

/** The course, its axis, its amounts and its tags for a width. */
function layOut(ahead: AheadRow, width: number, height: number, rows: number) {
  const { days, salaries } = ahead;
  const xs = placesOf(days.length, AXIS_PX, Math.max(AXIS_PX, width - END_PX));
  const points = corners(days, xs, salaries);
  const axis = axisTicks(points.map((point) => point.cents), height < 180 ? 3 : 4);
  const y = (cents: number) => height - share(cents, axis) * height;
  const entries = entriesOf(ahead, xs).map((entry) => ({ ...entry, y: y(days[entry.at]?.balance ?? 0) }));
  const places = placeTags(entries, { rows, tag: TAG_PX, width });
  const low = days.findIndex((day) => day.day === ahead.lowest.day);
  return {
    xs,
    y,
    ticks: axis.ticks.map((cents) => ({ cents, y: y(cents) })),
    course: course(points, y),
    lowest: low < 0 ? null : { x: xs[low] ?? 0, y: y(ahead.lowest.balance), short: ahead.lowest.balance < 0 },
    values: valuesOf(days, { low, tags: entries, xs, y, points, width }),
    mondays: mondays(days, xs, DATE_APART_PX),
    salaries: days.flatMap((day, at) => (salaries.includes(day.day) ? [{ day: day.day, cents: salaryOf(day)?.cents ?? 0, x: xs[at] ?? 0, ends: at === days.length - 1 }] : [])),
    tags: entries.map((entry, n) => ({ ...entry, left: places[n]?.left ?? entry.x, row: places[n]?.row ?? null })),
  };
}

/** What is due on a day as a tag under it. A salary stands above the course, and what else is due on its day under it. */
function entriesOf({ days, salaries }: AheadRow, xs: number[]) {
  return days.flatMap((day, at) => {
    const salary = salaries.includes(day.day) ? salaryOf(day) : undefined;
    const payments = day.payments.filter((one) => one !== salary);
    const tag = tagOf(payments);
    if (!tag) return [];
    const weight = Math.abs(payments.reduce((sum, one) => sum + one.cents, 0));
    return [{ ...tag, at, when: tag.when || windowWords(day.day, day.day), x: xs[at] ?? 0, weight, payments: payments.map((one) => `${one.name} ${one.text}`).join("\n") }];
  });
}

type Written = { low: number; tags: { at: number; weight: number }[]; xs: number[]; y: (cents: number) => number; points: { x: number; cents: number }[]; width: number };

/** The amounts written on the course: the lowest first, then today, then what the largest payments leave. */
function valuesOf(days: ExpectedDayRow[], { low, tags, xs, y, points, width }: Written) {
  const heaviest = [...tags].sort((a, b) => b.weight - a.weight).map((tag) => tag.at);
  const order = [...new Set([low, 0, ...heaviest])].filter((at) => days[at] !== undefined);
  const balance = (at: number) => days[at]?.balance ?? 0;
  const places = placeValues(
    order.map((at) => ({ x: xs[at] ?? 0, y: y(balance(at)), below: balance(at) < 0 })),
    points.map((point) => ({ x: point.x, y: y(point.cents) })),
    { ...VALUE_BOX, left: AXIS_PX, right: width },
  );
  return order.flatMap((at, n) => {
    const place = places[n];
    return place ? [{ at, lowest: at === low, text: aboutEuros(balance(at)), ...place }] : [];
  });
}

function salaryOf(day: ExpectedDayRow): ExpectedPaymentRow | undefined {
  return day.payments.filter((one) => one.incoming).reduce<ExpectedPaymentRow | undefined>((most, one) => (most && most.cents >= one.cents ? most : one), undefined);
}
