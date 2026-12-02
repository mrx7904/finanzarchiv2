import { type FormEvent, type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { useModelMissing } from "../intake/useModelMissing";
import { type ChatMessageRow, type ChatRow, type ChatStep, commands, events } from "../bindings";
import type { BookingJump } from "../navigation";
import { BarActions, Button, Dialog, EdgeHill, Failure, Icon, Menu, SelectField, Spinner, TextField, cn, columnStyle, useColumn, useViewStep } from "../ui";
import { BreakdownCard, BreakdownWindow, SourcesWindow, useBreakdown } from "./Breakdown";
import { type Mark, chatGroups, groupMarks, panesOf, sentencesWithMarks } from "./panes";

// "Chat" (#42, knowledge/decision-chat.md) in four steps (#90, docs/entwurf-layout/Chat*.dc.html), after what Claude
// Desktop does and not how it looks: the chats at the left by "Angeheftet", "Heute", "Letzte 7 Tage" and "Früher", the
// talk as one calm column of at most 780 px in the middle of its room, the lookups of an answer as one line to unfold
// above it, its sources as marks after the sentence they prove, and what an answer worked out as an "Aufstellung":
// a card at S, a window beside the talk from M on, two at XL, with "Quellen" from L on. The model looks up through fixed
// lookups, code checks every amount, the "Aufstellung" is made by the core from the bookings.
export function Chat({ onOpenDocument, onOpenBooking, onBookings }: { onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void; onBookings: (jump: BookingJump) => void }) {
  const [chats, setChats] = useState<ChatRow[]>([]);
  // In the dev build the address may choose a chat, so the check of the views sees one open (#90).
  const [chosen, setChosen] = useState<number | null>(() => (import.meta.env.DEV && new URLSearchParams(window.location.search).has("chat") ? Number(new URLSearchParams(window.location.search).get("chat")) : null));
  const [messages, setMessages] = useState<ChatMessageRow[]>([]);
  const [question, setQuestion] = useState("");
  const [asking, setAsking] = useState<string | null>(null);
  // The lookups of the answer being made, as the core tells them (#90).
  const [liveSteps, setLiveSteps] = useState<ChatStep[]>([]);
  useEffect(() => {
    const stop = events.chatStepDone.listen((event) => setLiveSteps((before) => [...before, event.payload.step]));
    return () => {
      void stop.then((unlisten) => unlisten());
    };
  }, []);
  const [error, setError] = useState<string | null>(null);
  const [listFailed, setListFailed] = useState<string | null>(null);
  const [deleteFailed, setDeleteFailed] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [renaming, setRenaming] = useState<ChatRow | null>(null);
  const [search, setSearch] = useState("");
  const [found, setFound] = useState<number[] | null>(null);
  const [starters, setStarters] = useState<string[]>([]);
  const [years, setYears] = useState<number[]>([]);
  /** The range of the field: "" for the whole archive, else a year (#90). */
  const [range, setRange] = useState("");
  /** The answer whose "Aufstellung" and "Quellen" stand open, and one pinned beside it at XL. */
  const [open, setOpen] = useState<{ message: number; index: number } | null>(null);
  const [pinned, setPinned] = useState<{ message: number; index: number } | null>(null);
  const [sourcesShown, setSourcesShown] = useState(true);
  /** The chat the pending question was asked in, so it stands only there (#134). */
  const [askingIn, setAskingIn] = useState<number | null>(null);
  const chosenNow = useRef(chosen);
  useEffect(() => {
    chosenNow.current = chosen;
    // What stood beside the talk belongs to the chat chosen before (#134).
    setOpen(null);
    setPinned(null);
  }, [chosen]);
  const modelMissing = useModelMissing();
  const end = useRef<HTMLDivElement>(null);
  const [width, divider] = useColumn({ key: "chat.list", initial: 280, least: 220, most: 440, side: "left", label: "Breite der Chats" });
  const step = useViewStep();
  const panes = panesOf(step);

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
  // The chats are searched in the core, 200 ms after the last key.
  useEffect(() => {
    const text = search.trim();
    if (!text) {
      setFound(null);
      return;
    }
    let current = true;
    const timer = window.setTimeout(() => {
      void commands.searchChats(text).then((result) => {
        if (!current) return;
        if (result.status === "ok") setFound(result.data);
        else setListFailed(result.error.message);
      });
    }, 200);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [search]);
  useEffect(() => {
    if (chosen === null) {
      setMessages([]);
      return;
    }
    let current = true;
    void commands.chatMessages(chosen).then((result) => {
      if (!current) return;
      if (result.status === "ok") setMessages(result.data);
      setError(result.status === "error" ? result.error.message : null);
    });
    return () => {
      current = false;
    };
  }, [chosen]);
  // The field takes the range kept with the chosen chat, also when the chats load after the choice.
  const keptRange = chats.find((chat) => chat.id === chosen)?.range ?? null;
  useEffect(() => {
    setRange(keptRange ? String(keptRange) : "");
  }, [chosen, keptRange]);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [messages, asking]);
  // The newest answer with an "Aufstellung" opens it beside the talk from M on.
  useEffect(() => {
    const last = [...messages].reverse().find((message) => message.breakdowns > 0);
    if (last && panes.windows > 0) setOpen({ message: last.id, index: 0 });
  }, [messages, panes.windows > 0]);

  const askText = async (text: string) => {
    if (!text || asking) return;
    const askedIn = chosen;
    setAsking(text);
    setAskingIn(askedIn);
    setLiveSteps([]);
    setQuestion("");
    setError(null);
    const result = await commands.askChat(askedIn, text, range ? Number(range) : null);
    setAsking(null);
    // The owner chose another chat meanwhile (#134): the answer stays in its own chat, nothing of it stands here.
    if (chosenNow.current !== askedIn) {
      void loadChats();
      return;
    }
    if (result.status !== "ok") {
      setError(result.error.message);
      setQuestion(text);
      return;
    }
    if (askedIn !== result.data.chat) setChosen(result.data.chat);
    else {
      const listed = await commands.chatMessages(result.data.chat);
      if (listed.status === "ok") setMessages(listed.data);
      else setError(listed.error.message);
    }
    void loadChats();
  };
  const ask = (event: FormEvent) => {
    event.preventDefault();
    void askText(question.trim());
  };
  const pin = async (chat: ChatRow) => {
    const result = await commands.pinChat(chat.id, !chat.pinned);
    if (result.status === "error") setListFailed(result.error.message);
    void loadChats();
  };

  const shownChats = found === null ? chats : chats.filter((chat) => found.includes(chat.id));
  const openMessage = messages.find((message) => message.id === open?.message) ?? null;
  const questionOf = (message: ChatMessageRow) => {
    const at = messages.indexOf(message);
    return at > 0 ? messages[at - 1]?.text : undefined;
  };
  const sideBySide = panes.windows > 0 && open !== null;
  // A second column only for a pinned "Aufstellung" that is not the open one (#151): else it stood empty and "Quellen"
  // with their hill in the wrong column.
  const pinnedApart = pinned !== null && (pinned.message !== open?.message || pinned.index !== open?.index);
  const talk = (
    <section aria-label="Unterhaltung" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto">
        {/* The one column of the app that stands in the middle: a talk is read like a letter (decision-views.md). */}
        <div className="mx-auto flex w-full max-w-[780px] flex-col gap-6 px-6 py-6">
          {messages.length === 0 && !(asking && askingIn === chosen) && (
            <div className="flex flex-col gap-3">
              <p className="text-[22px] leading-snug font-semibold">Was möchtest du über dein Archiv wissen?</p>
              {starters.map((starter) => (
                <button key={starter} type="button" onClick={() => void askText(starter)} className="self-start rounded-full bg-surface px-3.5 py-1.5 text-left shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:bg-hover">
                  {starter}
                </button>
              ))}
            </div>
          )}
          {messages.map((message) =>
            message.role === "owner" ? (
              <Question key={message.id} text={message.text} />
            ) : (
              <Answer
                key={message.id}
                message={message}
                unfolded={panes.windows > 0 && open?.message === message.id}
                card={panes.breakdown === "card"}
                onOpenDocument={onOpenDocument}
                onOpenBooking={onOpenBooking}
                onBookings={onBookings}
                onBreakdown={(index) => setOpen({ message: message.id, index })}
                onAgain={() => {
                  const asked = questionOf(message);
                  if (asked) void askText(asked);
                }}
              />
            ),
          )}
          {asking && askingIn === chosen && (
            <>
              <Question text={asking} />
              {liveSteps.length > 0 && (
                <ol aria-label="Schritte bisher" className="flex flex-col gap-0.5 border-l border-line pl-3 text-small">
                  {liveSteps.map((step, at) => (
                    <li key={at}>
                      <span className="font-medium">{step.tool}</span>
                      <span className="text-fg-muted"> · {step.asked} · </span>
                      <span>{step.found}</span>
                    </li>
                  ))}
                </ol>
              )}
              <p role="status" className="inline-flex items-center gap-2 text-fg-muted">
                <Spinner />
                {liveSteps.length === 0 ? "Sieht in deinem Archiv nach …" : "Sieht weiter nach …"}
              </p>
            </>
          )}
          <Failure text={error} />
          {modelMissing && <p className="text-small text-fg-muted">Der Chat braucht das lokale Modell. {modelMissing}</p>}
          <div ref={end} />
        </div>
      </div>
      <form onSubmit={ask} className="mx-auto flex w-full max-w-[780px] flex-col gap-2 px-6 pb-2">
        <div className="flex items-end gap-2 rounded-[12px] bg-field p-2 shadow-[inset_0_0_0_1px_var(--line-strong)]">
          <textarea
            aria-label="Frage"
            rows={1}
            value={question}
            onChange={(event) => setQuestion(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                event.currentTarget.form?.requestSubmit();
              }
            }}
            placeholder="Frage an dein Archiv"
            className="max-h-40 min-h-(--control-height) flex-1 resize-none bg-transparent px-2 py-1.5 text-body text-fg outline-none field-sizing-content"
          />
          <Button type="submit" kind="primary" icon="upload" label="Fragen" busy={asking !== null} disabled={!question.trim()} />
        </div>
        <div className="flex items-center gap-3 text-small text-fg-muted">
          <div className="w-44">
            <SelectField label="Bereich" value={range} onChange={setRange} options={[{ value: "", label: "Ganzes Archiv" }, ...years.map((year) => ({ value: String(year), label: String(year) }))]} />
          </div>
          <span>Das Modell läuft auf diesem Rechner.</span>
        </div>
      </form>
    </section>
  );
  const breakdownOpen = open !== null && (panes.windows > 0 || panes.breakdown === "card");
  const onEscape = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "Escape") return;
    const inside = (event.target as HTMLElement).closest("[data-block]")?.getAttribute("data-block");
    if (inside === "breakdown") setOpen(null);
    else if (inside === "sources") setSourcesShown(false);
  };

  return (
    <>
      <BarActions>
        {chosen !== null && <Button kind="plain" icon="trash" label="Chat löschen …" onClick={() => setDeleting(true)} />}
        <Button
          kind="primary"
          icon="plus"
          onClick={() => {
            setChosen(null);
            setOpen(null);
          }}
        >
          Neuer Chat
        </Button>
      </BarActions>
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Escape closes the window that holds the focus */}
      <div onKeyDown={onEscape} data-steps style={columnStyle("--list", width)} className="grid min-h-0 flex-1 grid-cols-[var(--list)_minmax(0,1fr)] gap-4 px-6 pt-4 pb-6">
        <section aria-label="Chats" className="relative flex min-h-0 flex-col gap-2 overflow-y-auto rounded-panel bg-surface p-2 shadow-panel">
          {divider}
          <TextField label="Chats durchsuchen" value={search} onChange={setSearch} icon="search" clearable placeholder="Chats durchsuchen" />
          {listFailed ? (
            <Failure text={listFailed} className="p-2" />
          ) : shownChats.length === 0 ? (
            <p className="p-2 text-small text-fg-muted">{found === null ? "Noch kein Chat" : "Kein Chat gefunden"}</p>
          ) : (
            chatGroups(shownChats, new Date()).map((entry) => (
              <div key={entry.group} role="group" aria-label={entry.group} className="flex flex-col">
                <span className="px-2 pt-2 pb-1 text-small font-medium text-fg-muted">{entry.group}</span>
                {entry.chats.map((chat) => (
                  <div key={chat.id} className={cn("group flex h-8 items-center rounded-row pr-1 transition-quick", chat.id === chosen ? "bg-selected" : "hover:bg-hover")}>
                    <button type="button" aria-current={chat.id === chosen} onClick={() => setChosen(chat.id)} className="h-full min-w-0 flex-1 truncate px-2 text-left">
                      {chat.title}
                    </button>
                    <Menu
                      align="end"
                      entries={[
                        { label: chat.pinned ? "Lösen" : "Anheften", onSelect: () => void pin(chat) },
                        { label: "Umbenennen …", onSelect: () => setRenaming(chat) },
                      ]}
                      trigger={(props) => <Button {...props} size="small" kind="plain" icon="more" label={`Mehr zu ${chat.title}`} />}
                    />
                  </div>
                ))}
              </div>
            ))
          )}
        </section>
        <div className={cn("relative grid min-h-0 min-w-0 gap-4", sideBySide ? (panes.sources && sourcesShown ? (panes.windows > 1 && pinnedApart ? "grid-cols-[minmax(0,1fr)_minmax(360px,520px)_minmax(360px,520px)_minmax(280px,380px)]" : "grid-cols-[minmax(0,1fr)_minmax(380px,560px)_minmax(280px,380px)]") : "grid-cols-[minmax(0,1fr)_minmax(380px,560px)]") : "grid-cols-1")}>
          {panes.breakdown === "card" && breakdownOpen ? (
            <div className="flex min-h-0 flex-col gap-2">
              <Button kind="plain" icon="back" className="self-start" onClick={() => setOpen(null)}>
                Zurück zum Chat
              </Button>
              <OpenBreakdown key={`${open?.message}-${open?.index}`} at={open} shape="card" onClose={() => setOpen(null)} onBookings={onBookings} onBooking={onOpenBooking} />
            </div>
          ) : (
            talk
          )}
          {sideBySide && <OpenBreakdown key={`${open?.message}-${open?.index}`} at={open} shape={panes.breakdown} pinned={pinned !== null && pinned.message === open?.message && pinned.index === open?.index} onPin={panes.windows > 1 ? () => setPinned(pinned ? null : open) : undefined} onClose={() => setOpen(null)} onBookings={onBookings} onBooking={onOpenBooking} />}
          {sideBySide && panes.windows > 1 && pinned && (pinned.message !== open?.message || pinned.index !== open?.index) && <OpenBreakdown key={`${pinned.message}-${pinned.index}`} at={pinned} shape={panes.breakdown} pinned onPin={() => setPinned(null)} onClose={() => setPinned(null)} onBookings={onBookings} onBooking={onOpenBooking} />}
          {sideBySide && panes.sources && sourcesShown && <SourcesWindow message={openMessage} onOpenDocument={onOpenDocument} onOpenBooking={onOpenBooking} />}
          {/* "Quellen" fold away by a hill on their edge and come back by one on the edge of the window beside them, as
              every column at the right does (#124). Both stand in the last column of the grid. */}
          {sideBySide && panes.sources && (
            <EdgeHill
              grows={sourcesShown ? "left" : "right"}
              points={sourcesShown ? "right" : "left"}
              fill="var(--surface)"
              label={sourcesShown ? "Quellen ausblenden" : "Quellen einblenden"}
              title={sourcesShown ? "Quellen ausblenden" : "Quellen einblenden"}
              onClick={() => setSourcesShown(!sourcesShown)}
              className={cn("col-start-[-2] col-end-[-1] row-start-1 row-end-2", sourcesShown ? "right-full peer-hover/sources:opacity-100" : "left-full peer-hover/beside:opacity-100")}
            />
          )}
        </div>
      </div>
      <Dialog
        open={deleting}
        onClose={() => {
          setDeleting(false);
          setDeleteFailed(null);
        }}
        size="narrow"
        title="Chat löschen?"
        actions={
          <>
            <Button onClick={() => setDeleting(false)}>Abbrechen</Button>
            <Button
              kind="danger"
              icon="trash"
              onClick={() => {
                if (chosen === null) return;
                void commands.deleteChat(chosen).then((result) => {
                  if (result.status === "error") {
                    setDeleteFailed(result.error.message);
                    return;
                  }
                  setDeleteFailed(null);
                  setDeleting(false);
                  setChosen(null);
                  void loadChats();
                });
              }}
            >
              Löschen
            </Button>
          </>
        }
      >
        <Failure text={deleteFailed} />
      </Dialog>
      <RenameChat chat={renaming} onClose={() => setRenaming(null)} onRenamed={() => void loadChats()} />
    </>
  );
}

