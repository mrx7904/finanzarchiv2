// "Chat" (knowledge/decision-chat.md, knowledge/decision-views.md "The chat in four steps"): the model looks up through
// fixed lookups, code checks every amount, and the "Aufstellung" is made by the core from the bookings.
import { type FormEvent, type KeyboardEvent, type ReactNode, useEffect, useState } from "react";
import { useModelMissing } from "../intake/useModelMissing";
import { type ChatMessageRow, type ChatRow, type DepthChosen, commands } from "../bindings";
import type { BookingJump } from "../navigation";
import { BarActions, Button, Dialog, EdgeHill, Failure, Menu, SelectField, type Step, TextField, cn, columnStyle, useColumn, useViewStep } from "../ui";
import { Answer, type Jumps, Question } from "./Answer";
import { BreakdownWindow, SourcesWindow, useBreakdown } from "./Breakdown";
import { ownTextOf } from "./askBackLogic";
import { LiveAnswer } from "./Live";
import { type BreakdownShape, chatGroups, panesOf } from "./panes";
import { type BreakdownAt, initialChat, sameAt, useAsk, useAskedByAddress, useBeside, useChatList, useChatSearch, useChosenNow, useFollowEnd, useLeaveEnded, useLive, useDepth, useMessages, useRange } from "./useChat";
import { type Live, announced } from "./wayLines";

const TALK_WIDTH = "max-w-[780px]";
/** A question offered to click: a starter of an empty chat. */
const OFFERED_CLASS = "self-start rounded-full bg-surface px-3.5 py-1.5 text-left shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:bg-hover";
const COLUMNS_ONE = "grid-cols-1";
const COLUMNS_BESIDE = "grid-cols-[minmax(0,1fr)_minmax(380px,560px)]";
const COLUMNS_SOURCES = "grid-cols-[minmax(0,1fr)_minmax(380px,560px)_minmax(280px,380px)]";
const COLUMNS_PINNED = "grid-cols-[minmax(0,1fr)_minmax(360px,520px)_minmax(360px,520px)_minmax(280px,380px)]";
/** The depths of an answer the owner chooses at the field (knowledge/decision-chat.md, "The depth of an answer"). */
const DEPTHS: { value: DepthChosen; label: string }[] = [
  { value: "fitting", label: "Passend" },
  { value: "brief", label: "Knapp" },
  { value: "detailed", label: "Ausführlich" },
  { value: "thorough", label: "Gründlich (langsam)" },
];

export function Chat({ onOpenDocument, onOpenBooking, onBookings }: Jumps) {
  const [chosen, setChosen] = useState<number | null>(initialChat);
  const live = useLive();
  const chosenNow = useChosenNow(chosen);
  const beside = useBeside(chosen);
  const modelMissing = useModelMissing();
  const follow = useFollowEnd();
  const [width, divider] = useColumn({ key: "chat.list", initial: 280, least: 220, most: 440, side: "left", label: "Breite der Chats" });
  const step = useViewStep();
  const panes = panesOf(step);
  const list = useChatList();
  const search = useChatSearch(list.setListFailed);
  const { messages, setTalk, error, setError, retry } = useMessages(chosen);
  const [range, setRange] = useRange(list.chats, chosen);
  const [depth, setDepth] = useDepth(list.chats, chosen);
  const ask = useAsk({ chosen, chosenNow, range, depth, setChosen, setTalk, setError, live, follow: follow.follow, loadChats: list.loadChats });
  const [deleting, setDeleting] = useState(false);
  const [renaming, setRenaming] = useState<ChatRow | null>(null);
  useLeaveEnded(chosen, live.setLive);
  useAskedByAddress(ask.askText);
  useEffect(follow.follow, [chosen, follow.follow]);
  useOpenNewest(messages, panes.windows > 0, beside.setOpen);
  const jumps = { onOpenDocument, onOpenBooking, onBookings };
  const liveHere = live.live && live.live.chat === chosen ? live.live : null;
  const talk = talkOf({ ...jumps, messages, chosen, starters: list.starters, live: liveHere, ask, error, onRetry: retry, modelMissing, scroller: follow.attach, range, setRange, depth, setDepth, years: list.years, open: beside.open, panes, step, onBreakdown: beside.setOpen });
  const answered = messages?.find((message) => message.id === ask.fresh) ?? null;
  return (
    <>
      <BarActions>
        {chosen !== null && <Button kind="plain" icon="trash" label="Chat löschen …" onClick={() => setDeleting(true)} />}
        <Button
          kind="primary"
          icon="plus"
          onClick={() => {
            setChosen(null);
            beside.setOpen(null);
          }}
        >
          Neuer Chat
        </Button>
      </BarActions>
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Escape closes the window that holds the focus */}
      <div onKeyDown={(event) => onEscape(event, beside)} data-steps style={columnStyle("--list", width)} className="grid min-h-0 flex-1 grid-cols-[var(--list)_minmax(0,1fr)] gap-4 px-6 pt-4 pb-6">
        {chatList({ ...list, ...search, chosen, setChosen, setRenaming, divider })}
        {columnsBeside({ ...jumps, talk, beside, panes, messages })}
      </div>
      <p role="status" className="sr-only">
        {announced(liveHere, answered)}
      </p>
      <DeleteChat open={deleting} chosen={chosen} onCancel={() => setDeleting(false)} onDeleted={() => {
        setDeleting(false);
        setChosen(null);
        void list.loadChats();
      }} />
      <RenameChat chat={renaming} onClose={() => setRenaming(null)} onRenamed={() => void list.loadChats()} />
    </>
  );
}

