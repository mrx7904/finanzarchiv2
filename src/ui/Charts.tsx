// The chart pieces of #84, one vocabulary for every view and step (knowledge/decision-views.md, "The four steps of a
// view"): categories in the ramp of six grays, color only for a state, an axis with labelled round lines under every
// chart with an amount, slim bars whose gaps grow with the room, a course as a line with a soft area. Drawn by hand in
// HTML and SVG (knowledge/decision-ui-libraries.md, "The chart pieces of #84"). Each piece takes its figures ready from
// the core and computes only where its marks stand (chartGeometry.ts). Each says what it shows in one sentence to a
// screen reader, and where a part leads somewhere (`onChoose`) the parts are buttons reached by Tab once and moved
// through by the arrow keys. Every mark tells its figure in a tip on hover and on focus (#104, ChartTip.tsx): a mark
// carries the key of its tip in `data-tip`, its chart turns the key into the tip (tipLogic.ts). No mark has a native
// `title` beside it, which would say the same a second time.
import { useContext, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { euros, euros as eurosOf, wholeEuros } from "./amount";
import { TipContext, useChartTip } from "./ChartTip";
import { BESIDE, bridgeTip, cellTip, dayTip, monthTip, pairedTip, pointTip, stackColumnTip, stackPartTip, tipText, type Tip } from "./tipLogic";
import {
  axisTicks,
  bridge,
  bridgeSentence,
  columnsSentence,
  coursePath,
  courseSentence,
  gridSentence,
  heatLevel,
  heatText,
  labelEvery,
  pairedSentence,
  rampColor,
  share,
  stack,
  type Ticks,
} from "./chartGeometry";
import { cn } from "./motion";
import { atLeast, type Step } from "./step";

/** Room at the left of a plot for the labels of its axis. */
const GUTTER = 64;
const pct = (fraction: number) => `${fraction * 100}%`;

// The keyboard: one stop per chart, the arrows move between its parts, Up and Down by a row in a grid.
function moveFocus(event: KeyboardEvent<HTMLElement>, rowLength?: number) {
  const parts = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-part]")];
  const at = parts.findIndex((part) => part === document.activeElement);
  if (at < 0) return;
  const vertical = rowLength ?? 1;
  const delta = ({ ArrowRight: 1, ArrowLeft: -1, ArrowDown: vertical, ArrowUp: -vertical } as Record<string, number>)[event.key];
  const next = event.key === "Home" ? 0 : event.key === "End" ? parts.length - 1 : delta === undefined ? null : at + delta;
  if (next === null) return;
  event.preventDefault();
  parts[Math.min(parts.length - 1, Math.max(0, next))]?.focus();
}

/** A part of a chart: a button where it leads somewhere, else a quiet box the screen reader skips. `tip` is the key of its tip. */
function Part({ label, tip, column = false, chosen, onChoose, stop, className, style, holdsParts = false, children }: { label: string; tip?: string; column?: boolean; chosen: boolean; onChoose?: () => void; stop: boolean; className?: string; style?: CSSProperties; holdsParts?: boolean; children?: ReactNode }) {
  if (!onChoose) {
    // A box that holds parts a screen reader reaches stays in its tree.
    return (
      <span aria-hidden={holdsParts ? undefined : true} data-tip={tip} data-tip-column={column || undefined} className={className} style={style}>
        {children}
      </span>
    );
  }
  return (
    <button
      type="button"
      data-part
      data-tip={tip}
      data-tip-column={column || undefined}
      aria-label={label}
      aria-pressed={chosen}
      tabIndex={stop ? 0 : -1}
      onClick={onChoose}
      className={cn(className, "rounded-[4px] outline-offset-0", chosen ? "bg-selected" : "hover:bg-hover")}
      style={style}
    >
      {children}
    </button>
  );
}

/** The frame of every chart: the sentence for a screen reader, the kind for the check of the views, and the tip of its marks. */
function Chart({ kind, sentence, className, onKeyDown, tipOf, columns = false, children }: { kind: string; sentence: string; className?: string; onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void; tipOf?: (key: string) => Tip | null; columns?: boolean; children: ReactNode }) {
  // A chart of columns sets its tips beside a column, so the column is seen whole; the others above their mark.
  const tips = useChartTip(tipOf, columns ? BESIDE : undefined);
  return (
    <figure
      data-chart={kind}
      aria-label={sentence}
      onKeyDown={(event) => {
        tips.onEscape(event);
        onKeyDown?.(event);
      }}
      {...tips.handlers}
      className={cn("m-0 flex min-w-0 flex-col gap-2", className)}
    >
      <TipContext.Provider value={tips.control}>{children}</TipContext.Provider>
      {tips.layer}
    </figure>
  );
}

