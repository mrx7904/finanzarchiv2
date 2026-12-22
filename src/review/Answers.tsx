// The answers of a question in Prüfen, by the kind of the question (`ReviewQuestion.answer`). Every answer keeps its keys: the
// number keys pick a reading where the readings stand as numbered buttons.
import type { AnswerKind, ReviewQuestion } from "../bindings";
import { KINDS, kindLabel } from "../documents/describe";
import { KEYS, isMac, keyLabel } from "../keys";
import { Button, TextField } from "../ui";
import type { Answering } from "./useReview";

type Reading = ReviewQuestion["readings"][number];

/** The buttons Enter and N press (`useReviewKeys`), with their key drawn on them. */
const YES = { "data-answer": "yes", hint: keyLabel(KEYS.yes, isMac) };
const NO = { "data-answer": "no", hint: keyLabel(KEYS.no, isMac) };

export function PaidByTransfers({ readings }: { readings: Reading[] }) {
  return (
    <ul aria-label="Deine Überweisungen" className="flex flex-col text-body">
      {readings.map((reading) => (
        <li key={reading.shown} className="border-t border-line py-1.5 first:border-t-0">
          {reading.shown}
        </li>
      ))}
    </ul>
  );
}

type ControlsProps = { kind: AnswerKind; question: ReviewQuestion; answering: Answering; onPoint: (reading: number) => void };

export function AnswerControls({ kind, question, answering, onPoint }: ControlsProps) {
  const { busy, send } = answering;
  if (kind === "kind") {
    return (
      <div className="flex flex-wrap gap-2">
        {KINDS.map((one) => (
          <Button key={one} size="small" busy={busy} onClick={() => send({ answer: "kind", kind: one })}>
            {kindLabel(one)}
          </Button>
        ))}
      </div>
    );
  }
  if (kind === "link") return <LinkAnswer readings={question.readings} answering={answering} />;
  if (kind === "pair") return <YesNo busy={busy} yes="Ja" no="Nein" onYes={() => send({ answer: "yes" })} onNo={() => send({ answer: "no" })} />;
  if (kind === "paidBy") {
    return (
      <div className="flex gap-2">
        <Button kind="primary" {...YES} busy={busy} onClick={() => answering.setPaying(true)}>
          {`Von ${question.readings[0]?.reader ?? "jemand anderem"} bezahlt …`}
        </Button>
        <Button {...NO} busy={busy} onClick={() => send({ answer: "no" })}>
          Nein
        </Button>
      </div>
    );
  }
  if (kind === "missingDate" || kind === "date") return <DateAnswer readings={question.readings} withoutDate={kind === "missingDate"} answering={answering} onPoint={onPoint} />;
  if (kind === "duplicate") {
    return (
      <div className="flex gap-2">
        <Button kind="primary" {...YES} busy={busy} onClick={() => send({ answer: "yes" })}>
          Ja, eigenes Dokument
        </Button>
        <Button kind="danger" {...NO} onClick={() => answering.setDeleting(true)}>
          Nein, Doppel löschen …
        </Button>
      </div>
    );
  }
  if (kind === "undone") return <YesNo busy={busy} yes="Ja, ablegen" no="Nein, zurückhalten" onYes={() => send({ answer: "yes" })} onNo={() => send({ answer: "no" })} />;
  if (!answering.denied) {
    return (
      <div className="flex gap-2">
        <Button kind="primary" {...YES} busy={busy} onClick={() => send({ answer: "yes" })}>
          Ja
        </Button>
        <Button {...NO} onClick={() => answering.setDenied(true)}>
          Nein
        </Button>
      </div>
    );
  }
  return <DeniedAnswer readings={question.readings} answering={answering} onPoint={onPoint} />;
}

function YesNo({ busy, yes, no, onYes, onNo }: { busy: boolean; yes: string; no: string; onYes: () => void; onNo: () => void }) {
  return (
    <div className="flex gap-2">
      <Button kind="primary" {...YES} busy={busy} onClick={onYes}>
        {yes}
      </Button>
      <Button {...NO} busy={busy} onClick={onNo}>
        {no}
      </Button>
    </div>
  );
}

function LinkAnswer({ readings, answering }: { readings: Reading[]; answering: Answering }) {
  const { busy, send } = answering;
  return (
    <div className="flex flex-col gap-2">
      {readings.map((reading, number) => (
        <Button key={reading.shown} busy={busy} onClick={() => send({ answer: "reading", index: number })}>
          {`${number + 1} · ${reading.shown}`}
        </Button>
      ))}
      <div>
        <Button size="small" kind="plain" busy={busy} onClick={() => send({ answer: "no" })}>
          Keine davon
        </Button>
      </div>
    </div>
  );
}

type AnswerProps = { readings: Reading[]; answering: Answering; onPoint: (reading: number) => void };

function DateAnswer({ readings, withoutDate, answering, onPoint }: AnswerProps & { withoutDate: boolean }) {
  const { busy, send } = answering;
  return (
    <div className="flex flex-col gap-2">
      {readings.length > 0 ? <ReadingButtons readings={readings} answering={answering} onPoint={onPoint} className="flex flex-wrap gap-2" /> : null}
      <TypedValue label="Datum" primary answering={answering} />
      {withoutDate ? (
        <div>
          <Button size="small" kind="plain" busy={busy} onClick={() => send({ answer: "no" })}>
            Ohne Datum
          </Button>
        </div>
      ) : null}
    </div>
  );
}

function DeniedAnswer({ readings, answering, onPoint }: AnswerProps) {
  return (
    <div className="flex flex-col gap-2">
      <p className="text-body font-medium">Welcher Wert stimmt?</p>
      {readings.length > 1 ? <ReadingButtons readings={readings} answering={answering} onPoint={onPoint} className="grid grid-cols-2 gap-2" /> : null}
      <TypedValue label={readings.length > 1 ? "Oder ein anderer Wert" : "Richtiger Wert"} error={answering.answerFailure ?? undefined} answering={answering} />
      <div>
        <Button size="small" kind="plain" onClick={() => answering.setDenied(false)}>
          Zurück zur Frage
        </Button>
      </div>
    </div>
  );
}

/** Pointing at a reading shows its mark on the page. */
function ReadingButtons({ readings, answering, onPoint, className }: AnswerProps & { className: string }) {
  const { busy, send } = answering;
  return (
    <div className={className}>
      {readings.map((reading, number) => (
        <Button key={`${reading.reader}-${reading.shown}`} busy={busy} onMouseEnter={() => onPoint(number)} onFocus={() => onPoint(number)} onClick={() => send({ answer: "reading", index: number })}>
          {`${number + 1} · ${reading.shown} (${reading.reader})`}
        </Button>
      ))}
    </div>
  );
}

/** `primary`: "Übernehmen" is the primary button of the question. */
function TypedValue({ label, error, primary = false, answering }: { label: string; error?: string; primary?: boolean; answering: Answering }) {
  const { busy, send, typed, setTyped } = answering;
  return (
    <form
      className="flex items-end gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        send({ answer: "typed", text: typed });
      }}
    >
      <TextField label={label} value={typed} onChange={setTyped} error={error} className="flex-1" />
      <Button type="submit" kind={primary ? "primary" : undefined} busy={busy}>
        Übernehmen
      </Button>
    </form>
  );
}