/** The newest answer with an "Aufstellung" opens it beside the talk from M on. */
function useOpenNewest(messages: ChatMessageRow[] | null, windows: boolean, setOpen: (at: BreakdownAt) => void) {
  useEffect(() => {
    const last = [...(messages ?? [])].reverse().find((message) => message.breakdowns > 0);
    if (last && windows) setOpen({ message: last.id, index: 0 });
  }, [messages, windows]);
}

function onEscape(event: KeyboardEvent<HTMLDivElement>, beside: ReturnType<typeof useBeside>) {
  if (event.key !== "Escape") return;
  const inside = (event.target as HTMLElement).closest("[data-block]")?.getAttribute("data-block");
  if (inside === "breakdown") beside.setOpen(null);
  else if (inside === "sources") beside.setSourcesShown(false);
}

type ListOf = ReturnType<typeof useChatList> &
  ReturnType<typeof useChatSearch> & { chosen: number | null; setChosen: (chat: number) => void; setRenaming: (chat: ChatRow) => void; divider: ReactNode };

function chatList(of: ListOf) {
  const shownChats = of.foundIds === null ? of.chats : of.chats.filter((chat) => of.foundIds?.includes(chat.id));
  return (
    <section aria-label="Chats" className="relative flex min-h-0 flex-col gap-2 overflow-y-auto rounded-panel bg-surface p-2 shadow-panel">
      {of.divider}
      <TextField label="Chats durchsuchen" value={of.search} onChange={of.setSearch} icon="search" clearable placeholder="Chats durchsuchen" />
      {of.listFailed ? (
        <Failure text={of.listFailed} className="p-2" />
      ) : shownChats.length === 0 ? (
        <p className="p-2 text-small text-fg-muted">{of.foundIds === null ? "Noch kein Chat" : "Kein Chat gefunden"}</p>
      ) : (
        chatGroups(shownChats, new Date()).map((entry) => (
          <div key={entry.group} role="group" aria-label={entry.group} className="flex flex-col">
            <span className="px-2 pt-2 pb-1 text-small font-medium text-fg-muted">{entry.group}</span>
            {entry.chats.map((chat) => chatRow(of, chat))}
          </div>
        ))
      )}
    </section>
  );
}

function chatRow(of: ListOf, chat: ChatRow) {
  const pinChat = async () => {
    const result = await commands.pinChat(chat.id, !chat.pinned);
    if (result.status === "error") of.setListFailed(result.error.message);
    void of.loadChats();
  };
  return (
    <div key={chat.id} className={cn("group flex h-8 items-center rounded-row pr-1 transition-quick", chat.id === of.chosen ? "bg-selected" : "hover:bg-hover")}>
      <button type="button" aria-current={chat.id === of.chosen} onClick={() => of.setChosen(chat.id)} className="h-full min-w-0 flex-1 truncate px-2 text-left">
        {chat.title}
      </button>
      <Menu
        align="end"
        entries={[
          { label: chat.pinned ? "Lösen" : "Anheften", onSelect: () => void pinChat() },
          { label: "Umbenennen …", onSelect: () => of.setRenaming(chat) },
        ]}
        trigger={(props) => <Button {...props} size="small" kind="plain" icon="more" label={`Mehr zu ${chat.title}`} />}
      />
    </div>
  );
}