/** The labelled round lines of an axis, the zero line stronger, behind a plot that starts after the gutter. */
export function Axis({ axis, label = wholeEuros, children }: { axis: Ticks; label?: (tick: number) => string; children: ReactNode }) {
  return (
    <div className="relative h-full min-h-0">
      <div data-axis aria-hidden className="pointer-events-none absolute inset-0">
        {axis.ticks.map((tick) => (
          <div key={tick} className={cn("absolute right-0 left-0 border-t", tick === 0 ? "border-line-strong" : "border-line")} style={{ bottom: pct(share(tick, axis)) }}>
            <span className="absolute left-0 -translate-y-1/2 bg-surface pr-2 text-[11px] leading-[14px] text-fg-muted tabular-nums">{label(tick)}</span>
          </div>
        ))}
      </div>
      <div className="absolute inset-y-0 right-0" style={{ left: GUTTER }}>
        {children}
      </div>
    </div>
  );
}

/** The labels under the columns, every `every`-th shown, at the place of their column. */
function ColumnLabels({ labels, every, chosen }: { labels: string[]; every: number; chosen?: number | null }) {
  return (
    <div aria-hidden className="flex" style={{ marginLeft: GUTTER }}>
      {labels.map((label, at) => (
        <span key={`${label}-${at}`} className={cn("min-w-0 flex-1 truncate text-center text-[11px] leading-[14px] tabular-nums", chosen === at ? "font-semibold text-fg" : "text-fg-muted")}>
          {at % every === 0 ? label : ""}
        </span>
      ))}
    </div>
  );
}

/** Swatches with names. A view may set the list of its categories beside the chart instead, with the same swatches. */
export function ChartLegend({ entries }: { entries: { name: string; color: string; line?: boolean }[] }) {
  return (
    <div aria-hidden className="flex flex-wrap gap-x-3.5 gap-y-1 text-small text-fg-muted">
      {entries.map((entry) => (
        <span key={entry.name} className="inline-flex items-center gap-1.5">
          <span className={entry.line ? "h-[3px] w-4 rounded-full" : "size-[9px] rounded-[2px]"} style={{ background: entry.color }} />
          {entry.name}
        </span>
      ))}
    </div>
  );
}

/** `full` names the column in its tip where the label under it is short ("Jan" for "Januar 2026"). */
export type StackColumn = { label: string; full?: string; parts: number[]; income?: number | null };

/** Stacked bars: each column the categories in the order of the ramp, the income of the column as a green mark. With
 *  `onChoosePart` each part of a stack leads to its own bookings, a column and its category. */
