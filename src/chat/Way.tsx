// The way to an answer in the talk (knowledge/decision-views.md, "The way to an answer"): a line per state with its
// mark, its word, what it asked or found and its time, unfolded behind a thin line at its left. The lines and their
// fold after Beautiful UI "Thinking State" and "Tool Chips" (MIT, adapted, knowledge/decision-ui-libraries.md). The
// same piece draws a question that runs and an answer kept.
import { type ReactNode, useState } from "react";
import type { ChatFoundRow, ChatStep } from "../bindings";
import { AnimatePresence, Icon, Spinner, cn, m, quick, type Step } from "../ui";
import type { Jumps } from "./Answer";
import { type TimePart, type WayLine, lastOf, seconds, stepMs } from "./wayLines";

/** How many rows a step shows unfolded at each step of the window. */
const ROWS: Record<Step, number> = { S: 3, M: 5, L: 10, XL: 10 };
const CHIP_CLASS = "rounded-[6px] bg-raised px-1.5 text-[11px] leading-5 text-fg shadow-[inset_0_0_0_1px_var(--line)]";
const TIME_CLASS = "ml-auto shrink-0 pl-3 text-fg-muted tabular-nums";

export const amountsWord = (count: number) => (count === 1 ? "Betrag" : "Beträge");

type WayProps = Pick<Jumps, "onOpenBooking" | "onOpenDocument" | "onBookings"> & { lines: WayLine[]; step: Step; live: boolean };

export function Way({ lines, step, live, ...jumps }: WayProps) {
  const [opened, setOpened] = useState<Record<number, boolean>>({});
  const lastStep = lines.findLastIndex((line) => line.kind === "step");
  // A live step stands open while its rows are the newest thing, at S until the next call, from M on until the text.
  const folds: WayLine["kind"][] = step === "S" ? ["call", "writing", "stopped", "failed"] : ["writing", "stopped", "failed"];
  const newest = live && !lines.slice(lastStep + 1).some((line) => folds.includes(line.kind));
  const wide = step === "L" || step === "XL";
  const shown = lines.filter((line) => step !== "S" || line.kind !== "loading" || line.running);
  return (
    <ol aria-label="Weg zur Antwort" className="flex flex-col gap-1.5 text-small">
      {shown.map((line, at) => {
        const open = opened[at] ?? (wide || (newest && lines.indexOf(line) === lastStep));
        const toggle = () => setOpened({ ...opened, [at]: !open });
        return <li key={at}>{lineView(line, { step, open, toggle, jumps })}</li>;
      })}
    </ol>
  );
}

type LineOf = { step: Step; open: boolean; toggle: () => void; jumps: Pick<Jumps, "onOpenBooking" | "onOpenDocument" | "onBookings"> };

function lineView(line: WayLine, of: LineOf): ReactNode {
  switch (line.kind) {
    case "asked":
      return <Line mark={<Ring />} word="Gefragt" quiet time={seconds(line.ms)} />;
    case "loading":
      return <Line mark={line.running ? <Spinner /> : <Done />} word={line.running ? "Modell lädt" : "Modell geladen"} quiet time={line.ms === null ? undefined : seconds(line.ms)} />;
    case "pondering":
      return <Line mark={<Spinner />} word="Überlegt" quiet time={seconds(line.ms)} />;
    case "thought":
      return thoughtView(line, of);
    case "step":
      return stepView(line.step, of);
    case "call":
      return <Line mark={line.halted ? <Square /> : <Spinner />} word={line.tool} middle={chips(line.chips)} time={line.halted ? "gestoppt" : "läuft"} />;
    case "corrected":
      return (
        <Folding open={of.open} toggle={of.toggle} line={<Line mark={<Dot />} word="Korrigiert" quiet middle={`${line.amounts.length} ${amountsWord(line.amounts.length)} ohne Abfrage`} chevron={of.open} />}>
          <span className="text-fg-muted">{line.amounts.join(" · ")}</span>
        </Folding>
      );
    case "writing":
      return <Line mark={<Spinner />} word="Schreibt" time={seconds(line.ms)} />;
    case "stopped":
      return <Line mark={<Square />} word="Gestoppt" middle={seconds(line.ms)} />;
    case "failed":
      return <Line mark={<Dot />} word={line.text} quiet />;
  }
}