export type TalkOf = Jumps & {
  /** `null` while the talk loads or after it could not be loaded. */
  messages: ChatMessageRow[] | null;
  chosen: number | null;
  starters: string[];
  /** The question that runs or ran in this chat, none where none does. */
  live: Live | null;
  ask: ReturnType<typeof useAsk>;
  error: string | null;
  /** Loads the talk again after it could not be loaded. */
  onRetry: () => void;
  modelMissing: string | null;
  /** The ref of the scroller of the talk, which follows its end. */
  scroller: (box: HTMLDivElement | null) => void;
  step: Step;
  range: string;
  setRange: (range: string) => void;
  depth: DepthChosen;
  setDepth: (depth: DepthChosen) => void;
  years: number[];
  open: BreakdownAt | null;
  panes: ReturnType<typeof panesOf>;
  onBreakdown: (at: BreakdownAt) => void;
};

/** The talk of the chosen chat and the field to ask in: the seam of `talk.test.tsx`. */
export function talkOf(of: TalkOf) {
  const { ask, chosen } = of;
  const messages = of.messages ?? [];
  const liveHere = of.live !== null && of.live.chat === chosen;
  const questionOf = (message: ChatMessageRow) => {
    const at = messages.indexOf(message);
    return at > 0 ? messages[at - 1]?.text : undefined;
  };
  return (
    <section aria-label="Unterhaltung" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div ref={of.scroller} className="relative min-h-0 flex-1 overflow-y-auto">
        {/* The one column of the app that stands in the middle: a talk is read like a letter (decision-views.md). */}
        <div className={cn("mx-auto flex w-full", TALK_WIDTH, "flex-col gap-6 px-6 py-6")}>
          {of.messages?.length === 0 && !liveHere && starters(of)}
          {messages.map((message) =>
            message.role === "owner" ? (
              ownerMessage(message, messages)
            ) : (
              <Answer
                key={message.id}
                message={message}
                unfolded={of.panes.windows > 0 && of.open?.message === message.id}
                step={of.step}
                fresh={message.id === ask.fresh}
                card={of.panes.breakdown === "card"}
                onOpenDocument={of.onOpenDocument}
                onOpenBooking={of.onOpenBooking}
                onBookings={of.onBookings}
                onBreakdown={(index) => of.onBreakdown({ message: message.id, index })}
                onAgain={() => {
                  const asked = questionOf(message);
                  if (asked) void ask.askText(asked);
                }}
                busy={ask.pending !== null}
                onReply={ask.askReply}
                onAsk={(asked) => void ask.askText(asked)}
              />
            ),
          )}
          {of.live && liveHere && <LiveAnswer live={of.live} step={of.step} onAgain={() => again(of.live, ask)} onOpenBooking={of.onOpenBooking} onOpenDocument={of.onOpenDocument} onBookings={of.onBookings} />}
          {of.messages === null && of.error ? loadFailed(of.error, of.onRetry) : <Failure text={of.error} />}
          {of.modelMissing && <p className="text-small text-fg-muted">Der Chat braucht das lokale Modell. {of.modelMissing}</p>}
        </div>
      </div>
      {askForm(of)}
    </section>
  );
}

/** The owner's message. A reply to a question back stands only with a text of its own, its choices stand in the card. */
function ownerMessage(message: ChatMessageRow, messages: ChatMessageRow[]) {
  const text = typeof message.replyTo === "number" ? ownTextOf(message, messages.find((one) => one.id === message.replyTo)) : message.text;
  return text ? <Question key={message.id} text={text} /> : null;
}

/** "Erneut fragen" of a question or a reply that was stopped or failed. */
function again(live: Live | null, ask: TalkOf["ask"]) {
  if (live?.reply) void ask.askReply(live.reply);
  else void ask.askText(live?.question ?? "");
}

