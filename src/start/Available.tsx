// "Verfügbar", the first thing of Start: what is left on the current accounts until the next salary, and the way there
// as a river that every payment narrows. The pointer or a payment in focus asks for its day: the figure above shows
// what is left then. Drawn for this app. It runs once from today to the salary when Start opens.
import { useMemo, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow } from "../bindings";
import { useBox } from "../money/useBox";
import { RollingFigure, cn, useViewStep, wholeEuros, type Step } from "../ui";
import { aboutEuros, availableTitle, dueSentence, outSentence, placeTags, placesOf, river, shortPath, spanSentence, stretches, tagOf, windowWords } from "./river";

const RIVER_PX: Record<Step, number> = { S: 120, M: 144, L: 216, XL: 260 };
const TAG_ROWS: Record<Step, number> = { S: 3, M: 3, L: 4, XL: 4 };
const TAG_PX = 188;
const TAG_ROW_PX = 44;
/** A salary of tomorrow stands beside "heute", not over it. */
const SALARY_LEAST_LEFT_PX = 52;
/** The river is a wide area, so it stays quiet: middle grays, and the green of a salary only as a tint. */
const SALARY_OPACITY = 0.4;
/** The line from the river to the first row of tags. */
const TAG_GAP_PX = 12;

type AvailableProps = { ahead: AheadRow; onRecurring: () => void; onAccounts: () => void; onSalary: () => void };

export function Available({ ahead, onRecurring, onAccounts, onSalary }: AvailableProps) {
  const [at, setAt] = useState<number | null>(null);
  const day = at === null ? null : ahead.days[at];
  const shown = day ?? ahead.lowest;
  const short = shown.balance < 0;
  const title = day ? (day.day === ahead.today ? "Heute etwa" : `Am ${windowWords(day.day, day.day)} noch`) : availableTitle(ahead);
  const amount = short && !day ? aboutEuros(-shown.balance, "near") : aboutEuros(shown.balance);
  const [span, due] = [spanSentence(shown), dueSentence(ahead)];
  return (
    <section data-block="ahead" aria-label="Verfügbar" className="flex flex-col gap-5 rounded-panel bg-surface px-6 pt-5 pb-5 shadow-panel">
      <div className="flex flex-wrap items-end justify-between gap-x-10 gap-y-2">
        <div className="flex flex-col">
          <span className="text-fg-muted">{title}</span>
          <span className={cn("text-[44px] leading-[52px] font-semibold tracking-tight", short && "text-danger")}>
            <span className="mr-2 text-title font-normal tracking-normal text-fg-muted">etwa</span>
            <RollingFigure value={amount} />
          </span>
        </div>
        <div className="flex max-w-[62ch] flex-col text-fg-muted">
          <span>{outSentence(ahead, wholeEuros(ahead.balance))}</span>
          {span && <span>{span}</span>}
          {due && <span>{due}</span>}
        </div>
      </div>
      <Way ahead={ahead} at={at} onAt={setAt} onRecurring={onRecurring} onAccounts={onAccounts} onSalary={onSalary} />
    </section>
  );
}

type Chosen = { at: number | null; onAt: (at: number | null) => void };
type Drawn = ReturnType<typeof layOut>;

function Way({ ahead, at, onAt, onRecurring, onAccounts, onSalary }: AvailableProps & Chosen) {
  const [box, room] = useBox();
  const step = useViewStep();
  const height = RIVER_PX[step];
  const drawn = useMemo(() => layOut(ahead, room.width, height, TAG_ROWS[step]), [ahead, room.width, height, step]);
  const rows = Math.max(0, ...drawn.tags.map((tag) => (tag.row ?? -1) + 1));
  return (
    <div className="flex flex-col gap-2">
      <Salaries ahead={ahead} drawn={drawn} onSalary={onSalary} />
      <figure ref={box} data-chart="river" className="relative m-0" style={{ height: height + (rows > 0 ? TAG_GAP_PX + rows * TAG_ROW_PX : 0) }}>
        <River days={ahead.days} drawn={drawn} width={room.width} height={height} at={at} onAt={onAt} />
        {drawn.tags.map((tag) => (
          <PaymentTag key={tag.at} tag={tag} width={room.width} height={height} onAt={onAt} onOpen={tag.moved ? onAccounts : onRecurring} />
        ))}
      </figure>
    </div>
  );
}

/** The line above the river: today, and each salary over the day it opens the river. */
function Salaries({ ahead, drawn, onSalary }: { ahead: AheadRow; drawn: Drawn; onSalary: () => void }) {
  const last = ahead.days[ahead.days.length - 1];
  return (
    <div className="relative h-5 text-small text-fg-muted">
      <span>heute</span>
      {drawn.salaries.map((one) => (
        <button key={one.day} type="button" onClick={onSalary} className="absolute top-0 rounded-control px-1.5 whitespace-nowrap transition-quick hover:bg-hover" style={one.ends ? { right: -6 } : { left: Math.max(SALARY_LEAST_LEFT_PX, one.x) }}>
          {windowWords(one.day, one.day)} Gehalt <span className="font-medium text-ok tabular-nums">+{wholeEuros(one.cents)}</span>
        </button>
      ))}
      {ahead.salaries.length === 0 && last && <span className="absolute top-0 right-0">{windowWords(last.day, last.day)}</span>}
    </div>
  );
}

