import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { type ChatAnswer, type ChatMessageRow, type ChatReply, type ChatRow, type DepthChosen, commands, events } from "../bindings";
import { type Live, type Told, asked, heard } from "./wayLines";

const SEARCH_DELAY_MS = 200;

/** An "Aufstellung": the answer it belongs to and its place among the answer's. */
export type BreakdownAt = { message: number; index: number };

export const sameAt = (one: BreakdownAt | null, other: BreakdownAt | null) => one?.message === other?.message && one?.index === other?.index;

/** The chat the address names in the dev build, so the check of the views sees one open. */
export function initialChat(): number | null {
  return import.meta.env.DEV && new URLSearchParams(window.location.search).has("chat") ? Number(new URLSearchParams(window.location.search).get("chat")) : null;
}

/** The question the address asks in the dev build, once, so the check of the views sees its way (src/dev/answers/chatPlay.ts). */
export function useAskedByAddress(askText: (text: string) => Promise<void>) {
  const asked = useRef(false);
  useEffect(() => {
    const question = import.meta.env.DEV ? new URLSearchParams(window.location.search).get("ask") : null;
    if (!question || asked.current) return;
    asked.current = true;
    void askText(question);
  }, [askText]);
}

/** The question that runs, as the core tells it. What is told while none runs is heard by nobody. */
export function useLive() {
  const [live, setLive] = useState<Live | null>(null);
  const hear = useCallback((told: Told) => setLive((now) => (now ? heard(now, told, Date.now()) : now)), []);
  useEffect(() => {
    const stops = [
      events.chatLoading.listen(() => hear({ kind: "loading" })),
      events.chatLoaded.listen((event) => hear({ kind: "loaded", ms: event.payload.ms })),
      events.chatThinking.listen((event) => hear({ kind: "thinking", text: event.payload.text })),
      events.chatCallBegun.listen((event) => hear({ kind: "call", tool: event.payload.tool, chips: event.payload.chips })),
      events.chatStepDone.listen((event) => hear({ kind: "step", step: event.payload.step })),
      events.chatWriting.listen((event) => hear({ kind: "writing", text: event.payload.text })),
      events.chatAgain.listen((event) => hear({ kind: "again", amounts: event.payload.amounts })),
      // An end that is no stop is the answer or the failure `ask_chat` gives.
      events.chatEnded.listen((event) => event.payload.stopped && hear({ kind: "stopped" })),
    ];
    return () => {
      // A listener the bridge refused never fires, so there is nothing to take back.
      for (const stop of stops) void stop.then((unlisten) => unlisten());
    };
  }, [hear]);
  return { live, setLive, hear };
}

/** The question that ran in a chat the owner left stays only while it runs: stopped or failed, it is gone. */
export function useLeaveEnded(chosen: number | null, setLive: (update: (live: Live | null) => Live | null) => void) {
  useEffect(() => {
    setLive((live) => (live?.end && live.chat !== chosen ? null : live));
  }, [chosen, setLive]);
}

/** How near the end of the talk counts as at its end, in px. */
const NEAR_THE_END = 40;

/**
 * The talk follows its end while it grows, as long as the owner has not scrolled up. `attach` is the ref of the
 * scroller, `follow` makes it follow again, as after the owner's own question.
 */
export function useFollowEnd() {
  const following = useRef(true);
  const follow = useCallback(() => {
    following.current = true;
  }, []);
  const attach = useCallback((box: HTMLDivElement | null) => {
    if (!box) return;
    let last = box.scrollTop;
    const onScroll = () => {
      // Scrolled up by the owner, since the talk only grows downwards.
      if (box.scrollTop < last - 1) following.current = false;
      if (box.scrollHeight - box.scrollTop - box.clientHeight < NEAR_THE_END) following.current = true;
      last = box.scrollTop;
    };
    const toEnd = () => {
      if (!following.current) return;
      box.scrollTop = box.scrollHeight;
      last = box.scrollTop;
    };
    const grows = new ResizeObserver(toEnd);
    if (box.firstElementChild) grows.observe(box.firstElementChild);
    box.addEventListener("scroll", onScroll);
    toEnd();
    return () => {
      grows.disconnect();
      box.removeEventListener("scroll", onScroll);
    };
  }, []);
  return { attach, follow };
}

/** The chat chosen now, for an answer that comes back after the owner chose another. */
export function useChosenNow(chosen: number | null): RefObject<number | null> {
  const chosenNow = useRef(chosen);
  useEffect(() => {
    chosenNow.current = chosen;
  }, [chosen]);
  return chosenNow;
}