/** A talk that could not be loaded, said where it would stand. */
function loadFailed(error: string, onRetry: () => void) {
  return (
    <div className="flex flex-col items-start gap-2">
      <Failure text={error} />
      <Button size="small" onClick={onRetry}>
        Erneut versuchen
      </Button>
    </div>
  );
}

function starters(of: TalkOf) {
  return (
    <div className="flex flex-col gap-3">
      <p className="text-[22px] leading-snug font-semibold">Was möchtest du über dein Archiv wissen?</p>
      {of.starters.map((starter) => (
        <button key={starter} type="button" onClick={() => void of.ask.askText(starter)} className={OFFERED_CLASS}>
          {starter}
        </button>
      ))}
    </div>
  );
}

function askForm(of: TalkOf) {
  const { ask } = of;
  const runsHere = ask.pending !== null && ask.pendingIn === of.chosen;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    void ask.askText(ask.question.trim());
  };
  return (
    <form onSubmit={submit} className={cn("mx-auto flex w-full", TALK_WIDTH, "flex-col gap-2 px-6 pb-2")}>
      <div className="flex items-end gap-2 rounded-[12px] bg-field p-2 shadow-[inset_0_0_0_1px_var(--line-strong)]">
        <textarea
          aria-label="Frage"
          rows={1}
          value={ask.question}
          onChange={(event) => ask.setQuestion(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape" && runsHere) {
              event.stopPropagation();
              ask.stop();
            }
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }
          }}
          placeholder="Frage an dein Archiv"
          className="max-h-40 min-h-(--control-height) flex-1 resize-none bg-transparent px-2 py-1.5 text-body text-fg outline-none field-sizing-content"
        />
        {runsHere ? <Button kind="primary" icon="stop" label="Stoppen" title="Stoppen (Esc)" onClick={ask.stop} /> : <Button type="submit" kind="primary" icon="upload" label="Fragen" busy={ask.pending !== null} disabled={!ask.question.trim()} />}
      </div>
      <div className="flex items-center gap-3 text-small text-fg-muted">
        <div className="w-44">
          <SelectField label="Bereich" value={of.range} onChange={of.setRange} options={[{ value: "", label: "Ganzes Archiv" }, ...of.years.map((year) => ({ value: String(year), label: String(year) }))]} />
        </div>
        <div className="w-48">
          <SelectField label="Antwort" value={of.depth} onChange={(value) => of.setDepth(value as DepthChosen)} options={DEPTHS} />
        </div>
        <span>Das Modell läuft auf diesem Rechner.</span>
      </div>
    </form>
  );
}

type ColumnsOf = Jumps & { talk: ReactNode; beside: ReturnType<typeof useBeside>; panes: ReturnType<typeof panesOf>; messages: ChatMessageRow[] | null };