function thoughtView(line: Extract<WayLine, { kind: "thought" }>, of: LineOf) {
  if (line.running) {
    const shown = of.step === "S" ? lastOf(line.text, "sentence") : of.step === "M" ? lastOf(line.text, 2) : line.text;
    return (
      <div className="flex flex-col gap-1">
        <Line mark={<Spinner />} word="Denkt" time={line.ms === null ? undefined : seconds(line.ms)} />
        <Behind>
          <span className="whitespace-pre-wrap text-fg-muted">{shown}</span>
        </Behind>
      </div>
    );
  }
  return (
    <Folding open={of.open} toggle={of.toggle} line={<Line mark={<Done />} word="Gedacht" quiet chevron={of.open} />}>
      <span className="whitespace-pre-wrap text-fg-muted">{line.text}</span>
    </Folding>
  );
}

function stepView(step: ChatStep, of: LineOf) {
  const apart = of.step !== "S";
  const time = apart ? `Modell ${seconds(step.modelMs)} · Archiv ${seconds(step.ms)}` : seconds(stepMs(step));
  const line = <Line mark={<Done />} word={step.tool} middle={apart ? chipsAndFound(step) : step.found} time={time} chevron={step.rows.length > 0 ? of.open : undefined} />;
  if (step.rows.length === 0) return line;
  return (
    <Folding open={of.open} toggle={of.toggle} line={line}>
      {foundRows(step, of)}
    </Folding>
  );
}

function chipsAndFound(step: ChatStep) {
  return (
    <>
      {chips(step.chips)}
      <span className="truncate">{step.found}</span>
    </>
  );
}

function chips(parts: string[]) {
  return parts.map((part) => (
    <span key={part} className={CHIP_CLASS}>
      {part}
    </span>
  ));
}

/** The rows a step found, each opening what it is, and "Alle in „Umsätze“" for every booking it found. */
function foundRows(step: ChatStep, of: LineOf) {
  const rows = step.rows.slice(0, ROWS[of.step]);
  const top = Math.max(...rows.map((row) => row.share ?? 0));
  return (
    <div className="flex flex-col">
      {rows.map((row, at) => (
        <FoundRow key={at} row={row} step={of.step} bars={top > 0 && (of.step === "L" || of.step === "XL")} jumps={of.jumps} />
      ))}
      {step.bookings.length > 0 && (
        <button type="button" onClick={() => of.jumps.onBookings({ bookings: step.bookings, label: `${step.tool} · ${step.chips.join(" · ")}` })} className="self-start pt-1.5 font-medium text-fg transition-quick hover:underline">
          Alle {step.count} in „Umsätze“ ›
        </button>
      )}
    </div>
  );
}

function FoundRow({ row, step, bars, jumps }: { row: ChatFoundRow; step: Step; bars: boolean; jumps: LineOf["jumps"] }) {
  const wide = step === "XL";
  const cells = (
    <>
      {row.day && <span className="w-20 shrink-0 text-fg-muted tabular-nums">{wide ? row.day : row.day.slice(0, 6)}</span>}
      <span className={cn("min-w-0 truncate", bars ? "w-24 shrink-0" : "flex-1")}>{row.label}</span>
      {bars && <Bar share={row.share ?? 0} />}
      {wide && row.category && <span className="w-36 shrink-0 truncate text-fg-muted">{row.category}</span>}
      {wide && row.account && <span className="w-28 shrink-0 truncate text-fg-muted">{row.account}</span>}
      <span className="ml-auto shrink-0 pl-3 font-medium tabular-nums">{row.amount}</span>
    </>
  );
  const rowClass = "flex h-7 items-center gap-3 border-b border-line text-left last:border-b-0";
  const opens = row.booking ?? row.document;
  if (opens === null || opens === undefined) return <div className={rowClass}>{cells}</div>;
  return (
    <button type="button" onClick={() => (row.booking !== null && row.booking !== undefined ? jumps.onOpenBooking(row.booking) : jumps.onOpenDocument(opens))} className={cn(rowClass, "rounded-row transition-quick hover:bg-hover")}>
      {cells}
    </button>
  );
}

