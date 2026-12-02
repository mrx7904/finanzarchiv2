import { lazy, Suspense, useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import { KEYS, type KeyId, isKey, keyLabel } from "./keys";
import { type MenuActions, handlersOfKeys } from "./menu";
import { type LoadedStatus, describeLoaded } from "./archive-status";
import { type JoinedCard, type QuickHits, commands, events } from "./bindings";
import { OpenJoined } from "./joined/Together";
import { DropMark, useDrop } from "./intake/DropMark";
import { Documents } from "./documents/Documents";
import { Evaluations } from "./evaluations/Evaluations";
import { Start } from "./start/Start";
import { Taxes } from "./taxes/Taxes";
import { Chat } from "./chat/Chat";
import { OrdersPage } from "./documents/Orders";
import { IntakeLine } from "./intake/IntakeLine";
import { useIntakeChanged } from "./intake/useIntakeChanged";
import { Accounts } from "./money/Accounts";
import { Bookings } from "./money/Bookings";
import { RecurringPage } from "./money/Recurring";
import { moneyPath } from "./money/describe";
import { bookingSpot, initialNav, navFromUrl, navigate, type EvaluationsPage, type ViewId } from "./navigation";
import { reviewPath } from "./review/keys";
import { Review } from "./review/Review";
import { Settings, settingsPages, type SettingsPageId } from "./settings/Settings";
import { AppShell, Icon, Kbd, QuickSearch, SidebarRow, applySize, isMac, readFlag, readSize, sizeStep, useQuickSearchKey, writeLayout, type IconName, type SearchEntry } from "./ui";

// The showcase of the design system (#07), only in the dev build: the branch is removed from the release.
const Showcase = import.meta.env.DEV ? lazy(() => import("./showcase/Showcase").then((module) => ({ default: module.Showcase }))) : null;

function useHash() {
  const [hash, setHash] = useState(window.location.hash);
  useEffect(() => {
    const onChange = () => setHash(window.location.hash);
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return hash;
}

/** The views in the sidebar, in their groups without a title. A view not built yet is not listed (#44). */
const groups: { id: ViewId; label: string; icon: IconName }[][] = [
  [
    { id: "start", label: "Start", icon: "home" },
    { id: "review", label: "Prüfen", icon: "check" },
  ],
  [
    { id: "documents", label: "Dokumente", icon: "document" },
    { id: "accounts", label: "Konten", icon: "card" },
  ],
  [
    { id: "evaluations", label: "Auswertungen", icon: "upDown" },
    { id: "taxes", label: "Steuern", icon: "scale" },
    { id: "chat", label: "Chat", icon: "mail" },
  ],
];

/** What the quick search finds beside the views: documents, accounts, parties and bookings, loaded when it opens. */
/** What the core found for the text typed into the quick search (#80), at most 20 per group. */
type Findings = QuickHits;

// The frame of the views (#44, knowledge/decision-views.md): the sidebar of the views, one navigation state with the
// way back of jumps, the intake at the foot, the quick search from everywhere. Its top bar is the title bar of the
// window (decision-app-shell.md).
export function App() {
  const hash = useHash();
  const [loaded, setLoaded] = useState<LoadedStatus | null>(null);
  // The dev server may name a place in its URL, for the check of the views (#51).
  const [nav, dispatch] = useReducer(navigate, initialNav, (start) => (import.meta.env.DEV ? navFromUrl(start, window.location.search) : start));
  const [waiting, setWaiting] = useState(0);
  const [searching, setSearching] = useState(false);
  // The focus of Prüfen (#54) hides the sidebar.
  const [focusing, setFocusing] = useState(false);
  // The focus belongs to Prüfen and ends when the owner leaves it (#59).
  useEffect(() => {
    if (nav.view !== "review") setFocusing(false);
  }, [nav.view]);
  // The sidebar folded to a rail, and the size of the view (#53), kept on the computer.
  const [rail, setRailHere] = useState(() => readFlag("rail", false));
  const setRail = useCallback((on: boolean) => {
    setRailHere(on);
    writeLayout("rail", on ? true : null);
  }, []);
  const [findings, setFindings] = useState<Findings | null>(null);
  const countWaiting = () =>
    // failure: the count keeps its value, Prüfen shows its own failure.
    void commands.reviewGroups().then((result) => {
      if (result.status === "ok") setWaiting(result.data.reduce((sum, group) => sum + group.count, 0));
    });
  useEffect(countWaiting, []);
  useIntakeChanged(countWaiting);

  useEffect(() => {
    // failure: the answer goes whole to `describeLoaded`, which says what failed.
    commands.appStatus().then(setLoaded, () =>
      setLoaded({ status: "error", error: { kind: "internal", message: "Der Kern antwortet nicht. Bitte starte Finanzarchiv neu." } }),
    );
  }, []);

  // `?drop` in the dev build shows the mark of a drag, for `npm run check:views` (#72).
  const drop = useDrop(import.meta.env.DEV && new URLSearchParams(window.location.search).has("drop"));
  const back = useCallback(() => dispatch({ type: "back" }), []);
  // What the entries of the menu bar of the Mac do, and the keys with an entry run the very same (#75, src/menu.ts).
  const menuActions = useMemo<MenuActions>(() => {
    const resize = (step: "+" | "-" | "0") => {
      const size = sizeStep(readSize(), step);
      writeLayout("size", size === "mittel" ? null : size);
      void applySize(size);
      // Einstellungen › Darstellung follows the keys (#141).
      window.dispatchEvent(new CustomEvent("finanzarchiv:size", { detail: size }));
    };
    return {
      settings: () => dispatch({ type: "go", view: "settings" }),
      import: () => {
        dispatch({ type: "go", view: "documents" });
        // failure: the line of the intake in Dokumente says what came in and what was refused.
        void commands.importFiles();
      },
      back,
      sidebar: () =>
        setRailHere((on) => {
          writeLayout("rail", on ? null : true);
          return !on;
        }),
      larger: () => resize("+"),
      smaller: () => resize("-"),
      normal: () => resize("0"),
    };
  }, [back]);
  useEffect(() => {
    const handlers = Object.entries(handlersOfKeys(menuActions)) as [KeyId, () => void][];
    const onKey = (event: KeyboardEvent) => {
      if (isKey("find", event)) {
        // Strg+F puts the cursor into the search of the view, when it has one (#72).
        const search = document.querySelector<HTMLInputElement>("main [data-search], [data-search]");
        if (search) {
          event.preventDefault();
          search.focus();
          search.select();
        }
        return;
      }
      const handler = handlers.find(([key]) => isKey(key, event));
      if (!handler) return;
      event.preventDefault();
      handler[1]();
    };
    window.addEventListener("keydown", onKey);
    const stop = events.menuChosen.listen((event) => menuActions[event.payload.entry]());
    return () => {
      window.removeEventListener("keydown", onKey);
      void stop.then((unlisten) => unlisten());
    };
  }, [menuActions]);

  // Nothing of the archive is loaded when the search opens; the core answers the text 150 ms after the last key, and an
  // answer to an older text is thrown away (#80).
  const asked = useRef(0);
  const queryTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [searchFailure, setSearchFailure] = useState<string | null>(null);
  const ask = useCallback((text: string) => {
    if (queryTimer.current !== null) clearTimeout(queryTimer.current);
    const mine = ++asked.current;
    if (text.trim() === "") {
      setFindings(null);
      return;
    }
    queryTimer.current = setTimeout(() => {
      void commands.quickSearch(text).then((result) => {
        if (mine !== asked.current) return;
        if (result.status === "ok") {
          setFindings(result.data);
          setSearchFailure(null);
        } else setSearchFailure(result.error.message);
      });
    }, 150);
  }, []);
  const openSearch = useCallback(() => {
    // An answer to the text of the search before, or its failure, never stands in the search opened now (#141).
    if (queryTimer.current !== null) clearTimeout(queryTimer.current);
    asked.current += 1;
    setFindings(null);
    setSearchFailure(null);
    setSearching(true);
  }, []);
  useQuickSearchKey(openSearch);

  if (Showcase && hash === "#gestaltung") {
    return (
      <Suspense fallback={null}>
        <Showcase />
      </Suspense>
    );
  }

  const ready = loaded?.status === "ok" && loaded.data.archive.state === "ready";
  if (loaded && !ready) return <ArchiveProblem loaded={loaded} />;

  const { review, documents, accounts } = nav.places;
  const openDocument = (document: number) => dispatch({ type: "jump", to: { view: "documents", place: { focus: document, orders: false } } });
  /** A jump to one booking, chosen in "Umsätze" with its detail (#58). */
  const openBooking = (booking: number) => dispatch({ type: "jump", to: bookingSpot(booking) });
  /** A card of the picture "Zusammenhang" (#73): the thing in its view, the arrow leads back. */
  const openJoined = (card: JoinedCard) => {
    if (card.document != null) openDocument(card.document);
    else if (card.booking != null) openBooking(card.booking);
    else if (card.account != null) dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: { id: card.account, name: card.name }, text: "" } } });
    else if (card.party != null) dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter: { party: card.party, label: card.name } } } });
  };
  const openSettings = (page: SettingsPageId) => {
    dispatch({ type: "set", spot: { view: "settings", place: { page } } });
    dispatch({ type: "go", view: "settings" });
  };
  /** A page under Auswertungen, or the view itself (#65). The page is a move inside the view, the arrow leads back. */
  const openEvaluations = (page: EvaluationsPage | undefined) => {
    if (nav.view === "evaluations") dispatch({ type: "set", spot: { view: "evaluations", place: { ...nav.places.evaluations, page } } });
    else dispatch({ type: "jump", to: { view: "evaluations", place: { ...nav.places.evaluations, page } } });
  };
  const entries: SearchEntry[] = searchEntries({ findings, go: (view) => dispatch({ type: "go", view }), openDocument, openBookings: (bookingsOf, text) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf, text } } }), openParty: (party, name) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter: { party, label: name } } } }), openBooking, openSettings, openEvaluations, back: nav.back.length > 0 ? back : null });
  const settingsLabel = settingsPages.find((entry) => entry.id === nav.places.settings.page)?.label ?? "";

  return (
    <OpenJoined.Provider value={openJoined}>
      <AppShell
        rail={rail}
        onRail={ready ? () => setRail(!rail) : undefined}
        railKeys={keyLabel(KEYS.sidebar, isMac)}
        backKeys={keyLabel(KEYS.back, isMac)}
        onBack={nav.back.length > 0 ? back : undefined}
        path={
          !ready
            ? [{ label: "Finanzarchiv" }]
            : nav.view === "review"
              ? reviewPath(review.group?.label ?? null, review.question?.name ?? null, {
                  toStart: () => dispatch({ type: "set", spot: { view: "review", place: { group: null, question: null } } }),
                  toGroup: () => dispatch({ type: "set", spot: { view: "review", place: { group: review.group, question: null } } }),
                })
              : nav.view === "accounts" && accounts.recurring
                ? [{ label: "Konten", onSelect: () => dispatch({ type: "set", spot: { view: "accounts", place: { bookingsOf: undefined, text: "" } } }) }, { label: "Wiederkehrend" }]
                : nav.view === "accounts"
                ? moneyPath(accounts.bookingsOf?.name ?? null, accounts.bookingsOf !== undefined, {
                    toAccounts: () => dispatch({ type: "set", spot: { view: "accounts", place: { bookingsOf: undefined, text: "" } } }),
                  })
                : nav.view === "evaluations"
                  ? nav.places.evaluations.page
                    ? [{ label: "Auswertungen", onSelect: () => openEvaluations(undefined) }, { label: EVALUATION_PAGES[nav.places.evaluations.page] }]
                    : [{ label: "Auswertungen" }]
                : nav.view === "start"
                  ? [{ label: "Start" }]
                : nav.view === "taxes"
                  ? [{ label: "Steuern" }]
                : nav.view === "chat"
                  ? [{ label: "Chat" }]
                : nav.view === "settings"
                  ? [{ label: "Einstellungen", onSelect: () => openSettings("ordner") }, { label: settingsLabel }]
                  : documents.orders
                    ? [{ label: "Dokumente", onSelect: () => dispatch({ type: "set", spot: { view: "documents", place: { ...documents, orders: false } } }) }, { label: "Bestellungen" }]
                    : [{ label: "Dokumente" }]
        }
        sidebar={
          ready && !(focusing && nav.view === "review") ? (
            <div className={`flex min-h-0 flex-1 flex-col gap-4 pb-3 ${rail ? "items-center px-2" : "px-3"}`}>
              {rail ? (
                <button type="button" aria-label="Suchen" title={`Suchen (${keyLabel(KEYS.quickSearch, isMac)})`} onClick={openSearch} className="flex size-8 items-center justify-center rounded-row bg-field text-fg-muted shadow-[inset_0_0_0_1px_var(--line)]">
                  <Icon name="search" size={15} />
                </button>
              ) : (
              <button
                type="button"
                onClick={openSearch}
                className="flex h-(--control-height) items-center gap-2 rounded-control bg-field px-2.5 text-fg-muted shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:text-fg"
              >
                <Icon name="search" size={15} />
                <span className="flex-1 text-left">Suchen</span>
                <Kbd>{isMac ? "⌘" : "Strg"}</Kbd>
                <Kbd>K</Kbd>
              </button>
              )}
              <nav aria-label="Ansichten" className="flex flex-1 flex-col gap-4">
                {groups.map((group) => (
                  <ul key={group[0]?.id} className="flex flex-col gap-px">
                    {group.map((entry) => (
                      <li key={entry.id}>
                        <SidebarRow
                          rail={rail}
                          label={entry.label}
                          icon={entry.icon}
                          count={entry.id === "review" ? waiting : undefined}
                          selected={nav.view === entry.id}
                          onSelect={() => dispatch({ type: "go", view: entry.id })}
                        />
                      </li>
                    ))}
                  </ul>
                ))}
              </nav>
              <div className="flex flex-col gap-px">
                <IntakeLine rail={rail} onModel={() => openSettings("modell")} />
                <SidebarRow rail={rail} label="Einstellungen" icon="gear" selected={nav.view === "settings"} onSelect={() => dispatch({ type: "go", view: "settings" })} />
              </div>
            </div>
          ) : undefined
        }
      >
        {!loaded ? null : nav.view === "documents" && documents.orders ? (
          <OrdersPage onOpenDocument={openDocument} />
        ) : nav.view === "documents" ? (
          <Documents
            focus={documents.focus}
            initialState={documents.state}
            onChoose={(focus) => dispatch({ type: "set", spot: { view: "documents", place: { focus, orders: false } } })}
            onJump={openDocument}
            onOpenBooking={openBooking}
            onQuestion={(at) => dispatch({ type: "jump", to: { view: "review", place: at } })}
            onOrders={() => dispatch({ type: "set", spot: { view: "documents", place: { ...documents, orders: true } } })}
            onWaitingChanged={countWaiting}
          />
        ) : nav.view === "chat" ? (
          <Chat onOpenDocument={openDocument} onOpenBooking={openBooking} onBookings={(filter) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter } } })} />
        ) : nav.view === "taxes" ? (
          <Taxes onOpenDocument={openDocument} onOpenBooking={openBooking} />
        ) : nav.view === "start" ? (
          <Start
            onOpenDocument={openDocument}
            onBooking={openBooking}
            onBookings={(filter) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter } } })}
            onRecurring={() => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: undefined, text: "", recurring: true } } })}
            onSalary={() => openEvaluations("gehalt")}
            onTarget={(target) => {
              if (target.view === "review") dispatch({ type: "go", view: "review" });
              else if (target.view === "evaluations") dispatch({ type: "go", view: "evaluations" });
              else if (target.view === "orders") dispatch({ type: "jump", to: { view: "documents", place: { focus: null, orders: true } } });
              else if (target.view === "documents") dispatch({ type: "jump", to: { view: "documents", place: { focus: null, orders: false, state: target.state } } });
              else if (target.view === "accounts") dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: undefined, text: "" } } });
              else openSettings(target.page);
            }}
          />
        ) : nav.view === "evaluations" ? (
          <Evaluations
            year={nav.places.evaluations.year}
            page={nav.places.evaluations.page}
            onPage={openEvaluations}
            onOpenDocument={openDocument}
            onYear={(year) => dispatch({ type: "set", spot: { view: "evaluations", place: { ...nav.places.evaluations, year } } })}
            onBookings={(filter) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter } } })}
            onRecurring={() => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: undefined, text: "", recurring: true } } })}
            onBooking={openBooking}
          />
        ) : nav.view === "settings" ? (
          <Settings page={nav.places.settings.page} onPage={openSettings} onBookings={(filter) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text: "", filter } } })} version={loaded.status === "ok" ? loaded.data.version : null} />
        ) : nav.view === "review" ? (
          <main className="flex min-h-0 flex-1 flex-col items-center gap-6 overflow-y-auto px-8 py-8">
            <Review at={review} onAt={(at) => dispatch({ type: "set", spot: { view: "review", place: at } })} onAnswered={countWaiting} focusing={focusing} onFocus={setFocusing} />
          </main>
        ) : (
          <>
            {accounts.recurring ? (
              <RecurringPage onBookings={(text) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: null, text } } })} onBooking={openBooking} />
            ) : accounts.bookingsOf === undefined ? (
              <Accounts
                onOpenDocument={openDocument}
                onReview={() => dispatch({ type: "go", view: "review" })}
                onRecurring={() => dispatch({ type: "set", spot: { view: "accounts", place: { bookingsOf: undefined, text: "", recurring: true } } })}
                onOpen={(account) =>
                  dispatch({ type: "set", spot: { view: "accounts", place: { bookingsOf: account ? { id: account.id, name: account.name } : null, text: "" } } })
                }
                onBookings={(account, filter) => dispatch({ type: "jump", to: { view: "accounts", place: { bookingsOf: account, text: "", filter } } })}
              />
            ) : (
              <Bookings
                account={accounts.bookingsOf ?? null}
                text={accounts.text}
                filter={accounts.filter}
                booking={accounts.booking}
                onOpenDocument={openDocument}
                onClearText={() => dispatch({ type: "set", spot: { view: "accounts", place: { ...accounts, text: "" } } })}
                onClearFilter={() => dispatch({ type: "set", spot: { view: "accounts", place: { ...accounts, filter: undefined } } })}
                onRenamed={(name) =>
                  accounts.bookingsOf && dispatch({ type: "set", spot: { view: "accounts", place: { ...accounts, bookingsOf: { ...accounts.bookingsOf, name } } } })
                }
                onRemoved={() => dispatch({ type: "set", spot: { view: "accounts", place: { bookingsOf: undefined, text: "" } } })}
              />
            )}
          </>
        )}
      </AppShell>
      <QuickSearch open={searching} onClose={() => setSearching(false)} entries={entries} onQuery={ask} failure={searchFailure} />
      <DropMark over={drop.over} taken={drop.taken} />
    </OpenJoined.Provider>
  );
}