/** The talk and what stands beside it: at S an opened "Aufstellung" in place of the talk, from M on windows beside it. */
function columnsBeside(of: ColumnsOf) {
  const { panes, beside, talk } = of;
  const { open, pinned, sourcesShown } = beside;
  const sideBySide = panes.windows > 0 && open !== null;
  // A second column only for a pinned "Aufstellung" that is not the open one, so no column stands empty and "Quellen"
  // keep their hill in the last one.
  const pinnedApart = pinned !== null && !sameAt(pinned, open);
  const breakdownOpen = open !== null && (panes.windows > 0 || panes.breakdown === "card");
  const openMessage = of.messages?.find((message) => message.id === open?.message) ?? null;
  const columns = sideBySide ? (panes.sources && sourcesShown ? (panes.windows > 1 && pinnedApart ? COLUMNS_PINNED : COLUMNS_SOURCES) : COLUMNS_BESIDE) : COLUMNS_ONE;
  const close = () => beside.setOpen(null);
  return (
    <div className={cn("relative grid min-h-0 min-w-0 gap-4", columns)}>
      {panes.breakdown === "card" && breakdownOpen ? (
        <div className="flex min-h-0 flex-col gap-2">
          <Button kind="plain" icon="back" className="self-start" onClick={close}>
            Zurück zum Chat
          </Button>
          <OpenBreakdown key={`${open?.message}-${open?.index}`} at={open} shape="card" onClose={close} onBookings={of.onBookings} onBooking={of.onOpenBooking} />
        </div>
      ) : (
        talk
      )}
      {sideBySide && <OpenBreakdown key={`${open?.message}-${open?.index}`} at={open} shape={panes.breakdown} pinned={pinned !== null && sameAt(pinned, open)} onPin={panes.windows > 1 ? () => beside.setPinned(pinned ? null : open) : undefined} onClose={close} onBookings={of.onBookings} onBooking={of.onOpenBooking} />}
      {sideBySide && panes.windows > 1 && pinned && pinnedApart && <OpenBreakdown key={`${pinned.message}-${pinned.index}`} at={pinned} shape={panes.breakdown} pinned onPin={() => beside.setPinned(null)} onClose={() => beside.setPinned(null)} onBookings={of.onBookings} onBooking={of.onOpenBooking} />}
      {sideBySide && panes.sources && sourcesShown && <SourcesWindow message={openMessage} onOpenDocument={of.onOpenDocument} onOpenBooking={of.onOpenBooking} />}
      {/* "Quellen" fold away by a hill on their edge and come back by one on the edge of the window beside them. Both stand in the last column of the grid. */}
      {sideBySide && panes.sources && (
        <EdgeHill
          grows={sourcesShown ? "left" : "right"}
          points={sourcesShown ? "right" : "left"}
          fill="var(--surface)"
          label={sourcesShown ? "Quellen ausblenden" : "Quellen einblenden"}
          title={sourcesShown ? "Quellen ausblenden" : "Quellen einblenden"}
          onClick={() => beside.setSourcesShown(!sourcesShown)}
          className={cn("col-start-[-2] col-end-[-1] row-start-1 row-end-2", sourcesShown ? "right-full peer-hover/sources:opacity-100" : "left-full peer-hover/beside:opacity-100")}
        />
      )}
    </div>
  );
}

function OpenBreakdown({ at, shape, pinned, onPin, onClose, onBookings, onBooking }: { at: BreakdownAt | null; shape: BreakdownShape; pinned?: boolean; onPin?: () => void; onClose: () => void; onBookings: (jump: BookingJump) => void; onBooking: (booking: number) => void }) {
  const { made, failure } = useBreakdown(at?.message ?? null, at?.index ?? 0);
  return <BreakdownWindow made={made} failure={failure} shape={shape} pinned={pinned} onPin={onPin} onClose={onClose} onBookings={onBookings} onBooking={onBooking} />;
}

/** "Chat löschen?": its refusal stays until the dialog is closed by its frame. */
function DeleteChat({ open, chosen, onCancel, onDeleted }: { open: boolean; chosen: number | null; onCancel: () => void; onDeleted: () => void }) {
  const [deleteFailed, setDeleteFailed] = useState<string | null>(null);
  const remove = () => {
    if (chosen === null) return;
    void commands.deleteChat(chosen).then((result) => {
      if (result.status === "error") {
        setDeleteFailed(result.error.message);
        return;
      }
      setDeleteFailed(null);
      onDeleted();
    });
  };
  return (
    <Dialog
      open={open}
      onClose={() => {
        onCancel();
        setDeleteFailed(null);
      }}
      size="narrow"
      title="Chat löschen?"
      actions={
        <>
          <Button onClick={onCancel}>Abbrechen</Button>
          <Button kind="danger" icon="trash" onClick={remove}>
            Löschen
          </Button>
        </>
      }
    >
      <Failure text={deleteFailed} />
    </Dialog>
  );
}

function RenameChat({ chat, onClose, onRenamed }: { chat: ChatRow | null; onClose: () => void; onRenamed: () => void }) {
  const [title, setTitle] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    setTitle(chat?.title ?? "");
    setFailure(null);
  }, [chat]);
  const save = async () => {
    if (!chat) return;
    const result = await commands.renameChat(chat.id, title);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    onClose();
    onRenamed();
  };
  return (
    <Dialog
      open={chat !== null}
      onClose={onClose}
      size="narrow"
      title="Wie soll der Chat heißen?"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void save()}>
            Umbenennen
          </Button>
        </>
      }
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <TextField label="Name" value={title} onChange={setTitle} />
        <Failure text={failure} />
      </form>
    </Dialog>
  );
}