export function StackedBars({ title, categories, columns, chosen = null, onChoose, onChoosePart, height = 220, legend = true, every, unit = "cents" }: { title: string; categories: string[]; columns: StackColumn[]; chosen?: number | null; onChoose?: (column: number) => void; onChoosePart?: (column: number, part: number) => void; height?: number; legend?: boolean; every?: number; unit?: "cents" | "count" }) {
  // Counts, such as documents that came in, stand on an axis of whole numbers: the geometry takes them as hundredths.
  const scale = unit === "count" ? 100 : 1;
  const euros = unit === "count" ? (value: number) => `${Math.round(value / scale).toLocaleString("de-DE")}` : eurosOf;
  columns = scale === 1 ? columns : columns.map((column) => ({ ...column, parts: column.parts.map((part) => part * scale), income: column.income == null ? column.income : column.income * scale }));
  const totals = columns.map((column) => column.parts.reduce((sum, cents) => sum + Math.max(0, cents), 0));
  const axis = axisTicks([...totals, ...columns.map((column) => column.income ?? 0)]);
  const hasIncome = columns.some((column) => (column.income ?? 0) > 0);
  const describe = (column: StackColumn, at: number) =>
    [`${column.label}: ${euros(totals[at] ?? 0)}`, ...column.parts.flatMap((cents, index) => (cents > 0 ? [`${categories[index] ?? ""} ${euros(cents)}`] : [])), ...(column.income ? [`Einnahmen ${euros(column.income)}`] : [])].join(", ");
  // "c:<column>" is a whole column, "s:<column>:<part>" one part of its stack.
  const tipOf = (key: string) => {
    const [kind = "", columnAt = "", partAt = ""] = key.split(":");
    const column = columns[Number(columnAt)];
    if (!column) return null;
    const name = column.full ?? column.label;
    const total = totals[Number(columnAt)] ?? 0;
    if (kind === "c") return stackColumnTip(name, categories, column.parts, total, column.income, euros);
    const index = Number(partAt);
    return stackPartTip(name, categories[index] ?? "", index, column.parts[index] ?? 0, total, euros);
  };
  return (
    <Chart kind="stacked" sentence={columnsSentence(title, columns.map((column, at) => ({ label: column.label, cents: totals[at] ?? 0 })), euros)} onKeyDown={(onChoose ?? onChoosePart) && ((event) => moveFocus(event))} tipOf={tipOf} columns>
      {legend && <ChartLegend entries={[...categories.map((name, index) => ({ name, color: rampColor(index) })), ...(hasIncome ? [{ name: "Einnahmen", color: "var(--ok)", line: true }] : [])]} />}
      <div className="pt-2" style={{ height }}>
        <Axis axis={axis} label={unit === "count" ? euros : undefined}>
          <div className="flex h-full">
            {columns.map((column, at) => (
              <Part key={`${column.label}-${at}`} label={describe(column, at)} tip={`c:${at}`} column chosen={chosen === at} onChoose={onChoosePart ? undefined : onChoose && (() => onChoose(at))} holdsParts={Boolean(onChoosePart)} stop={at === (chosen ?? 0)} className="relative block h-full min-w-0 flex-1">
                <span className="absolute inset-y-0 left-1/2 w-[60%] max-w-10 -translate-x-1/2">
                  {stack(column.parts, axis).map((part, order, parts) => {
                    const style = { bottom: order === 0 ? pct(part.bottom) : `calc(${pct(part.bottom)} + 2px)`, height: order === 0 ? pct(part.height) : `max(1px, calc(${pct(part.height)} - 2px))`, background: rampColor(part.index) };
                    const shape = cn("absolute inset-x-0", order === 0 && "rounded-b-[2px]", order === parts.length - 1 ? "rounded-t-[5px]" : "rounded-t-[2px]");
                    const words = `${column.label}, ${categories[part.index] ?? ""}: ${euros(column.parts[part.index] ?? 0)}`;
                    return onChoosePart ? (
                      <button key={part.index} type="button" data-part data-tip={`s:${at}:${part.index}`} aria-label={words} tabIndex={at === (chosen ?? 0) && order === 0 ? 0 : -1} onClick={() => onChoosePart(at, part.index)} className={cn(shape, "outline-offset-1 hover:brightness-125")} style={style} />
                    ) : (
                      <span key={part.index} className={shape} style={style} />
                    );
                  })}
                  {(column.income ?? 0) > 0 && <span className="absolute -inset-x-1.5 h-[3px] translate-y-1/2 rounded-full bg-ok" style={{ bottom: pct(share(column.income ?? 0, axis)) }} />}
                </span>
              </Part>
            ))}
          </div>
        </Axis>
      </div>
      <ColumnLabels labels={columns.map((column) => column.label)} every={every ?? labelEvery(columns.length)} chosen={chosen} />
    </Chart>
  );
}

