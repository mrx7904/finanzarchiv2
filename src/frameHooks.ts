// What the frame of the views keeps beside the navigation: the status of the archive, the rail, the count that waits in
// Prüfen, the menu with its keys and the answers of the quick search.
import { useCallback, useEffect, useMemo, useRef, useState, type Dispatch } from "react";
import { newest } from "./answers";
import type { LoadedStatus } from "./archive-status";
import { commands, events, type QuickHits } from "./bindings";
import { type KeyId, isKey } from "./keys";
import { type MenuActions, handlersOfKeys } from "./menu";
import type { NavAction, ViewId } from "./navigation";
import { applySize, readFlag, readSize, sizeStep, writeLayout } from "./ui";
import { useIntakeChanged } from "./intake/useIntakeChanged";
import { VIEW_GROUPS } from "./views";

/** The core answers the text this long after the last key. */
const QUICK_SEARCH_REST_MS = 150;

export function useHash() {
  const [hash, setHash] = useState(window.location.hash);
  useEffect(() => {
    const onChange = () => setHash(window.location.hash);
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return hash;
}

export function useLoadedStatus() {
  const [loaded, setLoaded] = useState<LoadedStatus | null>(null);
  useEffect(() => {
    // failure: the answer goes whole to `describeLoaded`, which says what failed.
    commands.appStatus().then(setLoaded, () =>
      setLoaded({ status: "error", error: { kind: "internal", message: "Der Kern antwortet nicht. Bitte starte Finanzarchiv neu." } }),
    );
  }, []);
  return loaded;
}

/** The sidebar folded to a rail, kept on the computer. */
export function useRail() {
  const [rail, setRailHere] = useState(() => readFlag("rail", false));
  const setRail = useCallback((on: boolean) => {
    setRailHere(on);
    writeLayout("rail", on ? true : null);
  }, []);
  const flipRail = useCallback(
    () =>
      setRailHere((on) => {
        writeLayout("rail", on ? null : true);
        return !on;
      }),
    [],
  );
  return { rail, setRail, flipRail };
}

export function useWaitingCount() {
  const [waiting, setWaiting] = useState(0);
  const countWaiting = () =>
    // failure: the count keeps its value, Prüfen shows its own failure.
    void commands.reviewGroups().then((result) => {
      if (result.status === "ok") setWaiting(result.data.waiting);
    });
  useEffect(countWaiting, []);
  useIntakeChanged(countWaiting);
  return { waiting, countWaiting };
}

/** What the entries of the menu bar of the Mac do; the keys with an entry run the very same (src/menu.ts). */
export function useMenuActions(dispatch: Dispatch<NavAction>, back: () => void, flipRail: () => void) {
  return useMemo<MenuActions>(() => {
    const resize = (step: "+" | "-" | "0") => {
      const size = sizeStep(readSize(), step);
      writeLayout("size", size === "mittel" ? null : size);
      void applySize(size);
      // Einstellungen › Darstellung follows the keys.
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
      sidebar: flipRail,
      larger: () => resize("+"),
      smaller: () => resize("-"),
      normal: () => resize("0"),
    };
  }, [dispatch, back, flipRail]);
}

/** Strg+1 to Strg+7 lead to the views of the sidebar, counted from its top. */
export function useViewKeys(go: (view: ViewId) => void) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!isKey("view", event) || document.querySelector("dialog[open]")) return;
      const entry = VIEW_GROUPS.flat()[Number(event.key) - 1];
      if (!entry) return;
      event.preventDefault();
      go(entry.id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go]);
}

export function useKeysOfMenu(menuActions: MenuActions) {
  useEffect(() => {
    const handlers = Object.entries(handlersOfKeys(menuActions)) as [KeyId, () => void][];
    const onKey = (event: KeyboardEvent) => {
      if (isKey("find", event)) {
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
}

/**
 * Nothing of the archive is loaded when the search opens. An answer to an older text is thrown away, and an answer to
 * the text of the search before, or its failure, never stands in the search opened now.
 */
export function useQuickSearchAnswers() {
  const asked = useRef(newest());
  const queryTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [findings, setFindings] = useState<QuickHits | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const ask = useCallback((text: string) => {
    if (queryTimer.current !== null) clearTimeout(queryTimer.current);
    const mine = asked.current.begin();
    if (text.trim() === "") {
      setFindings(null);
      return;
    }
    queryTimer.current = setTimeout(() => {
      void commands.quickSearch(text).then((result) => {
        if (!mine()) return;
        if (result.status === "ok") {
          setFindings(result.data);
          setFailure(null);
        } else setFailure(result.error.message);
      });
    }, QUICK_SEARCH_REST_MS);
  }, []);
  const forget = useCallback(() => {
    if (queryTimer.current !== null) clearTimeout(queryTimer.current);
    asked.current.begin();
    setFindings(null);
    setFailure(null);
  }, []);
  return { findings, failure, ask, forget };
}