type SearchContext = {
  findings: Findings | null;
  go: (view: ViewId) => void;
  openDocument: (document: number) => void;
  openBookings: (bookingsOf: { id: number; name: string } | null, text: string) => void;
  openBooking: (booking: number) => void;
  /** The bookings of a party, all of them (#80). */
  openParty?: (party: number, name: string) => void;
  openSettings: (page: SettingsPageId) => void;
  /** A page under Auswertungen (#65). */
  openEvaluations?: (page: EvaluationsPage) => void;
  back: (() => void) | null;
};

/** The names of the pages under Auswertungen in the path and the quick search (#65). */
const EVALUATION_PAGES: Record<EvaluationsPage, string> = { gehalt: "Gehalt", spartipps: "Spartipps" };

/** What the quick search finds and runs (rule 22): the views, the actions, and what the archive holds. */
export function searchEntries({ findings, go, openDocument, openBookings, openBooking, openParty, openSettings, openEvaluations, back }: SearchContext): SearchEntry[] {
  const entries: SearchEntry[] = groups.flat().map((view) => ({ id: `view:${view.id}`, group: "Ansichten", label: view.label, icon: view.icon, onSelect: () => go(view.id) }));
  entries.push({ id: "view:settings", group: "Ansichten", label: "Einstellungen", icon: "gear", onSelect: () => go("settings") });
  for (const page of settingsPages) {
    entries.push({ id: `settings:${page.id}`, group: "Einstellungen", label: page.label, keywords: [page.words], icon: page.icon, onSelect: () => openSettings(page.id) });
  }
  if (openEvaluations) {
    for (const [page, label] of Object.entries(EVALUATION_PAGES) as [EvaluationsPage, string][]) {
      entries.push({ id: `evaluations:${page}`, group: "Auswertungen", label, keywords: [page === "gehalt" ? "Lohn Brutto Netto Lohnabrechnung" : "Sparen Hinweise Tipps"], icon: "upDown", onSelect: () => openEvaluations(page) });
    }
  }
  if (back) entries.push({ id: "action:back", group: "Aktionen", label: "Zurück", icon: "back", onSelect: back });
  entries.push({ id: "action:pause", group: "Aktionen", label: "Eingang pausieren oder fortsetzen", icon: "inbox", onSelect: () => void togglePause() });
  if (Showcase) entries.push({ id: "action:showcase", group: "Aktionen", label: "Gestaltung ansehen", icon: "more", onSelect: () => (window.location.hash = "gestaltung") });
  if (!findings) return entries;
  // Found by the core: each passes the filter of the field (`found`), whatever matched in the core (#80).
  for (const document of findings.documents) {
    entries.push({ id: `document:${document.id}`, group: "Dokumente", label: document.name, detail: document.detail ?? undefined, found: true, icon: "document", onSelect: () => openDocument(document.id) });
  }
  for (const account of findings.accounts) {
    entries.push({ id: `account:${account.id}`, group: "Konten", label: account.name, found: true, icon: "card", onSelect: () => openBookings({ id: account.id, name: account.name }, "") });
  }
  for (const party of findings.parties) {
    entries.push({ id: `party:${party.id}`, group: "Partner", label: party.name, detail: party.detail ?? undefined, found: true, icon: "receipt", onSelect: () => (openParty ? openParty(party.id, party.name) : openBookings(null, party.name)) });
  }
  for (const booking of findings.bookings) {
    entries.push({ id: `booking:${booking.id}`, group: "Buchungen", label: booking.name, detail: booking.detail ?? undefined, found: true, icon: "card", onSelect: () => openBooking(booking.id) });
  }
  return entries;
}

