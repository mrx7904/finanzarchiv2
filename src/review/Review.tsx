import { useEffect } from "react";
import { type ReviewGroup, type ReviewQuestion, commands } from "../bindings";
import { MailText } from "../documents/MailText";
import { PageImage } from "../documents/PageImage";
import { PageView } from "../documents/PageView";
import { PaidByDialog } from "../documents/PaidByDialog";
import { BarActions, Button, Dialog, EmptyState, Failure, List, ListRow, columnStyle, useColumn } from "../ui";
import { AnswerControls, PaidByTransfers } from "./Answers";
import { Finished } from "./Finished";
import { SEQUENCE, questionLine } from "./keys";
import { PageStack } from "./PageStack";
import { Progress } from "./Progress";
import { type Answering, type Lists, useAnswering, useReviewKeys, useReviewLists } from "./useReview";

/** Where "Prüfen" stands: the group chosen and the question open, both lifted into the app for the path. */
export type ReviewAt = { group: ReviewGroup | null; question: ReviewQuestion | null };

type ReviewProps = {
  at: ReviewAt;
  onAt: (at: ReviewAt) => void;
  onAnswered: () => void;
  /** The focus: the sidebar hidden, the page, the question and the progress left. */
  focusing?: boolean;
  onFocus?: (on: boolean) => void;
};

// "Prüfen" (knowledge/decision-views.md): the reasons as an overview with "Der Reihe nach prüfen" in the top bar, the
// documents of a reason with the page of the chosen one, and the question with its page at the left and the question
// as a large sentence at the right.
export function Review({ at, onAt, onAnswered, focusing = false, onFocus }: ReviewProps) {
  // The focus ends by itself when no question is open.
  useEffect(() => {
    if (!at.question && focusing) onFocus?.(false);
  }, [at.question, focusing, onFocus]);
  const [listWidth, listDivider] = useColumn({ key: "review.list", initial: 380, least: 280, most: 560, label: "Breite der Liste" });
  const lists = useReviewLists(at);
  const answering = useAnswering({ at, onAt, onAnswered, lists });
  useReviewKeys({ at, onAt, lists, answering, focusing, onFocus });
  // Called, not drawn as components, so the bar of the top and the section stay the same elements between the views.
  if (at.question) return questionView({ question: at.question, questions: lists.questions, answering, focusing, onFocus });
  if (at.group) {
    const chosen = lists.questions[lists.index] ?? null;
    return (
      <section style={columnStyle("--list", listWidth)} className="grid min-h-0 w-full flex-1 grid-cols-[var(--list)_minmax(0,1fr)] gap-4 px-6 pt-4 pb-6">
        <div className="relative min-h-0 overflow-y-auto rounded-panel bg-surface shadow-panel">
          {listDivider}
          <Failure text={lists.loadFailure} className="p-3" />
          <List label={at.group.label}>
            {lists.questions.map((question, number) => (
              <ListRow key={`${question.document}-${question.key}`} title={question.name} detail={question.text} selected={number === lists.index} onSelect={() => (number === lists.index ? answering.openQuestion(question) : lists.setIndex(number))} />
            ))}
          </List>
        </div>
        <div className="flex min-h-0 items-center justify-center overflow-hidden rounded-panel bg-surface p-4 shadow-panel">
          {chosen?.mail ? <MailText key={chosen.document} document={chosen.document} className="max-h-full w-full" /> : chosen ? <PageImage key={chosen.document} document={chosen.document} page={chosen.page} label={`Seite ${chosen.page} von ${chosen.name}`} fit /> : null}
        </div>
      </section>
    );
  }
  return groupsOverview({ lists, onAt, run: answering.run });
}

/** The marked line as CSS: left, top, width and height as fractions of the page. */
function markStyle(mark: (number | null)[]) {
  const share = (at: number) => `${(mark[at] ?? 0) * 100}%`;
  return { left: share(0), top: share(1), width: share(2), height: share(3) };
}

type QuestionProps = { question: ReviewQuestion; questions: ReviewQuestion[]; answering: Answering; focusing: boolean; onFocus?: (on: boolean) => void };