/** The "Aufstellung" open beside the talk, one pinned beside it at XL, and whether "Quellen" show. What stood beside belongs to the chat chosen before. */
export function useBeside(chosen: number | null) {
  const [open, setOpen] = useState<BreakdownAt | null>(null);
  const [pinned, setPinned] = useState<BreakdownAt | null>(null);
  const [sourcesShown, setSourcesShown] = useState(true);
  useEffect(() => {
    setOpen(null);
    setPinned(null);
  }, [chosen]);
  return { open, setOpen, pinned, setPinned, sourcesShown, setSourcesShown };
}

export function useChatList() {
  const [chats, setChats] = useState<ChatRow[]>([]);
  const [listFailed, setListFailed] = useState<string | null>(null);
  const [starters, setStarters] = useState<string[]>([]);
  const [years, setYears] = useState<number[]>([]);
  const loadChats = useCallback(async () => {
    const result = await commands.listChats();
    if (result.status === "ok") setChats(result.data);
    setListFailed(result.status === "error" ? result.error.message : null);
  }, []);
  useEffect(() => {
    void loadChats();
    // failure: an empty chat shows the sentence without the three questions.
    void commands.chatStarters().then((result) => setStarters(result.status === "ok" ? result.data : []));
    // failure: the field offers only "Ganzes Archiv".
    void commands.evaluationYears().then((result) => setYears(result.status === "ok" ? result.data : []));
  }, [loadChats]);
  return { chats, listFailed, setListFailed, loadChats, starters, years };
}

