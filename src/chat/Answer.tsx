import { Fragment, type ReactNode, useEffect, useState } from "react";
import type { ChatMessageRow, ChatPart, Depth } from "../bindings";
import type { BookingJump } from "../navigation";
import { AnimatePresence, Button, Icon, PlainList, PlainTable, type Step, cn, m, quick } from "../ui";
import { BreakdownCard, openSource, useBreakdown } from "./Breakdown";
import { type Mark, type MarkedPart, groupMarks, isProved, partsWithMarks } from "./panes";
import { useCopy } from "./useChat";
import { TimeStrip, Way, amountsWord } from "./Way";
import { seconds, timeParts, wayOfAnswer, wholeMs, withAmounts } from "./wayLines";

const MARK_CLASS = "mx-0.5 inline-flex h-5 max-w-48 items-center gap-1 rounded-full bg-canvas px-1.5 align-middle text-[11px] text-fg-muted shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:text-fg";
/** A question offered to click: a starter of an empty chat or a choice of an answer that asks back. */
export const OFFERED_CLASS = "self-start rounded-full bg-surface px-3.5 py-1.5 text-left shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:bg-hover";

/** The depth an answer was given at, as its folded way names it: nothing for "Knapp", which every answer was before. */
const DEPTH_WORDS: Record<Depth, string> = { brief: "", detailed: "ausführlich", thorough: "gründlich" };

/** Where a click on an answer leads: a document, a booking, or bookings in "Umsätze". */
export type Jumps = { onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void; onBookings: (jump: BookingJump) => void };

export function Question({ text }: { text: string }) {
  return <p className="max-w-[80%] self-end rounded-[14px] bg-selected px-3.5 py-2 whitespace-pre-wrap">{text}</p>;
}


type AnswerProps = Jumps & {
  message: ChatMessageRow;
  /** Its way stands unfolded while its "Aufstellung" stands open beside the talk. */
  unfolded: boolean;
  step: Step;
  /** It just took the place of the text the model wrote while it ran. */
  fresh?: boolean;
  card: boolean;
  onBreakdown: (index: number) => void;
  onAgain: () => void;
  /** Asks a choice of an answer that asks back as the next question. */
  onChoose: (choice: string) => void;
};

export function Answer(props: AnswerProps) {
  const { message, unfolded, card, onBreakdown, onAgain, step } = props;
  const wide = step === "L" || step === "XL";
  const [wayOpen, setWayOpen] = useState(wide || unfolded);
  const [below, setBelow] = useState<"checked" | "replaced" | null>(wide ? "checked" : null);
  const { copied, copy } = useCopy();
  useEffect(() => setWayOpen(wide || unfolded), [wide, unfolded]);
  useEffect(() => setBelow(wide ? "checked" : null), [wide]);
  const unfold = (what: "checked" | "replaced") => setBelow(below === what ? null : what);
  const lines = wayOfAnswer(message);
  return (
    <div className="flex min-w-0 flex-col gap-2" aria-label={`Antwort, ${message.checked} ${amountsWord(message.checked)} geprüft`}>
      {lines.length > 0 ? keptWay(props, wayOpen, () => setWayOpen(!wayOpen)) : message.inPlaceOf && <span className="text-small text-fg-muted">{writtenBy(message)}</span>}
      <m.div initial={props.fresh && message.way.replaced.length > 0 ? { opacity: 0 } : false} animate={{ opacity: 1 }} transition={quick} className="flex min-w-0 flex-col gap-2">
        {answerParts(message, props)}
      </m.div>
      {message.choices.length > 0 && choiceButtons(message.choices, props.onChoose)}
      {message.breakdowns > 0 &&
        Array.from({ length: message.breakdowns }, (_, index) =>
          card ? <AnswerCard key={index} messageId={message.id} index={index} onOpen={() => onBreakdown(index)} /> : (
            <Button key={index} size="small" kind="plain" className="self-start" onClick={() => onBreakdown(index)}>
              Aufstellung zeigen
              <Icon name="chevronRight" size={14} />
            </Button>
          ),
        )}
      <div className="flex items-center gap-1 text-small text-fg-muted">
        <Button size="small" kind="plain" onClick={() => copy(message.text)}>
          {copied ? "Kopiert" : "Kopieren"}
        </Button>
        <Button size="small" kind="plain" onClick={onAgain}>
          Neu fragen
        </Button>
        <span className="ml-auto flex items-center gap-3">
          {message.way.replaced.length > 0 && <Unfolds dot="bg-danger" words={`Ersetzt · ${message.way.replaced.length} ${amountsWord(message.way.replaced.length)} ohne Abfrage`} open={below === "replaced"} onOpen={() => unfold("replaced")} />}
          {message.checked > 0 && <Unfolds dot="bg-ok" words={`${message.checked} ${amountsWord(message.checked)} geprüft`} open={below === "checked"} onOpen={() => unfold("checked")} />}
        </span>
      </div>
      {below === "checked" && message.checked > 0 && checkedList(message)}
      {below === "replaced" && <p className="text-small text-fg-muted">{message.way.replaced.join(" · ")}</p>}
    </div>
  );
}