function Bar({ share }: { share: number }) {
  return (
    <span className="h-2 flex-1" aria-hidden>
      <span className="block h-full rounded-full bg-line-strong" style={{ width: `${share}%` }} />
    </span>
  );
}

/** A strip of the whole time above the way: the loading framed, the model in gray, the archive in the ink. */
export function TimeStrip({ parts }: { parts: TimePart[] }) {
  if (parts.length === 0) return null;
  const sum = (kind: TimePart["kind"]) => parts.filter((part) => part.kind === kind).reduce((total, part) => total + part.ms, 0);
  const legend: [TimePart["kind"], string][] = [
    ["loading", "Laden"],
    ["model", "Modell"],
    ["archive", "Archiv"],
  ];
  return (
    <div className="flex flex-col gap-1.5 text-small text-fg-muted">
      <div className="flex h-3 gap-0.5" aria-hidden>
        {parts.map((part, at) => (
          <span key={at} className={cn("min-w-1 rounded-[3px]", PART_CLASS[part.kind])} style={{ flexGrow: part.ms }} />
        ))}
      </div>
      <div className="flex gap-4">
        {legend
          .filter(([kind]) => sum(kind) > 0)
          .map(([kind, word]) => (
            <span key={kind} className="inline-flex items-center gap-1.5">
              <span className={cn("size-2.5 rounded-[2px]", PART_CLASS[kind])} />
              {word} {seconds(sum(kind))}
            </span>
          ))}
      </div>
    </div>
  );
}

const PART_CLASS: Record<TimePart["kind"], string> = { loading: "shadow-[inset_0_0_0_1px_var(--line-strong)]", model: "bg-line-strong", archive: "bg-fg" };

type LineProps = { mark: ReactNode; word: string; quiet?: boolean; middle?: ReactNode; time?: string; chevron?: boolean };

/** One line of the way. `chevron` is whether its fold is open, none where it has nothing to fold. */
function Line({ mark, word, quiet, middle, time, chevron }: LineProps) {
  return (
    <span className="flex min-h-6 w-full min-w-0 items-center gap-2">
      <span className="flex w-3.5 shrink-0 justify-center text-fg-muted">{mark}</span>
      <span className={cn("shrink-0", quiet ? "text-fg-muted" : "font-medium")}>{word}</span>
      {middle && <span className="flex min-w-0 items-center gap-1.5 text-fg-muted">{middle}</span>}
      {(time || chevron !== undefined) && (
        <span className={TIME_CLASS}>
          {time}
          {chevron !== undefined && <Icon name={chevron ? "chevronDown" : "chevronRight"} size={12} className="ml-1 inline" />}
        </span>
      )}
    </span>
  );
}

/** A line that folds what stands behind it, by click, Enter and Space. The fold is the height of Motion. */
function Folding({ open, toggle, line, children }: { open: boolean; toggle: () => void; line: ReactNode; children: ReactNode }) {
  return (
    <div className="flex flex-col">
      <button type="button" aria-expanded={open} onClick={toggle} className="w-full rounded-row text-left transition-quick hover:text-fg">
        {line}
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <m.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={quick} className="overflow-hidden">
            <Behind>{children}</Behind>
          </m.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function Behind({ children }: { children: ReactNode }) {
  return <div className="mt-1 ml-[6px] border-l border-line pl-4">{children}</div>;
}

const Done = () => <Icon name="check" size={14} />;
const Ring = () => <span className="block size-2.5 rounded-full shadow-[inset_0_0_0_1.5px_var(--fg-muted)]" />;
const Square = () => <span className="block size-2 rounded-[2px] bg-fg-muted" />;
const Dot = () => <span className="block size-2 rounded-full bg-danger" />;