async function togglePause() {
  // failure: the line of the intake shows whether it is paused, a key that failed leaves it as it was.
  const overview = await commands.intakeOverview();
  if (overview.status === "ok") await commands.setIntakePaused(!overview.data.paused);
}

/** A damaged or missing archive replaces every view, sidebar included, by one page: the sentence and the snapshots. */
function ArchiveProblem({ loaded }: { loaded: LoadedStatus }) {
  const line = describeLoaded(loaded);
  const archive = loaded.status === "ok" ? loaded.data.archive : null;
  const snapshots = archive && archive.state !== "ready" ? archive.snapshots : [];
  return (
    <AppShell path={[{ label: "Finanzarchiv" }]}>
      <main className="flex min-h-0 flex-1 flex-col items-center justify-center gap-5 overflow-y-auto px-8 py-8">
        <p className="max-w-xl text-center text-danger">{line.text}</p>
        {snapshots.length > 0 && (
          <ul aria-label="Sicherungen" className="flex w-full max-w-md flex-col gap-px rounded-panel bg-surface p-1 shadow-panel">
            {snapshots.map((snapshot) => (
              <li key={snapshot.name} className="flex h-10 items-center gap-3 rounded-row px-3">
                <Icon name="folder" size={16} className="text-fg-muted" />
                <span className="flex-1 truncate">{new Date(snapshot.takenAt).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" })}</span>
              </li>
            ))}
          </ul>
        )}
      </main>
    </AppShell>
  );
}
