// The state of Prüfen: its reasons and questions as the core lists them, the answer being given, and the keys. Every
// effect that asks the core stays in the order `Review` calls these hooks.
import { useCallback, useEffect, useRef, useState } from "react";
import { newest } from "../answers";
import { type ReviewGroup, type ReviewQuestion, commands } from "../bindings";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { isKey } from "../keys";
import { playStamp, type StampKind } from "../ui";
import { SEQUENCE, minutesSince, picksByNumber, reviewKey } from "./keys";
import type { ReviewAt } from "./Review";

type Answered = { status: "ok" } | { status: "error"; error: { message: string } };

export function useReviewLists(at: ReviewAt) {
  const [groups, setGroups] = useState<ReviewGroup[]>([]);
  /** The questions of all reasons together, as the core counts them. */
  const [waiting, setWaiting] = useState(0);
  const [questions, setQuestions] = useState<ReviewQuestion[]>([]);
  const [index, setIndex] = useState(0);
  /** What failed to load, so a failed list never reads as "Nichts zu prüfen". */
  const [loadFailure, setLoadFailure] = useState<string | null>(null);
  const requests = useRef(newest());
  const loadGroups = useCallback(async () => {
    const result = await commands.reviewGroups();
    if (result.status === "ok") {
      setGroups(result.data.groups);
      setWaiting(result.data.waiting);
    }
    setLoadFailure(result.status === "error" ? result.error.message : null);
  }, []);
  /** The questions of a reason; an answer for a reason left meanwhile is thrown away. */
  const loadQuestions = useCallback(async (key: string) => {
    const isNewest = requests.current.begin();
    const result = await (key === SEQUENCE ? commands.reviewSequence() : commands.reviewQuestions(key));
    // An answer a newer request overtook is thrown away, its failure too.
    if (!isNewest()) return result.status === "ok" ? result.data : [];
    if (result.status !== "ok") {
      setLoadFailure(result.error.message);
      return [];
    }
    setLoadFailure(null);
    setQuestions(result.data);
    return result.data;
  }, []);
  const filed = useFiledCount(groups.length);
  useEffect(() => {
    void loadGroups();
  }, [loadGroups]);
  useEffect(() => {
    setIndex(0);
    // Another reason starts empty, so the questions of the one before never stand under its title while it loads.
    setQuestions([]);
    if (at.group) void loadQuestions(at.group.key);
  }, [at.group, loadQuestions]);
  // New waiting documents come in while Prüfen is open.
  useIntakeChanged(() => {
    void loadGroups();
    if (at.group && !at.question) void loadQuestions(at.group.key);
  });
  return { groups, waiting, questions, index, setIndex, loadFailure, filed, loadGroups, loadQuestions };
}

export type Lists = ReturnType<typeof useReviewLists>;

/** How many documents are filed, for the empty state, asked while no reason waits. */
function useFiledCount(waitingGroups: number) {
  const [filed, setFiled] = useState<number | null>(null);
  useEffect(() => {
    if (waitingGroups > 0) return;
    // failure: without the count the empty state says only "Nichts zu prüfen".
    void commands.filedSummary(new Date().toISOString()).then((result) => {
      if (result.status === "ok") setFiled(result.data.filed);
    });
  }, [waitingGroups]);
  return filed;
}