/** Two series side by side in each column on one axis, such as this year and the year before. */
export function PairedBars({ title, names, columns, chosen = null, onChoose, height = 200, legend = true }: { title: string; names: [string, string]; columns: { label: string; full?: string; a: number; b: number }[]; chosen?: number | null; onChoose?: (column: number) => void; height?: number; legend?: boolean }) {
  const axis = axisTicks(columns.flatMap((column) => [column.a, column.b]));
  const zero = share(0, axis);
  const bar = (cents: number, color: string) => {
    const at = share(cents, axis);
    return <span className="relative block h-full w-[30%] max-w-3.5"><span className={cn("absolute inset-x-0", cents >= 0 ? "rounded-t-[4px] rounded-b-[1px]" : "rounded-b-[4px] rounded-t-[1px]")} style={{ bottom: pct(Math.min(zero, at)), height: pct(Math.abs(at - zero)), background: color }} /></span>;
  };
  return (
    <Chart
      kind="paired"
      columns
      sentence={pairedSentence(title, names, columns)}
      onKeyDown={onChoose && ((event) => moveFocus(event))}
      tipOf={(key) => {
        const column = columns[Number(key)];
        return column ? pairedTip(column.full ?? column.label, names, column.a, column.b) : null;
      }}
    >
      {legend && <ChartLegend entries={[{ name: names[0], color: rampColor(0) }, { name: names[1], color: rampColor(3) }]} />}
      <div className="pt-2" style={{ height }}>
        <Axis axis={axis}>
          <div className="flex h-full">
            {columns.map((column, at) => (
              <Part key={`${column.label}-${at}`} label={`${column.label}: ${names[0]} ${euros(column.a)}, ${names[1]} ${euros(column.b)}`} tip={String(at)} chosen={chosen === at} onChoose={onChoose && (() => onChoose(at))} stop={at === (chosen ?? 0)} className="flex h-full min-w-0 flex-1 justify-center gap-[3px]">
                {bar(column.a, rampColor(0))}
                {bar(column.b, rampColor(3))}
              </Part>
            ))}
          </div>
        </Axis>
      </div>
      <ColumnLabels labels={columns.map((column) => column.label)} every={labelEvery(columns.length)} chosen={chosen} />
    </Chart>
  );
}

/** A course over time: a line with a soft area under it, the last point marked, on an axis. Each point tells its value
 *  in a tip, found by the pointer along the line or by the arrow keys; `name` says what the value is, `full` the day. */
export function AreaLine({ title, points, height = 200, every, name = "Stand" }: { title: string; points: { label: string; full?: string; cents: number }[]; height?: number; every?: number; name?: string }) {
  const values = points.map((point) => point.cents);
  const axis = axisTicks(values);
  const { line, area } = coursePath(values, 1000, 300, axis);
  const last = points.at(-1);
  const named = points.map((point) => ({ label: point.full ?? point.label, cents: point.cents }));
  return (
    <Chart kind="line" sentence={courseSentence(title, points)} tipOf={(key) => pointTip(named, Number(key), name)}>
      <div className="pt-2" style={{ height }}>
        <Axis axis={axis}>
          <svg aria-hidden viewBox="0 0 1000 300" preserveAspectRatio="none" className="absolute inset-0 size-full overflow-visible">
            <path d={area} fill="var(--cat-1)" fillOpacity={0.07} />
            <path d={line} fill="none" stroke="var(--cat-1)" strokeWidth={1.5} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
          </svg>
          {/* A line of one value has its point in the middle, and its dot stands on it (#135). */}
          {last && <span aria-hidden className="absolute size-2 -translate-x-1/2 translate-y-1/2 rounded-full bg-cat-1 ring-2 ring-surface" style={{ left: points.length > 1 ? "100%" : "50%", bottom: pct(share(last.cents, axis)) }} />}
          {points.length > 0 && <LinePoints title={title} points={named} axis={axis} name={name} />}
        </Axis>
      </div>
      <div aria-hidden className="flex justify-between text-[11px] leading-[14px] text-fg-muted tabular-nums" style={{ marginLeft: GUTTER }}>
        {points.map((point, at) => (at % (every ?? labelEvery(points.length, 8)) === 0 || at === points.length - 1 ? <span key={`${point.label}-${at}`}>{point.label}</span> : null))}
      </div>
    </Chart>
  );
}

/**
 * The points of a line for the pointer and the keys: the point nearest the pointer, or the one the arrows move to,
 * gets a dot and its tip. One stop for the keyboard, a slider of the points for a screen reader, which reads the tip.
 */