/** The parts of the answer in order, an answer kept before it had parts as its text. */
function answerParts(message: ChatMessageRow, jumps: Jumps) {
  const parts: ChatPart[] = message.parts.length > 0 ? message.parts : [{ kind: "text", text: message.text }];
  const marked = partsWithMarks(parts, message.proofs, message.sources.length);
  const marksOf = (marks: number[]) => groupMarks(marks, message.sources).map((one) => sourceMark(one, message, jumps));
  return (
    <>
      {marked.parts.map((part, at) => partView(part, at, marksOf, (text) => checkedIn(text, message.proofs)))}
      {marked.rest.length > 0 && <p>{marksOf(marked.rest)}</p>}
    </>
  );
}

/** A text with each amount the check proved in bold. */
function checkedIn(text: string, proofs: ChatMessageRow["proofs"]): ReactNode {
  return withAmounts(text).map((piece, at) => (piece.amount && isProved(piece.text, proofs) ? <strong key={at} className="font-semibold tabular-nums">{piece.text}</strong> : piece.text));
}

function partView(part: MarkedPart, at: number, marksOf: (marks: number[]) => ReactNode, checked: (text: string) => ReactNode) {
  if (part.kind === "text") {
    return (
      <p key={at} className="whitespace-pre-wrap">
        {part.sentences.map((sentence, index) => (
          <span key={index}>
            {checked(sentence.text)}
            {marksOf(sentence.marks)}
          </span>
        ))}
      </p>
    );
  }
  if (part.kind === "list") {
    return (
      <PlainList
        key={at}
        items={part.items.map((item, index) => (
          <Fragment key={index}>
            {checked(item.text)}
            {marksOf(item.marks)}
          </Fragment>
        ))}
      />
    );
  }
  const marked = part.rows.some((row) => row.marks.length > 0);
  return <PlainTable key={at} columns={part.columns} rows={part.rows.map((row) => row.cells)} amounts={part.amounts} extra={marked ? { label: "Quellen", cells: part.rows.map((row) => marksOf(row.marks)) } : undefined} />;
}

/** The choices of an answer that asks back, each asked as the next question by a click. */
function choiceButtons(choices: string[], onChoose: (choice: string) => void) {
  return (
    <div role="group" aria-label="Zur Auswahl" className="flex flex-col gap-2">
      {choices.map((choice) => (
        <button key={choice} type="button" onClick={() => onChoose(choice)} className={OFFERED_CLASS}>
          {choice}
        </button>
      ))}
    </div>
  );
}

