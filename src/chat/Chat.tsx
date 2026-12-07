// "Chat" (knowledge/decision-chat.md, knowledge/decision-views.md "The chat in four steps"): the model looks up through
// fixed lookups, code checks every amount, and the "Aufstellung" is made by the core from the bookings.
import { type FormEvent, type KeyboardEvent, type ReactNode, type RefObject, useEffect, useRef, useState } from "react";
import { useModelMissing } from "../intake/useModelMissing";
import { type ChatMessageRow, type ChatRow, commands } from "../bindings";
import type { BookingJump } from "../navigation";
import { BarActions, Button, Dialog, EdgeHill, Failure, Menu, SelectField, Spinner, TextField, cn, columnStyle, useColumn, useViewStep } from "../ui";
import { Answer, type Jumps, Question, lookupList } from "./Answer";
import { BreakdownWindow, SourcesWindow, useBreakdown } from "./Breakdown";
import { type BreakdownShape, chatGroups, panesOf } from "./panes";
import { type BreakdownAt, initialChat, sameAt, useAsk, useBeside, useChatList, useChatSearch, useChosenNow, useLiveSteps, useMessages, useRange } from "./useChat";

const TALK_WIDTH = "max-w-[780px]";
const COLUMNS_ONE = "grid-cols-1";
const COLUMNS_BESIDE = "grid-cols-[minmax(0,1fr)_minmax(380px,560px)]";
const COLUMNS_SOURCES = "grid-cols-[minmax(0,1fr)_minmax(380px,560px)_minmax(280px,380px)]";
const COLUMNS_PINNED = "grid-cols-[minmax(0,1fr)_minmax(360px,520px)_minmax(360px,520px)_minmax(280px,380px)]";

export function Chat({ onOpenDocument, onOpenBooking, onBookings }: Jumps) {
  const [chosen, setChosen] = useState<number | null>(initialChat);
  const [liveSteps, setLiveSteps] = useLiveSteps();
  const chosenNow = useChosenNow(chosen);
  const beside = useBeside(chosen);
  const modelMissing = useModelMissing();
  const talkEnd = useRef<HTMLDivElement>(null);
  const [width, divider] = useColumn({ key: "chat.list", initial: 280, least: 220, most: 440, side: "left", label: "Breite der Chats" });
  const panes = panesOf(useViewStep());
  const list = useChatList();
  const search = useChatSearch(list.setListFailed);
  const { messages, setTalk, error, setError, retry } = useMessages(chosen);
  const [range, setRange] = useRange(list.chats, chosen);
  const ask = useAsk({ chosen, chosenNow, range, setChosen, setTalk, setError, setLiveSteps, loadChats: list.loadChats });
  const [deleting, setDeleting] = useState(false);
  const [renaming, setRenaming] = useState<ChatRow | null>(null);
  useEffect(() => {
    talkEnd.current?.scrollIntoView({ block: "end" });
  }, [messages, ask.pending]);
  useOpenNewest(messages, panes.windows > 0, beside.setOpen);
  const jumps = { onOpenDocument, onOpenBooking, onBookings };
  const talk = talkOf({ ...jumps, messages, chosen, starters: list.starters, liveSteps, ask, error, onRetry: retry, modelMissing, talkEnd, range, setRange, years: list.years, open: beside.open, panes, onBreakdown: beside.setOpen });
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
  liveSteps: ReturnType<typeof useLiveSteps>[0];
  ask: ReturnType<typeof useAsk>;
  error: string | null;
  /** Loads the talk again after it could not be loaded. */
  onRetry: () => void;
  modelMissing: string | null;
  talkEnd: RefObject<HTMLDivElement | null>;
  range: string;
  setRange: (range: string) => void;
  years: number[];
  open: BreakdownAt | null;
  panes: ReturnType<typeof panesOf>;
  onBreakdown: (at: BreakdownAt) => void;
};

/** The talk of the chosen chat and the field to ask in: the seam of `talk.test.tsx`. */
export function talkOf(of: TalkOf) {
  const { ask, chosen } = of;
  const messages = of.messages ?? [];
  const pendingHere = ask.pending !== null && ask.pendingIn === chosen;
  const questionOf = (message: ChatMessageRow) => {
    const at = messages.indexOf(message);
    return at > 0 ? messages[at - 1]?.text : undefined;
  };
  return (
    <section aria-label="Unterhaltung" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto">
        {/* The one column of the app that stands in the middle: a talk is read like a letter (decision-views.md). */}
        <div className={cn("mx-auto flex w-full", TALK_WIDTH, "flex-col gap-6 px-6 py-6")}>
          {of.messages?.length === 0 && !pendingHere && starters(of)}
          {messages.map((message) =>
            message.role === "owner" ? (
              <Question key={message.id} text={message.text} />
            ) : (
              <Answer
                key={message.id}
                message={message}
                unfolded={of.panes.windows > 0 && of.open?.message === message.id}
                card={of.panes.breakdown === "card"}
                onOpenDocument={of.onOpenDocument}
                onOpenBooking={of.onOpenBooking}
                onBookings={of.onBookings}
                onBreakdown={(index) => of.onBreakdown({ message: message.id, index })}
                onAgain={() => {
                  const asked = questionOf(message);
                  if (asked) void ask.askText(asked);
                }}
              />
            ),
          )}
          {pendingHere && pendingQuestion(ask.pending ?? "", of.liveSteps)}
          {of.messages === null && of.error ? loadFailed(of.error, of.onRetry) : <Failure text={of.error} />}
          {of.modelMissing && <p className="text-small text-fg-muted">Der Chat braucht das lokale Modell. {of.modelMissing}</p>}
          <div ref={of.talkEnd} />
        </div>
      </div>
      {askForm(of)}
    </section>
  );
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
        <button key={starter} type="button" onClick={() => void of.ask.askText(starter)} className="self-start rounded-full bg-surface px-3.5 py-1.5 text-left shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:bg-hover">
          {starter}
        </button>
      ))}
    </div>
  );
}

function pendingQuestion(text: string, liveSteps: TalkOf["liveSteps"]) {
  return (
    <>
      <Question text={text} />
      {liveSteps.length > 0 && lookupList(liveSteps, "Schritte bisher")}
      <p role="status" className="inline-flex items-center gap-2 text-fg-muted">
        <Spinner />
        {liveSteps.length === 0 ? "Sieht in deinem Archiv nach …" : "Sieht weiter nach …"}
      </p>
    </>
  );
}

function askForm(of: TalkOf) {
  const { ask } = of;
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
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }
          }}
          placeholder="Frage an dein Archiv"
          className="max-h-40 min-h-(--control-height) flex-1 resize-none bg-transparent px-2 py-1.5 text-body text-fg outline-none field-sizing-content"
        />
        <Button type="submit" kind="primary" icon="upload" label="Fragen" busy={ask.pending !== null} disabled={!ask.question.trim()} />
      </div>
      <div className="flex items-center gap-3 text-small text-fg-muted">
        <div className="w-44">
          <SelectField label="Bereich" value={of.range} onChange={of.setRange} options={[{ value: "", label: "Ganzes Archiv" }, ...of.years.map((year) => ({ value: String(year), label: String(year) }))]} />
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