function LinePoints({ title, points, axis, name }: { title: string; points: { label: string; cents: number }[]; axis: Ticks; name: string }) {
  const tips = useContext(TipContext);
  const [active, setActive] = useState<number | null>(null);
  const byKeys = useRef(false);
  const dot = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    if (active !== null && dot.current) tips?.show(dot.current, String(active), byKeys.current);
  }, [active, tips]);
  const lastAt = points.length - 1;
  const x = (at: number) => (points.length > 1 ? at / lastAt : 0.5);
  const nearest = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    return Math.min(lastAt, Math.max(0, Math.round(((event.clientX - box.left) / Math.max(1, box.width)) * lastAt)));
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const now = active ?? lastAt;
    const next = ({ ArrowLeft: now - 1, ArrowRight: now + 1, ArrowDown: now - 1, ArrowUp: now + 1, Home: 0, End: lastAt, PageUp: now - 7, PageDown: now + 7 } as Record<string, number>)[event.key];
    if (event.key === "Escape") setActive(null);
    if (next === undefined) return;
    event.preventDefault();
    byKeys.current = true;
    setActive(Math.min(lastAt, Math.max(0, next)));
  };
  const point = active === null ? undefined : points[active];
  const told = pointTip(points, active ?? lastAt, name);
  return (
    <div
      data-tip-area
      role="slider"
      tabIndex={0}
      aria-label={`${title}, Punkte`}
      aria-valuemin={0}
      aria-valuemax={lastAt}
      aria-valuenow={active ?? lastAt}
      aria-valuetext={told ? tipText(told) : undefined}
      onPointerMove={(event) => {
        byKeys.current = false;
        setActive(nearest(event));
      }}
      onPointerLeave={() => setActive(null)}
      onFocus={() => {
        byKeys.current = true;
        setActive((now) => now ?? lastAt);
      }}
      onBlur={() => setActive(null)}
      onKeyDown={onKeyDown}
      className="absolute inset-0 rounded-[4px]"
    >
      {point && active !== null && <span ref={dot} aria-hidden className="pointer-events-none absolute size-2.5 -translate-x-1/2 translate-y-1/2 rounded-full bg-cat-1 ring-2 ring-surface" style={{ left: pct(x(active)), bottom: pct(share(point.cents, axis)) }} />}
    </div>
  );
}

/** The small course beside a key figure: the shape of the months, no axis, its figures in the sentence. */
export function Course({ title, values, labels, width = 96, height = 34, hidden = false }: { title: string; values: number[]; labels?: string[]; width?: number; height?: number; hidden?: boolean }) {
  const { line, area } = coursePath(values, width, height - 4);
  const sentence = courseSentence(title, values.map((cents, at) => ({ label: labels?.[at] ?? String(at + 1), cents })));
  return (
    <svg data-chart="course" role={hidden ? undefined : "img"} aria-hidden={hidden || undefined} aria-label={hidden ? undefined : sentence} width={width} height={height} viewBox={`0 -2 ${width} ${height}`} className="flex-none overflow-visible">
      <path d={area} fill="var(--cat-3)" fillOpacity={0.14} />
      <path d={line} fill="none" stroke="var(--cat-3)" strokeWidth={1.5} strokeLinejoin="round" strokeLinecap="round" />
    </svg>
  );
}

export type Change = { text: string; tone: "better" | "worse" | "same" };
const TONE = { better: { color: "text-ok", word: "besser" }, worse: { color: "text-danger", word: "schlechter" }, same: { color: "text-fg-muted", word: "gleich" } } as const;

/** The mark of a change: green for better, red for worse, its words for a screen reader too. */
export function ChangeMark({ change }: { change: Change }) {
  const tone = TONE[change.tone];
  return (
    <span aria-label={`${change.text}, ${tone.word}`} className={cn("inline-block rounded-full bg-hover px-2 text-small leading-[18px] font-medium whitespace-nowrap tabular-nums", tone.color)}>
      {change.text}
    </span>
  );
}

export type KeyFigure = { label: string; value: string; change?: Change; note?: string; course?: number[]; courseLabels?: string[]; /** Leads nowhere, so it is no button (#135). */ inert?: boolean };