function questionView({ question, questions, answering, focusing, onFocus }: QuestionProps) {
  const { pointed, setPointed, settle, run } = answering;
  const kind = question.answer;
  const first = question.readings[0];
  const shownReading = question.readings[pointed] ?? first;
  const shownPage = shownReading?.page ?? question.page;
  const position = questions.findIndex((other) => other.document === question.document && other.key === question.key);
  const nextQuestion = questions.find((other, number) => number > position && other.document !== question.document) ?? null;
  return (
    <>
      <BarActions>
        {position >= 0 && <span className="text-small text-fg-muted tabular-nums">{questionLine(run.ofGroup + position, run.ofGroup + questions.length)}</span>}
        <Button kind="plain" disabled={!nextQuestion} onClick={() => answering.openQuestion(nextQuestion ?? undefined)}>
          Überspringen
        </Button>
        <Button kind="plain" aria-pressed={focusing} title="Fokus (F)" onClick={() => onFocus?.(!focusing)}>
          {focusing ? "Fokus beenden" : "Fokus"}
        </Button>
      </BarActions>
      <section className="isolate grid min-h-0 w-full flex-1 grid-cols-[minmax(0,1fr)_minmax(320px,440px)] grid-rows-[auto_minmax(0,1fr)] gap-4 px-6 pb-3">
        <Progress answered={run.ofGroup} total={run.ofGroup + questions.length} className="col-span-2" />
        <PageStack question={`${question.document}-${question.key}`} waiting={Math.max(0, questions.length - position - 1)} stamp={run.stamp}>
          {question.mail ? (
            <MailText key={question.document} document={question.document} className="max-h-none min-h-0 flex-1" />
          ) : (
            <PageView
              document={question.document}
              name={question.name}
              pages={Math.max(question.pages, question.page, 1)}
              page={shownPage}
              startZoom={100}
              overlay={(page) => (shownReading?.mark && page === shownPage ? <span aria-hidden data-mark data-theme="light" className="absolute rounded-[2px] bg-accent/20 shadow-[0_0_0_2px_var(--accent)]" style={markStyle(shownReading.mark)} /> : null)}
            />
          )}
        </PageStack>
        <div className="flex min-h-0 flex-col gap-4 overflow-y-auto rounded-panel bg-surface p-5 shadow-panel">
          <span className="truncate text-small text-fg-muted">{question.name}</span>
          <p className="text-[22px] leading-snug font-semibold">{question.text}</p>
          {first && kind === "pair" ? <p className="text-body">{first.shown}</p> : null}
          {kind === "paidBy" ? <PaidByTransfers readings={question.readings} /> : null}
          {first && kind !== "link" && kind !== "pair" && kind !== "paidBy" && kind !== "missingDate" && kind !== "date" ? <p className="text-small text-fg-muted">Gelesen von {question.readings.map((reading) => `${reading.reader}: ${reading.shown}`).join(", ")}</p> : null}
          <AnswerControls kind={kind} question={question} answering={answering} onPoint={setPointed} />
          {answering.denied ? null : <Failure text={answering.answerFailure} />}
          <DeleteDouble name={question.name} document={question.document} answering={answering} />
          {/* The decision is stored by the dialog: the question is settled without another call. */}
          <PaidByDialog open={answering.paying} document={question.document} onClose={() => answering.setPaying(false)} onDone={() => void settle(async () => ({ status: "ok" as const }))} />
          {nextQuestion && <span className="mt-auto border-t border-line pt-3 text-small text-fg-muted">Als Nächstes: {nextQuestion.name}</span>}
        </div>
      </section>
    </>
  );
}

function DeleteDouble({ name, document, answering }: { name: string; document: number; answering: Answering }) {
  return (
    <Dialog
      open={answering.deleting}
      onClose={() => answering.setDeleting(false)}
      title="Doppel löschen?"
      description={`„${name}“ wird aus dem Archiv entfernt. Die Datei kommt in den Ordner „Papierkorb“ neben dem Archiv, bis du ihn leerst.`}
      actions={
        <>
          <Button kind="plain" onClick={() => answering.setDeleting(false)}>
            Abbrechen
          </Button>
          <Button kind="danger" busy={answering.busy} onClick={() => void answering.settle(() => commands.deleteDuplicate(document), "deleted")}>
            Löschen
          </Button>
        </>
      }
    />
  );
}

function groupsOverview({ lists, onAt, run }: { lists: Lists; onAt: (at: ReviewAt) => void; run: Answering["run"] }) {
  const { groups, waiting, loadFailure, filed, index } = lists;
  const filedLine = filed === null ? "" : filed === 1 ? "1 Dokument ist abgelegt." : `${filed.toLocaleString("de-DE")} Dokumente sind abgelegt.`;
  const startSequence = async () => {
    const all = await lists.loadQuestions(SEQUENCE);
    const sequence: ReviewGroup = { key: SEQUENCE, label: "Der Reihe nach", count: all.length };
    onAt({ group: sequence, question: all[0] ?? null });
  };
  return (
    <>
      <BarActions>
        <Button kind="primary" disabled={groups.length === 0} onClick={() => void startSequence()}>
          Der Reihe nach prüfen
        </Button>
      </BarActions>
      <section className="mx-auto flex w-full max-w-[1120px] flex-col gap-4 overflow-y-auto px-6 pt-6 pb-8">
        <Failure text={loadFailure} />
        {loadFailure && groups.length === 0 ? null : groups.length === 0 ? (
          <div className="flex flex-1 items-center justify-center py-16">
            {run.answered > 0 ? <Finished answered={run.answered} minutes={run.minutes} filed={filedLine} /> : <EmptyState icon="check" title="Nichts zu prüfen" hint={filedLine} />}
          </div>
        ) : (
          <>
            <p className="text-heading font-semibold">{waiting === 1 ? "1 Frage wartet" : `${waiting} Fragen warten`}</p>
            <div className="rounded-panel bg-surface shadow-panel">
              <List label="Gründe">
                {groups.map((group, number) => (
                  <ListRow key={group.key} title={group.label} figure={String(group.count)} selected={number === index} onSelect={() => onAt({ group, question: null })} />
                ))}
              </List>
            </div>
          </>
        )}
      </section>
    </>
  );
}