export function useAnswering({ at, onAt, onAnswered, lists }: { at: ReviewAt; onAt: (at: ReviewAt) => void; onAnswered: () => void; lists: Lists }) {
  const [denied, setDenied] = useState(false);
  const [typed, setTyped] = useState("");
  const [answerFailure, setAnswerFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [deleting, setDeleting] = useState(false);
  /** "Von <Person> bezahlt …": the dialog of Dokumente, with the transfers the core ticked. */
  const [paying, setPaying] = useState(false);
  /** The reading whose mark and page are shown: the first, or the one pointed at. */
  const [pointed, setPointed] = useState(0);
  const run = useRun(at.group);
  const { setStamp } = run;
  useEffect(() => {
    setDenied(false);
    setPaying(false);
    setTyped("");
    setAnswerFailure(null);
    setPointed(0);
  }, [at.question]);
  const openQuestion = (question: ReviewQuestion | undefined) => {
    if (!question) return;
    setStamp(null);
    onAt({ group: at.group, question });
  };
  /**
   * Runs an answer, stamps the page and moves on to the next document of the group, or back to the groups when none is
   * left.
   */
  const settle = async (answer: () => Promise<Answered>, stamp: StampKind = "checked") => {
    const question = at.question;
    if (!question || !at.group || busy) return;
    setBusy(true);
    const result = await answer();
    setDeleting(false);
    if (result.status === "error") {
      setBusy(false);
      setAnswerFailure(result.error.message);
      return;
    }
    playStamp();
    onAnswered();
    const [left] = await Promise.all([lists.loadQuestions(at.group.key), lists.loadGroups()]);
    run.count(stamp);
    const next = left.find((other) => other.document !== question.document) ?? null;
    onAt({ group: left.length > 0 ? at.group : null, question: next });
    // Busy until the next question stands, so a second Enter never answers the same one again.
    setBusy(false);
  };
  const send = (answer: Parameters<typeof commands.answerQuestion>[2]) => {
    const question = at.question;
    if (question) void settle(() => commands.answerQuestion(question.document, question.key, answer));
  };
  return { denied, setDenied, typed, setTyped, answerFailure, busy, deleting, setDeleting, paying, setPaying, pointed, setPointed, openQuestion, send, settle, run };
}

/**
 * What the owner got done since Prüfen was opened: the answers of the group being worked for its progress, all of them
 * with the time they took for the end, and the stamp of the last one.
 */
function useRun(group: ReviewGroup | null) {
  const [ofGroup, setOfGroup] = useState(0);
  const [answered, setAnswered] = useState(0);
  const [stamp, setStamp] = useState<StampKind | null>(null);
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [lastAt, setLastAt] = useState(0);
  useEffect(() => {
    setOfGroup(0);
    if (group) setStartedAt((before) => before ?? Date.now());
  }, [group]);
  const count = (stamped: StampKind) => {
    setStamp(stamped);
    setLastAt(Date.now());
    setOfGroup((before) => before + 1);
    setAnswered((before) => before + 1);
  };
  return { ofGroup, answered, minutes: minutesSince(startedAt ?? lastAt, lastAt), stamp, setStamp, count };
}

export type Answering = ReturnType<typeof useAnswering>;

type KeysOf = { at: ReviewAt; onAt: (at: ReviewAt) => void; lists: Lists; answering: Answering; focusing: boolean; onFocus?: (on: boolean) => void };

/** The keys of Prüfen, registered anew in every render, so they read what it shows. */
export function useReviewKeys({ at, onAt, lists, answering, focusing, onFocus }: KeysOf) {
  const { groups, questions, index, setIndex } = lists;
  const clickedLast = useClickedLast();
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.target instanceof HTMLInputElement) return;
      // A key with ⌘, Strg or Alt belongs to the window, such as ⌘K of the quick search.
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      // An open dialog has the keys, Prüfen does not.
      if (document.querySelector("dialog[open]")) return;
      const list = at.group ? questions : groups;
      const picked = answering.denied || (at.question ? picksByNumber(at.question.answer) : false);
      const action = reviewKey(event.key, { count: list.length, index, open: at.question !== null, readings: picked ? (at.question?.readings ?? []).length : 0 });
      if (action.kind === "move") setIndex(action.index);
      else if (action.kind === "open") {
        if (at.group) answering.openQuestion(questions[index]);
        else if (groups[index]) onAt({ group: groups[index], question: null });
      } else if (action.kind === "back") {
        // Esc ends the focus first, then goes one level back.
        if (focusing) onFocus?.(false);
        else onAt(at.question ? { group: at.group, question: null } : { group: null, question: null });
      } else if (isKey("focus", event) && at.question && !(event.target instanceof HTMLTextAreaElement)) onFocus?.(!focusing);
      else if (action.kind === "press") {
        // A button reached by the keyboard takes Enter itself; one that only kept the focus of a click does not. A key
        // held down answers once.
        const onButton = event.target instanceof HTMLButtonElement && !clickedLast.current;
        if (event.repeat || (onButton && action.answer === "yes")) return;
        document.querySelector<HTMLButtonElement>(`[data-answer="${action.answer}"]`)?.click();
      } else if (action.kind === "pick") answering.send({ answer: "reading", index: action.reading });
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
}

/** Whether the focus came by a click and not by Tab. `:focus-visible` cannot tell, it turns true with any key. */
function useClickedLast() {
  const clicked = useRef(false);
  useEffect(() => {
    const onPointer = () => {
      clicked.current = true;
    };
    const onTab = (event: KeyboardEvent) => {
      if (event.key === "Tab") clicked.current = false;
    };
    window.addEventListener("pointerdown", onPointer);
    window.addEventListener("keydown", onTab);
    return () => {
      window.removeEventListener("pointerdown", onPointer);
      window.removeEventListener("keydown", onTab);
    };
  }, []);
  return clicked;
}