/** The band of key figures: each its value and the mark of its change, from M on with the course of its months. */
export function FigureBand({ figures, step, onChoose }: { figures: KeyFigure[]; step: Step; onChoose?: (figure: number) => void }) {
  const wide = atLeast(step, "M");
  return (
    <div role="group" aria-label="Kennzahlen" className="grid min-w-0" style={{ gridTemplateColumns: `repeat(${figures.length}, minmax(0, 1fr))` }}>
      {figures.map((figure, at) => {
        const choosable = onChoose && !figure.inert;
        const Box = choosable ? "button" : "div";
        return (
        <Box key={figure.label} {...(choosable ? { type: "button" as const, onClick: () => onChoose(at) } : {})} className={cn("flex min-w-0 items-end justify-between gap-4 text-left", wide ? "px-6 py-[18px]" : "px-4 py-3.5", at > 0 && "border-l border-line", choosable && "transition-quick hover:bg-hover")}>
          <div className="min-w-0">
            <div className="truncate text-small text-fg-muted">{figure.label}</div>
            <div className={cn("font-semibold tracking-tight whitespace-nowrap tabular-nums", wide ? "my-0.5 text-[30px] leading-9" : "text-[22px] leading-[30px]")}>{figure.value}</div>
            {(figure.change || figure.note) && (
              <div className="flex min-w-0 items-center gap-1.5">
                {figure.change && <ChangeMark change={figure.change} />}
                {figure.note && <span className="truncate text-small text-fg-muted">{figure.note}</span>}
              </div>
            )}
          </div>
          {wide && figure.course && figure.course.length > 1 && <Course title={figure.label} values={figure.course} labels={figure.courseLabels} hidden />}
        </Box>
        );
      })}
    </div>
  );
}

/** The grid of category by month: one row per category, a cell per column in the gray of its share, the scale under it. */
export function CategoryGrid({ title, columns, rows, onChoose, chosen = null, figures = true }: { title: string; columns: string[]; rows: { name: string; values: (number | null)[] }[]; onChoose?: (row: number, column: number) => void; chosen?: [number, number] | null; figures?: boolean }) {
  const largest = Math.max(0, ...rows.flatMap((row) => row.values.map((cents) => cents ?? 0)));
  const template = { gridTemplateColumns: `minmax(7rem, 11rem) repeat(${columns.length}, minmax(0, 1fr))` };
  return (
    <Chart
      kind="grid"
      sentence={gridSentence(title, rows, columns)}
      onKeyDown={onChoose && ((event) => moveFocus(event, columns.length))}
      tipOf={(key) => {
        const [rowAt = -1, at = -1] = key.split(":").map(Number);
        const row = rows[rowAt];
        if (!row) return null;
        const level = heatLevel(row.values[at] ?? null, largest);
        return cellTip(row.name, columns, row.values, at, level === null ? undefined : rampColor(level - 1));
      }}
    >
      <div className="grid gap-[3px]" style={template}>
        <span aria-hidden className="text-[11px] leading-[14px] text-fg-muted">in Euro</span>
        {columns.map((column, at) => (
          <span key={`${column}-${at}`} aria-hidden className="truncate text-center text-[11px] leading-[14px] text-fg-muted">
            {column}
          </span>
        ))}
        {rows.map((row, rowAt) => [
          <span key={row.name} aria-hidden className="flex items-center truncate text-small">
            {row.name}
          </span>,
          ...columns.map((column, at) => {
            const cents = row.values[at] ?? null;
            const level = heatLevel(cents, largest);
            return (
              <Part
                key={`${row.name}-${column}-${at}`}
                label={`${row.name}, ${column}: ${cents === null || cents === 0 ? "nichts" : euros(cents)}`}
                tip={`${rowAt}:${at}`}
                chosen={chosen?.[0] === rowAt && chosen[1] === at}
                onChoose={onChoose && (() => onChoose(rowAt, at))}
                stop={chosen ? chosen[0] === rowAt && chosen[1] === at : rowAt === 0 && at === 0}
                className={cn("flex h-7 min-w-0 items-center justify-center rounded-[3px] text-[11px] tabular-nums", level === null && "shadow-[inset_0_0_0_1px_var(--line)]")}
                style={level === null ? undefined : { background: rampColor(level - 1), color: heatText(level) }}
              >
                {figures && level !== null && cents !== null ? Math.round(cents / 100).toLocaleString("de-DE") : null}
              </Part>
            );
          }),
        ])}
      </div>
      <div data-axis aria-hidden className="flex items-center gap-2 text-[11px] leading-[14px] text-fg-muted tabular-nums">
        <span>weniger</span>
        {[6, 5, 4, 3, 2, 1].map((level) => (
          <span key={level} className="h-2.5 w-6 rounded-[2px]" style={{ background: rampColor(level - 1) }} />
        ))}
        <span>bis {wholeEuros(largest)}</span>
      </div>
    </Chart>
  );
}