/** The chats the core finds for the search, `null` while nothing is typed. */
export function useChatSearch(setListFailed: (failure: string) => void) {
  const [search, setSearch] = useState("");
  const [foundIds, setFoundIds] = useState<number[] | null>(null);
  useEffect(() => {
    const text = search.trim();
    if (!text) {
      setFoundIds(null);
      return;
    }
    let current = true;
    const timer = window.setTimeout(() => {
      void commands.searchChats(text).then((result) => {
        if (!current) return;
        if (result.status === "ok") setFoundIds(result.data);
        else setListFailed(result.error.message);
      });
    }, SEARCH_DELAY_MS);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [search]);
  return { search, setSearch, foundIds };
}

/** A talk as the core gave it, with the chat it is the talk of. */
export type LoadedTalk = { chat: number; rows: ChatMessageRow[] };

/** One array for every new chat, since the effects that follow the talk run again for each new one. */
const NEW_TALK: ChatMessageRow[] = [];

/** The talk of the chat chosen now: empty for a new chat, `null` while it loads or after it could not be loaded, never the talk of another chat. */
export function messagesOf(talk: LoadedTalk | null, chosen: number | null): ChatMessageRow[] | null {
  if (chosen === null) return NEW_TALK;
  return talk?.chat === chosen ? talk.rows : null;
}

/** The talk of the chosen chat, a failure of the last load or question in `error`, and `retry` to load the talk again. */
export function useMessages(chosen: number | null) {
  const [talk, setTalk] = useState<LoadedTalk | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    setError(null);
    if (chosen === null) return;
    let current = true;
    void commands.chatMessages(chosen).then((result) => {
      if (!current) return;
      if (result.status === "ok") setTalk({ chat: chosen, rows: result.data });
      else setError(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [chosen, asked]);
  return { messages: messagesOf(talk, chosen), setTalk, error, setError, retry: () => setAsked((times) => times + 1) };
}

/**
 * The choice of the field once the chosen chat or the chats change: `fresh` for a new chat, the one `kept` with a
 * listed chat, and the one `shown` while the chat a question just made is not listed yet, so the choice it was asked
 * with stays and goes with the next question.
 */
export function keptChoice<T>(shown: T, kept: T | undefined, fresh: T, chosen: number | null): T {
  if (chosen === null) return fresh;
  return kept === undefined ? shown : kept;
}

/** A choice of the field kept with the chosen chat: it takes the one kept, also when the chats load after the choice. */
function useKeptChoice<T>(kept: T | undefined, fresh: T, chosen: number | null) {
  const [choice, setChoice] = useState(kept ?? fresh);
  useEffect(() => {
    setChoice((shown) => keptChoice(shown, kept, fresh, chosen));
  }, [chosen, kept, fresh]);
  return [choice, setChoice] as const;
}

/** The range of the field: "" for the whole archive, else a year, as kept with the chosen chat. */
export function useRange(chats: ChatRow[], chosen: number | null) {
  const chat = chats.find((listed) => listed.id === chosen);
  return useKeptChoice(chat && (chat.range ? String(chat.range) : ""), "", chosen);
}

/** The depth of the answers, as kept with the chosen chat: "Passend" for a new chat. */
export function useDepth(chats: ChatRow[], chosen: number | null) {
  return useKeptChoice<DepthChosen>(chats.find((chat) => chat.id === chosen)?.depth, "fitting", chosen);
}

type AskOf = {
  chosen: number | null;
  chosenNow: RefObject<number | null>;
  range: string;
  depth: DepthChosen;
  setChosen: (chat: number) => void;
  setTalk: (talk: LoadedTalk) => void;
  setError: (error: string | null) => void;
  live: ReturnType<typeof useLive>;
  follow: () => void;
  loadChats: () => Promise<void>;
};

/**
 * The question typed, the one pending with the chat it was asked in, so its way stands only there, and the answer that
 * just took the place of its way. A question stopped or failed keeps its way and goes back into the field. A reply to
 * a question back runs the same way, with the owner's own text as its question, and what the core refused goes back
 * to its card.
 */
export function useAsk(of: AskOf) {
  const [question, setQuestion] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [pendingIn, setPendingIn] = useState<number | null>(null);
  const [fresh, setFresh] = useState<number | null>(null);
  const stopping = useRef(false);
  const run = async (text: string, reply: ChatReply | null): Promise<string | null> => {
    const askedIn = of.chosen;
    setPending(text);
    setPendingIn(askedIn);
    stopping.current = false;
    of.live.setLive({ ...asked(text, askedIn, Date.now()), reply });
    of.follow();
    if (!reply) setQuestion("");
    of.setError(null);
    const result = await commands.askChat({ chat: askedIn, question: reply ? "" : text, range: of.range ? Number(of.range) : null, depth: of.depth, reply });
    setPending(null);
    // The owner chose another chat meanwhile: the answer stays in its own chat, nothing of it stands here.
    if (of.chosenNow.current !== askedIn) {
      of.live.setLive(null);
      void of.loadChats();
      return null;
    }
    if (result.status === "ok") {
      await showAnswer(of, result.data, askedIn);
      setFresh(result.data.answer.id);
      return null;
    }
    // The failure of a stopped question may come before the core told the stop.
    if (stopping.current) of.live.hear({ kind: "stopped" });
    else if (reply) refusedReply(of, askedIn);
    else of.live.hear({ kind: "failed", failure: result.error.message });
    if (!reply) setQuestion(text);
    return reply && !stopping.current ? result.error.message : null;
  };
  const askText = async (text: string) => {
    if (text && pending === null) await run(text, null);
  };
  const askReply = async (reply: ChatReply): Promise<string | null> => (pending === null ? run(reply.other, reply) : null);
  const stop = () => {
    stopping.current = true;
    // failure: none, stopping a question that no longer runs changes nothing.
    void commands.stopChat();
  };
  return { question, setQuestion, pending, pendingIn, askText, askReply, stop, fresh };
}

/** The kept answer is loaded before the way gives way to it, so nothing stands empty between. */
async function showAnswer(of: AskOf, answered: ChatAnswer, askedIn: number | null) {
  await loadTalk(of, answered.chat);
  if (askedIn !== answered.chat) of.setChosen(answered.chat);
  of.live.setLive(null);
  void of.loadChats();
}

/**
 * A refused reply leaves no way. Its card may have been sent or closed meanwhile, as by a question in another window,
 * so the talk is loaded anew and the card shows as the core keeps it.
 */
function refusedReply(of: AskOf, chat: number | null) {
  of.live.setLive(null);
  if (chat !== null) void loadTalk(of, chat);
}

async function loadTalk(of: AskOf, chat: number) {
  const listed = await commands.chatMessages(chat);
  if (listed.status === "ok") of.setTalk({ chat, rows: listed.data });
  else of.setError(listed.error.message);
}

/** "Kopieren" of a text, and whether it was copied. */
export function useCopy() {
  const [copied, setCopied] = useState(false);
  const copy = (text: string) => {
    // A clipboard the system refuses leaves the button as it was.
    void navigator.clipboard?.writeText(text).then(() => setCopied(true));
  };
  return { copied, copy };
}