function OpenBreakdown({ at, shape, pinned, onPin, onClose, onBookings, onBooking }: { at: { message: number; index: number } | null; shape: "card" | "tabs" | "both"; pinned?: boolean; onPin?: () => void; onClose: () => void; onBookings: (jump: BookingJump) => void; onBooking: (booking: number) => void }) {
  const { made, failure } = useBreakdown(at?.message ?? null, at?.index ?? 0);
  return <BreakdownWindow made={made} failure={failure} shape={shape} pinned={pinned} onPin={onPin} onClose={onClose} onBookings={onBookings} onBooking={onBooking} />;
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

function Question({ text }: { text: string }) {
  return <p className="max-w-[80%] self-end rounded-[14px] bg-selected px-3.5 py-2 whitespace-pre-wrap">{text}</p>;
}

function Answer({ message, unfolded, card, onOpenDocument, onOpenBooking, onBookings, onBreakdown, onAgain }: { message: ChatMessageRow; unfolded: boolean; card: boolean; onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void; onBookings: (jump: BookingJump) => void; onBreakdown: (index: number) => void; onAgain: () => void }) {
  const [stepsOpen, setStepsOpen] = useState(unfolded);
  const [copied, setCopied] = useState(false);
  useEffect(() => setStepsOpen(unfolded), [unfolded]);
  const seconds = message.steps.reduce((sum, step) => sum + step.ms, 0) / 1000;
  const parts = sentencesWithMarks(message.text, message.proofs, message.sources.length);
  const mark = (one: Mark) => {
    if (one.kind === "bookings") {
      const ids = one.ats.flatMap((at) => (typeof message.sources[at]?.booking === "number" ? [message.sources[at]?.booking as number] : []));
      const words = `${ids.length} Buchungen`;
      return (
        <button
          key={`m${one.ats.join("-")}`}
          type="button"
          title={one.ats.map((at) => message.sources[at]?.label ?? "").join(", ")}
          onClick={() => onBookings({ bookings: ids, label: `${words} der Antwort` })}
          className="mx-0.5 inline-flex h-5 max-w-48 items-center gap-1 rounded-full bg-canvas px-1.5 align-middle text-[11px] text-fg-muted shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:text-fg"
        >
          <Icon name="card" size={11} />
          <span className="truncate">{words}</span>
        </button>
      );
    }
    const at = one.at;
    const source = message.sources[at];
    if (!source) return null;
    return (
      <button
        key={`m${at}`}
        type="button"
        title={source.label}
        onClick={() => (typeof source.document === "number" ? onOpenDocument(source.document) : typeof source.booking === "number" && onOpenBooking(source.booking))}
        className="mx-0.5 inline-flex h-5 max-w-48 items-center gap-1 rounded-full bg-canvas px-1.5 align-middle text-[11px] text-fg-muted shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:text-fg"
      >
        <Icon name={typeof source.document === "number" ? "document" : "card"} size={11} />
        <span className="truncate">{source.label}</span>
      </button>
    );
  };
  return (
    <div className="flex flex-col gap-2" aria-label={`Antwort, ${message.checked} ${message.checked === 1 ? "Betrag" : "Beträge"} geprüft`}>
      {message.steps.length > 0 && (
        <div className="flex flex-col gap-1">
          <button type="button" aria-expanded={stepsOpen} onClick={() => setStepsOpen(!stepsOpen)} className="inline-flex items-center gap-1.5 self-start text-small text-fg-muted transition-quick hover:text-fg">
            <Icon name={stepsOpen ? "chevronDown" : "chevronRight"} size={12} />
            Im Archiv nachgeschlagen · {message.steps.length} {message.steps.length === 1 ? "Schritt" : "Schritte"} · {seconds.toLocaleString("de-DE", { maximumFractionDigits: 1 })} s
          </button>
          {stepsOpen && (
            <ol className="flex flex-col gap-0.5 border-l border-line pl-3 text-small">
              {message.steps.map((step, at) => (
                <li key={at}>
                  <span className="font-medium">{step.tool}</span>
                  <span className="text-fg-muted"> · {step.asked} · </span>
                  <span>{step.found}</span>
                </li>
              ))}
            </ol>
          )}
        </div>
      )}
      <p className="whitespace-pre-wrap">
        {parts.map((part, at) => (
          <span key={at}>
            {part.text}
            {groupMarks(part.marks, message.sources).map(mark)}
          </span>
        ))}
      </p>
      {message.breakdowns > 0 &&
        Array.from({ length: message.breakdowns }, (_, index) =>
          card ? <CardOf key={index} message={message.id} index={index} onOpen={() => onBreakdown(index)} /> : (
            <Button key={index} size="small" kind="plain" className="self-start" onClick={() => onBreakdown(index)}>
              Aufstellung zeigen
              <Icon name="chevronRight" size={14} />
            </Button>
          ),
        )}
      <div className="flex items-center gap-1 text-small text-fg-muted">
        <Button
          size="small"
          kind="plain"
          onClick={() => {
            // failure: a clipboard the system refuses leaves the button as it was.
            void navigator.clipboard?.writeText(message.text).then(() => setCopied(true));
          }}
        >
          {copied ? "Kopiert" : "Kopieren"}
        </Button>
        <Button size="small" kind="plain" onClick={onAgain}>
          Neu fragen
        </Button>
        {message.checked > 0 && (
          <span className="ml-auto">
            {message.checked} {message.checked === 1 ? "Betrag" : "Beträge"} geprüft
          </span>
        )}
      </div>
    </div>
  );
}

function CardOf({ message, index, onOpen }: { message: number; index: number; onOpen: () => void }) {
  const { made } = useBreakdown(message, index);
  return made ? <BreakdownCard made={made} onOpen={onOpen} /> : null;
}