type RiverProps = Chosen & { days: ExpectedDayRow[]; drawn: Drawn; width: number; height: number };

function River({ days, drawn, width, height, at, onAt }: RiverProps) {
  const dayAt = (event: PointerEvent<HTMLElement>) => {
    const left = event.currentTarget.getBoundingClientRect();
    const part = left.width === 0 ? 0 : (event.clientX - left.left) / left.width;
    return Math.min(days.length - 1, Math.max(0, Math.round(part * (days.length - 1))));
  };
  // The river is one control for the keyboard: the arrows go from day to day, Escape lets go.
  const onKey = (event: KeyboardEvent) => {
    const by = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (event.key === "Escape") onAt(null);
    if (by === 0) return;
    event.preventDefault();
    onAt(Math.min(days.length - 1, Math.max(0, (at ?? 0) + by)));
  };
  const chosen = at === null ? null : (drawn.xs[at] ?? null);
  return (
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
      className="absolute inset-x-0 top-0 rounded-control"
      style={{ height }}
    >
      {width > 0 && <Water drawn={drawn} width={width} height={height} />}
      {chosen !== null && <span aria-hidden className="absolute -inset-y-1 w-px bg-line-strong" style={{ left: Math.min(chosen, width - 1) }} />}
    </div>
  );
}

function Water({ drawn, width, height }: { drawn: Drawn; width: number; height: number }) {
  return (
    <span aria-hidden className="fa-uncover absolute inset-0">
      <span className="absolute inset-0">
        <svg width={width} height={height} className="absolute inset-0 overflow-visible">
          {drawn.stretches.map((one) => (
            <g key={one.from}>
              <path d={one.thrifty} fill={one.opens ? "var(--ok)" : "var(--selected)"} fillOpacity={one.opens ? SALARY_OPACITY : 1} />
              {!one.opens && <path d={one.expected} fill="var(--cat-5)" />}
            </g>
          ))}
          <path d={drawn.short} stroke="var(--danger)" strokeWidth={2} fill="none" />
        </svg>
      </span>
    </span>
  );
}

type PaymentTagProps = { tag: Drawn["tags"][number]; width: number; height: number; onAt: (at: number | null) => void; onOpen: () => void };

/** What a day takes, under the line that runs down from the river, or a dot where it finds no room. */
function PaymentTag({ tag, width, height, onAt, onOpen }: PaymentTagProps) {
  const arrives = { animationDelay: `calc(var(--duration-tell) * ${(tag.x / Math.max(1, width)).toFixed(2)})` } as CSSProperties;
  if (tag.row === null) return <span aria-hidden className="fa-settle absolute size-1.5 -translate-x-1/2 rounded-full bg-cat-3" style={{ left: tag.x, top: height + 3, ...arrives }} />;
  const top = height + TAG_GAP_PX + tag.row * TAG_ROW_PX;
  const lineTop = height / 2 + tag.half + 2;
  const ends = tag.left < tag.x;
  return (
    <span className="fa-settle" style={arrives}>
      <span aria-hidden className="pointer-events-none absolute w-px bg-line-strong" style={{ left: tag.x, top: lineTop, height: top - lineTop + (ends ? 0 : TAG_ROW_PX - 8) }} />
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

/** The river, its salaries and its tags for a width. */
function layOut(ahead: AheadRow, width: number, height: number, rows: number) {
  const { days, salaries } = ahead;
  const xs = placesOf(days.length, width);
  const most = Math.max(1, ...days.map((day) => day.high));
  const entries = days.flatMap((day, at) => {
    // A salary stands above the river, and what else is due on its day under it.
    const salary = salaries.includes(day.day) ? salaryOf(day) : undefined;
    const payments = day.payments.filter((one) => one !== salary);
    const tag = tagOf(payments);
    return tag ? [{ ...tag, at, when: tag.when || windowWords(day.day, day.day), x: xs[at] ?? 0, weight: Math.abs(payments.reduce((sum, one) => sum + one.cents, 0)), half: Math.max(0.75, (Math.max(0, day.high) / most) * (height / 2)), payments: payments.map((one) => `${one.name} ${one.text}`).join("\n") }] : [];
  });
  const places = placeTags(entries, { rows, tag: TAG_PX, width });
  return {
    xs,
    short: shortPath(days, xs, height / 2),
    stretches: stretches(days, salaries).map((one) => ({ ...one, ...river(days.slice(one.from, one.to + 1), xs.slice(one.from, one.to + 1), height, most) })),
    salaries: days.flatMap((day, at) => (salaries.includes(day.day) ? [{ day: day.day, cents: salaryOf(day)?.cents ?? 0, x: xs[at] ?? 0, ends: at === days.length - 1 }] : [])),
    tags: entries.map((entry, n) => ({ ...entry, left: places[n]?.left ?? entry.x, row: places[n]?.row ?? null })),
  };
}

function salaryOf(day: ExpectedDayRow): ExpectedPaymentRow | undefined {
  return day.payments.filter((one) => one.incoming).reduce<ExpectedPaymentRow | undefined>((most, one) => (most && most.cents >= one.cents ? most : one), undefined);
}
