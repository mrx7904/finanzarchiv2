import { lazy, Suspense, useCallback, useEffect, useReducer, useState } from "react";
import { AppSidebar } from "./AppSidebar";
import { type LoadedStatus, describeLoaded } from "./archive-status";
import { type QuickHits, commands } from "./bindings";
import { useHash, useKeysOfMenu, useLoadedStatus, useMenuActions, useQuickSearchAnswers, useRail, useViewKeys, useWaitingCount } from "./frameHooks";
import { useDrop, DropMark } from "./intake/DropMark";
import { OpenJoined } from "./joined/Together";
import { jumpsOf } from "./jumps";
import { KEYS, isMac, keyLabel } from "./keys";
import { initialNav, navFromUrl, navigate, type EvaluationsPage, type ViewId } from "./navigation";
import { pathOf } from "./pathOf";
import { settingsPages, type SettingsPageId } from "./settings/Settings";
import { AppShell, Icon, QuickSearch, useQuickSearchKey, type SearchEntry } from "./ui";
import { EVALUATION_PAGES, VIEW_GROUPS } from "./views";
import { ViewShown } from "./ViewShown";

// Only in the dev build: the branch is removed from the release.
const Showcase = import.meta.env.DEV ? lazy(() => import("./showcase/Showcase").then((module) => ({ default: module.Showcase }))) : null;

// The frame of the views (knowledge/decision-views.md). Its top bar is the title bar of the window
// (knowledge/decision-app-shell.md).
export function App() {
  const hash = useHash();
  // The dev server may name a place in its URL, for the check of the views.
  const [nav, dispatch] = useReducer(navigate, initialNav, (start) => (import.meta.env.DEV ? navFromUrl(start, window.location.search) : start));
  const [searching, setSearching] = useState(false);
  const [focusing, setFocusing] = useState(false);
  // The focus belongs to Prüfen and ends when the owner leaves it.
  useEffect(() => {
    if (nav.view !== "review") setFocusing(false);
  }, [nav.view]);
  const { rail, setRail, flipRail } = useRail();
  const { waiting, countWaiting } = useWaitingCount();
  const loaded = useLoadedStatus();
  // `?drop` in the dev build shows the mark of a drag, for `npm run check:views`.
  const drop = useDrop(import.meta.env.DEV && new URLSearchParams(window.location.search).has("drop"));
  const back = useCallback(() => dispatch({ type: "back" }), []);
  useKeysOfMenu(useMenuActions(dispatch, back, flipRail));
  useViewKeys(useCallback((view: ViewId) => dispatch({ type: "go", view }), []));
  const search = useQuickSearchAnswers();
  const { forget } = search;
  const openSearch = useCallback(() => {
    forget();
    setSearching(true);
  }, [forget]);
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

  const jumps = jumpsOf(dispatch, nav);
  const entries: SearchEntry[] = searchEntries({ findings: search.findings, go: jumps.go, openDocument: jumps.openDocument, openBookings: jumps.openBookings, openParty: jumps.openParty, openBooking: jumps.openBooking, openSettings: jumps.openSettings, openEvaluations: jumps.openEvaluations, back: nav.back.length > 0 ? back : null });

  return (
    <OpenJoined.Provider value={jumps.openJoined}>
      <AppShell
        rail={rail}
        onRail={ready ? () => setRail(!rail) : undefined}
        railKeys={keyLabel(KEYS.sidebar, isMac)}
        backKeys={keyLabel(KEYS.back, isMac)}
        onBack={nav.back.length > 0 ? back : undefined}
        path={pathOf(nav, ready, jumps)}
        sidebar={
          ready && !(focusing && nav.view === "review") ? (
            <AppSidebar rail={rail} view={nav.view} waiting={waiting} onSearch={openSearch} onGo={jumps.go} onModel={() => jumps.openSettings("modell")} />
          ) : undefined
        }
      >
        {!loaded ? null : <ViewShown nav={nav} jumps={jumps} version={loaded.status === "ok" ? loaded.data.version : null} onWaitingChanged={countWaiting} focusing={focusing} onFocus={setFocusing} />}
      </AppShell>
      <QuickSearch open={searching} onClose={() => setSearching(false)} entries={entries} onQuery={search.ask} failure={search.failure} />
      <DropMark over={drop.over} taken={drop.taken} />
    </OpenJoined.Provider>
  );
}

type SearchContext = {
  findings: QuickHits | null;
  go: (view: ViewId) => void;
  openDocument: (document: number) => void;
  openBookings: (bookingsOf: { id: number; name: string } | null, text: string) => void;
  openBooking: (booking: number) => void;
  /** The bookings of a party, all of them. */
  openParty?: (party: number, name: string) => void;
  openSettings: (page: SettingsPageId) => void;
  openEvaluations?: (page: EvaluationsPage) => void;
  back: (() => void) | null;
};

/** What the quick search finds and runs (rule 22 of knowledge/decision-views.md): the views, the actions, and what the archive holds. */
export function searchEntries({ findings, go, openDocument, openBookings, openBooking, openParty, openSettings, openEvaluations, back }: SearchContext): SearchEntry[] {
  const entries: SearchEntry[] = VIEW_GROUPS.flat().map((view) => ({ id: `view:${view.id}`, group: "Ansichten", label: view.label, icon: view.icon, onSelect: () => go(view.id) }));
  entries.push({ id: "view:settings", group: "Ansichten", label: "Einstellungen", icon: "gear", onSelect: () => go("settings") });
  for (const page of settingsPages) {
    entries.push({ id: `settings:${page.id}`, group: "Einstellungen", label: page.label, keywords: [page.words], icon: page.icon, onSelect: () => openSettings(page.id) });
  }
  if (openEvaluations) {
    for (const [page, label] of Object.entries(EVALUATION_PAGES) as [EvaluationsPage, string][]) {
      entries.push({ id: `evaluations:${page}`, group: "Auswertungen", label, keywords: [page === "gehalt" ? "Lohn Brutto Netto Lohnabrechnung" : "Sparen Hinweise Tipps"], icon: "chart", onSelect: () => openEvaluations(page) });
    }
  }
  if (back) entries.push({ id: "action:back", group: "Aktionen", label: "Zurück", icon: "back", onSelect: back });
  entries.push({ id: "action:pause", group: "Aktionen", label: "Eingang pausieren oder fortsetzen", icon: "inbox", onSelect: () => void togglePause() });
  if (Showcase) entries.push({ id: "action:showcase", group: "Aktionen", label: "Gestaltung ansehen", icon: "more", onSelect: () => (window.location.hash = "gestaltung") });
  if (!findings) return entries;
  // Found by the core: each passes the filter of the field (`found`), whatever matched in the core.
  for (const found of findings.documents) {
    entries.push({ id: `document:${found.id}`, group: "Dokumente", label: found.name, detail: found.detail ?? undefined, found: true, icon: "document", onSelect: () => openDocument(found.id) });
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