/** The bridge from balance to balance: the first balance, each step floating from where the one before ended, the last. */
export function Bridge({ title, start, steps, end, height = 240, onChoose, chosen = null }: { title: string; start: { label: string; cents: number }; steps: { name: string; cents: number }[]; end: { label: string; cents: number }; height?: number; onChoose?: (step: number) => void; chosen?: number | null }) {
  const spans = bridge(start.cents, steps.map((one) => one.cents), end.cents);
  const axis = axisTicks(spans.flatMap((span) => [span.from, span.to]));
  let outs = 0;
  const columns = [
    { label: start.label, cents: start.cents, color: rampColor(3), step: null },
    ...steps.map((one, at) => ({ label: one.name, cents: one.cents, color: one.cents >= 0 ? "var(--ok)" : rampColor(outs++), step: at })),
    { label: end.label, cents: end.cents, color: rampColor(3), step: null },
  ];
  return (
    <Chart
      kind="bridge"
      columns
      sentence={bridgeSentence(title, start, steps, end)}
      onKeyDown={onChoose && ((event) => moveFocus(event))}
      tipOf={(key) => {
        const column = columns[Number(key)];
        return column ? bridgeTip(column.label, column.cents, spans[Number(key)] ?? { from: 0, to: 0 }, column.step !== null, column.color) : null;
      }}
    >
      <div className="pt-2" style={{ height }}>
        <Axis axis={axis}>
          <div className="flex h-full">
            {columns.map((column, at) => {
              const span = spans[at] ?? { from: 0, to: 0 };
              const low = share(Math.min(span.from, span.to), axis);
              const high = share(Math.max(span.from, span.to), axis);
              const label = `${column.label}: ${column.step === null ? euros(column.cents) : euros(column.cents, true)}`;
              const inner = (
                <>
                  <span className="absolute left-1/2 w-[64%] max-w-16 -translate-x-1/2 rounded-[3px]" style={{ bottom: pct(low), height: `max(2px, ${pct(high - low)})`, background: column.color }} />
                  {at < columns.length - 1 && <span className="absolute right-0 left-[82%] border-t border-dashed border-line-strong" style={{ bottom: pct(share(span.to, axis)) }} />}
                </>
              );
              return column.step === null || !onChoose ? (
                <span key={`${column.label}-${at}`} aria-hidden data-tip={String(at)} className="relative block h-full min-w-0 flex-1">
                  {inner}
                </span>
              ) : (
                <Part key={`${column.label}-${at}`} label={label} tip={String(at)} chosen={chosen === column.step} onChoose={() => onChoose(column.step ?? 0)} stop={column.step === (chosen ?? 0)} className="relative block h-full min-w-0 flex-1">
                  {inner}
                </Part>
              );
            })}
          </div>
        </Axis>
      </div>
      <div aria-hidden className="flex" style={{ marginLeft: GUTTER }}>
        {columns.map((column, at) => (
          <span key={`${column.label}-${at}`} className="flex min-w-0 flex-1 flex-col items-center text-center text-[11px] leading-[14px]">
            <span className="w-full truncate text-fg-muted">{column.label}</span>
            <span className="w-full truncate tabular-nums">{column.step === null ? wholeEuros(column.cents) : `${column.cents >= 0 ? "+" : ""}${wholeEuros(column.cents)}`}</span>
          </span>
        ))}
      </div>
    </Chart>
  );
}

export type MonthState = "paid" | "changed" | "open" | "overdue" | "none";
const MONTH_STATE: Record<MonthState, { word: string; dot: string }> = {
  paid: { word: "gebucht", dot: "bg-cat-3" },
  changed: { word: "Betrag geändert", dot: "bg-warn" },
  open: { word: "noch offen", dot: "shadow-[inset_0_0_0_1px_var(--line-strong)]" },
  overdue: { word: "überfällig", dot: "bg-danger" },
  none: { word: "keine Zahlung erwartet", dot: "" },
};