/** The way kept with an answer: one line with its steps and its time that unfolds it, the strip of the time above it at XL. */
function keptWay(props: AnswerProps, open: boolean, onToggle: () => void) {
  const { message, step } = props;
  const count = message.steps.length;
  const model = message.steps.reduce((sum, one) => sum + one.modelMs, 0);
  const archive = message.steps.reduce((sum, one) => sum + one.ms, 0);
  const time = step === "S" || step === "M" ? seconds(wholeMs(message)) : `Modell ${seconds(wholeMs(message) - archive - (message.way.loadedMs ?? 0))} · Archiv ${seconds(archive)}`;
  const words = [count > 0 ? `${count} ${count === 1 ? "Schritt" : "Schritte"}` : "Gedacht", model + archive > 0 || message.way.ms > 0 ? time : "", message.way.depth ? DEPTH_WORDS[message.way.depth] : "", message.model ? writtenBy(message) : ""].filter(Boolean).join(" · ");
  return (
    <div className="flex flex-col gap-2">
      {open && step === "XL" && <TimeStrip parts={timeParts(message.way.loadedMs ?? null, message.steps, wholeMs(message))} />}
      <button type="button" aria-expanded={open} onClick={onToggle} className="inline-flex items-center gap-1.5 self-start text-small text-fg-muted transition-quick hover:text-fg">
        <Icon name={open ? "chevronDown" : "chevronRight"} size={12} />
        {words}
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <m.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={quick} className="overflow-hidden">
            <Way lines={wayOfAnswer(message)} step={step} live={false} onOpenBooking={props.onOpenBooking} onOpenDocument={props.onOpenDocument} onBookings={props.onBookings} />
          </m.div>
        )}
      </AnimatePresence>
    </div>
  );
}

/** Which amount was checked against which step: "498,30 € · Einnahmen und Ausgaben · 2026". */
function checkedList(message: ChatMessageRow) {
  return (
    <ul aria-label="Geprüfte Beträge" className="flex flex-col text-small">
      {message.proofs.map((proof) => {
        const step = typeof proof.step === "number" ? message.steps[proof.step] : undefined;
        return (
          <li key={proof.amount} className="flex h-7 items-center gap-3 border-b border-line last:border-b-0">
            <Icon name="check" size={14} className="text-fg-muted" />
            <span className="w-24 text-right font-medium tabular-nums">{proof.amount.replace(/€$/, " €")}</span>
            <span className="text-fg-muted">{step ? [step.tool, ...step.chips].join(" · ") : "Frühere Frage"}</span>
          </li>
        );
      })}
    </ul>
  );
}

/** A word under the answer that unfolds what stands behind it. */
function Unfolds({ dot, words, open, onOpen }: { dot: string; words: string; open: boolean; onOpen: () => void }) {
  return (
    <button type="button" aria-expanded={open} onClick={onOpen} className="inline-flex items-center gap-1.5 transition-quick hover:text-fg">
      <span className={cn("size-1.5 rounded-full", dot)} />
      {words}
      <Icon name={open ? "chevronDown" : "chevronRight"} size={12} />
    </button>
  );
}

/** The model that wrote the answer, and the chat's own model it stood in for while the archive read. */
export function writtenBy(message: Pick<ChatMessageRow, "model" | "inPlaceOf">): string {
  return message.inPlaceOf ? `${message.model} statt ${message.inPlaceOf}, das Archiv las gerade` : message.model;
}

/** A mark after a sentence, an item or a row: its bookings as one, else the one document or booking. */
function sourceMark(one: Mark, message: ChatMessageRow, jumps: Jumps) {
  if (one.kind === "bookings") {
    const ids = one.ats.flatMap((at) => (typeof message.sources[at]?.booking === "number" ? [message.sources[at]?.booking as number] : []));
    const words = `${ids.length} Buchungen`;
    return (
      <button key={`m${one.ats.join("-")}`} type="button" title={one.ats.map((at) => message.sources[at]?.label ?? "").join(", ")} onClick={() => jumps.onBookings({ bookings: ids, label: `${words} der Antwort` })} className={MARK_CLASS}>
        <Icon name="card" size={11} />
        <span className="truncate">{words}</span>
      </button>
    );
  }
  const source = message.sources[one.at];
  if (!source) return null;
  return (
    <button key={`m${one.at}`} type="button" title={source.label} onClick={() => openSource(source, jumps)} className={MARK_CLASS}>
      <Icon name={typeof source.document === "number" ? "document" : "card"} size={11} />
      <span className="truncate">{source.label}</span>
    </button>
  );
}

function AnswerCard({ messageId, index, onOpen }: { messageId: number; index: number; onOpen: () => void }) {
  const { made } = useBreakdown(messageId, index);
  return made ? <BreakdownCard made={made} onOpen={onOpen} /> : null;
}
