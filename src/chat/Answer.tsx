import { Fragment, type ReactNode, useEffect, useState } from "react";
import type { ChatMessageRow, ChatPart, ChatStep } from "../bindings";
import type { BookingJump } from "../navigation";
import { Button, Icon, PlainList, PlainTable } from "../ui";
import { BreakdownCard, openSource, useBreakdown } from "./Breakdown";
import { type Mark, type MarkedPart, groupMarks, partsWithMarks } from "./panes";
import { useCopy } from "./useChat";

const MS_PER_SECOND = 1000;
const MARK_CLASS = "mx-0.5 inline-flex h-5 max-w-48 items-center gap-1 rounded-full bg-canvas px-1.5 align-middle text-[11px] text-fg-muted shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:text-fg";
/** A question offered to click: a starter of an empty chat or a choice of an answer that asks back. */
export const OFFERED_CLASS = "self-start rounded-full bg-surface px-3.5 py-1.5 text-left shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:bg-hover";

/** Where a click on an answer leads: a document, a booking, or bookings in "Umsätze". */
export type Jumps = { onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void; onBookings: (jump: BookingJump) => void };

export function Question({ text }: { text: string }) {
  return <p className="max-w-[80%] self-end rounded-[14px] bg-selected px-3.5 py-2 whitespace-pre-wrap">{text}</p>;
}

/** The lookups of an answer: what each looked up, what it was asked and what it found. */
export function lookupList(steps: ChatStep[], label?: string) {
  return (
    <ol aria-label={label} className="flex flex-col gap-0.5 border-l border-line pl-3 text-small">
      {steps.map((lookup, at) => (
        <li key={at}>
          <span className="font-medium">{lookup.tool}</span>
          <span className="text-fg-muted"> · {lookup.asked} · </span>
          <span>{lookup.found}</span>
        </li>
      ))}
    </ol>
  );
}

export const amountsWord = (count: number) => (count === 1 ? "Betrag" : "Beträge");

type AnswerProps = Jumps & {
  message: ChatMessageRow;
  /** Its lookups stand unfolded while its "Aufstellung" stands open beside the talk. */
  unfolded: boolean;
  card: boolean;
  onBreakdown: (index: number) => void;
  onAgain: () => void;
  /** Asks a choice of an answer that asks back as the next question. */
  onChoose: (choice: string) => void;
};

export function Answer(props: AnswerProps) {
  const { message, unfolded, card, onBreakdown, onAgain } = props;
  const [stepsOpen, setStepsOpen] = useState(unfolded);
  const { copied, copy } = useCopy();
  useEffect(() => setStepsOpen(unfolded), [unfolded]);
  return (
    <div className="flex min-w-0 flex-col gap-2" aria-label={`Antwort, ${message.checked} ${amountsWord(message.checked)} geprüft`}>
      {message.steps.length > 0 ? lookupsLine(message, stepsOpen, () => setStepsOpen(!stepsOpen)) : message.inPlaceOf && <span className="text-small text-fg-muted">{writtenBy(message)}</span>}
      {answerParts(message, props)}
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
        {message.checked > 0 && (
          <span className="ml-auto">
            {message.checked} {amountsWord(message.checked)} geprüft
          </span>
        )}
      </div>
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
      {marked.parts.map((part, at) => partView(part, at, marksOf))}
      {marked.rest.length > 0 && <p>{marksOf(marked.rest)}</p>}
    </>
  );
}

function partView(part: MarkedPart, at: number, marksOf: (marks: number[]) => ReactNode) {
  if (part.kind === "text") {
    return (
      <p key={at} className="whitespace-pre-wrap">
        {part.sentences.map((sentence, index) => (
          <span key={index}>
            {sentence.text}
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
            {item.text}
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

/** "Im Archiv nachgeschlagen" with the count and the whole time of the steps, the model's and the lookup's, unfolding to their list. */
function lookupsLine(message: ChatMessageRow, open: boolean, onToggle: () => void) {
  const seconds = message.steps.reduce((sum, lookup) => sum + lookup.modelMs + lookup.ms, 0) / MS_PER_SECOND;
  return (
    <div className="flex flex-col gap-1">
      <button type="button" aria-expanded={open} onClick={onToggle} className="inline-flex items-center gap-1.5 self-start text-small text-fg-muted transition-quick hover:text-fg">
        <Icon name={open ? "chevronDown" : "chevronRight"} size={12} />
        Im Archiv nachgeschlagen · {message.steps.length} {message.steps.length === 1 ? "Schritt" : "Schritte"} · {seconds.toLocaleString("de-DE", { maximumFractionDigits: 1 })} s{message.model && ` · ${writtenBy(message)}`}
      </button>
      {open && lookupList(message.steps)}
    </div>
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