/** The row of months of a recurring payment: a dot per month, gray when booked, yellow when the amount changed. */
export function MonthDots({ title, months, onChoose, chosen = null }: { title: string; months: { label: string; state: MonthState; cents?: number | null }[]; onChoose?: (month: number) => void; chosen?: number | null }) {
  const counts = (Object.keys(MONTH_STATE) as MonthState[]).flatMap((state) => {
    const count = months.filter((month) => month.state === state).length;
    return state === "none" || count === 0 ? [] : [`${count} ${MONTH_STATE[state].word}`];
  });
  return (
    <Chart
      kind="months"
      sentence={`${title}, ${months.length} Monate: ${counts.join(", ") || "keine Zahlung"}.`}
      onKeyDown={onChoose && ((event) => moveFocus(event))}
      tipOf={(key) => {
        const month = months[Number(key)];
        return month ? monthTip(`${title}, ${month.label}`, MONTH_STATE[month.state].word, month.cents) : null;
      }}
    >
      <div className="flex min-w-0 justify-between gap-px">
        {months.map((month, at) => (
          <Part
            key={`${month.label}-${at}`}
            label={`${month.label}: ${MONTH_STATE[month.state].word}${month.cents ? ` ${euros(month.cents)}` : ""}`}
            tip={String(at)}
            chosen={chosen === at}
            onChoose={onChoose && (() => onChoose(at))}
            stop={at === (chosen ?? 0)}
            className="flex h-5 max-w-5 min-w-0 flex-1 items-center justify-center"
          >
            {month.state !== "none" && <span className={cn("size-2 rounded-full", MONTH_STATE[month.state].dot)} />}
          </Part>
        ))}
      </div>
    </Chart>
  );
}

/** The legend of the rows of months, set once under a table of recurring payments. */
export function MonthDotsLegend() {
  return <ChartLegend entries={[{ name: MONTH_STATE.paid.word, color: "var(--cat-3)" }, { name: MONTH_STATE.changed.word, color: "var(--warn)" }, { name: MONTH_STATE.overdue.word, color: "var(--danger)" }]} />;
}

/** The strip of days: money out per day as a slim bar on a short axis, a day with money in underlaid in green. */
export function DayStrip({ title, days, height = 72, onChoose, chosen = null }: { title: string; days: { label: string; full?: string; out: number; income: number }[]; height?: number; onChoose?: (day: number) => void; chosen?: number | null }) {
  const axis = axisTicks(days.map((day) => day.out), 1);
  const incomeDays = days.filter((day) => day.income > 0).length;
  const sentence = `${columnsSentence(`${title}, Ausgaben je Tag`, days.map((day) => ({ label: day.label, cents: day.out }))).slice(0, -1)}, Eingänge an ${incomeDays} ${incomeDays === 1 ? "Tag" : "Tagen"}.`;
  return (
    <Chart
      kind="days"
      columns
      sentence={sentence}
      onKeyDown={onChoose && ((event) => moveFocus(event))}
      tipOf={(key) => {
        const one = days[Number(key)];
        return one ? dayTip(one.full ?? one.label, one.out, one.income) : null;
      }}
    >
      <div className="pt-2" style={{ height }}>
        <Axis axis={axis}>
          <div className="flex h-full">
            {days.map((day, at) => (
              <Part
                key={`${day.label}-${at}`}
                label={`${day.label}: Ausgaben ${euros(day.out)}${day.income > 0 ? `, Eingänge ${euros(day.income)}` : ""}`}
                tip={String(at)}
                chosen={chosen === at}
                onChoose={onChoose && (() => onChoose(at))}
                stop={at === (chosen ?? 0)}
                className="relative block h-full min-w-0 flex-1 rounded-[1px]"
              >
                {day.income > 0 && <span className="absolute inset-x-[10%] inset-y-0 rounded-[1px] bg-ok opacity-30" />}
                {day.out > 0 && <span className="absolute bottom-0 left-1/2 w-[70%] max-w-2 -translate-x-1/2 rounded-t-[1px] bg-cat-3" style={{ height: `max(1px, ${pct(share(day.out, axis))})` }} />}
              </Part>
            ))}
          </div>
        </Axis>
      </div>
      <ColumnLabels labels={days.map((day) => day.label)} every={labelEvery(days.length, 8)} chosen={chosen} />
    </Chart>
  );
}
