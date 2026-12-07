// The state of the view Dokumente: its list, the filters over it, the search of the core, the rows chosen and what the
// owner fits. Every effect that asks the core stays in the order the view calls these hooks.
import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type DocumentRow_Serialize as DocumentRow, type SearchHit, commands } from "../bindings";
import { queuedLine } from "../intake/describe";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { readChoice, readFlag, writeLayout } from "../ui";
import { RANGE, SORT_ORDERS, type SortOrder, kindsOf, periodOptions } from "./describe";
import { keepPicked, pick as pickRows } from "./pick";

/** The place of a value on its page: left, top, width and height as fractions of the page. */
export type Place = { page: number; box: (number | null)[] | null };
/** The value whose place the page marks, chosen in the values or in the text of the page. */
export type Mark = Place & { document: number; field: string };

/** How long the search waits after the last key before it asks the core. */
const SEARCH_REST_MS = 200;

export function useDocumentFilters(initialState: string) {
  const [search, setSearch] = useState("");
  const [kind, setKind] = useState("");
  const [state, setState] = useState(initialState);
  useEffect(() => {
    if (initialState) setState(initialState);
  }, [initialState]);
  const [period, setPeriod] = useState("");
  const [rangeFrom, setRangeFrom] = useState("");
  const [rangeTo, setRangeTo] = useState("");
  const [order, setOrderHere] = useState<SortOrder>(() => readChoice("documents.order", SORT_ORDERS, "new"));
  const setOrder = (next: string) => {
    const known = SORT_ORDERS.find((one) => one === next) ?? "new";
    setOrderHere(known);
    writeLayout("documents.order", known === "new" ? null : known);
  };
  return { search, setSearch, kind, setKind, state, setState, period, setPeriod, rangeFrom, setRangeFrom, rangeTo, setRangeTo, order, setOrder };
}

export type FilterState = ReturnType<typeof useDocumentFilters>;

/** A filter whose value left its options, as when the last statement was deleted, is cleared. */
export function useClearedFilters(rows: DocumentRow[] | null, { kind, setKind, period, setPeriod }: FilterState) {
  useEffect(() => {
    if (!rows) return;
    if (kind && !kindsOf(rows).includes(kind)) setKind("");
    if (period && period !== RANGE && !periodOptions(rows).some((option) => "value" in option && option.value === period)) setPeriod("");
  }, [rows, kind, period]);
}

/** What the core found for the search, by document; null while nothing is searched. Only the newest answer counts. */
export function useSearchHits(search: string) {
  const [hits, setHits] = useState<Map<number, SearchHit> | null>(null);
  const [searchFailure, setSearchFailure] = useState<string | null>(null);
  // A document the intake files during a search is found by it too.
  const [searched, setSearched] = useState(0);
  useIntakeChanged(() => setSearched((before) => before + 1));
  useEffect(() => {
    const text = search.trim();
    if (!text) {
      setHits(null);
      setSearchFailure(null);
      return;
    }
    let current = true;
    const timer = window.setTimeout(() => {
      void commands.searchDocuments(text).then((result) => {
        if (!current) return;
        if (result.status === "ok") {
          setHits(new Map(result.data.map((hit) => [hit.document, hit])));
          setSearchFailure(null);
        } else setSearchFailure(result.error.message);
      });
    }, SEARCH_REST_MS);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [search, searched]);
  return { hits, searchFailure };
}

/** Whether the values show beside the page, as the owner left them. */
export function useValuesShown(): [boolean, (shown: boolean) => void] {
  const [valuesShown, setValuesShown] = useState(() => readFlag("documents.values", true));
  const showValues = (shown: boolean) => {
    setValuesShown(shown);
    writeLayout("documents.values", shown ? null : false);
  };
  return [valuesShown, showValues];
}

/**
 * The chosen row and the rows chosen with it by Strg and Umschalt; one row is the chosen one alone. A row this view
 * told the app it chose, coming back as `focus`, leaves the choice of several alone.
 */
export function useRowChoice(focus: number | null, onChoose: ((document: number | null) => void) | undefined, shownRef: RefObject<DocumentRow[]>) {
  const [chosen, setChosenHere] = useState<number | null>(focus);
  const [picked, setPicked] = useState<number[]>(focus !== null ? [focus] : []);
  const anchor = useRef<number | null>(focus);
  const told = useRef<number | null>(focus);
  useEffect(() => {
    if (focus !== null && focus !== told.current) {
      told.current = focus;
      setChosenHere(focus);
      setPicked([focus]);
      anchor.current = focus;
    }
  }, [focus]);
  const take = (next: { chosen: number | null; picked: number[]; anchor: number | null }) => {
    setChosenHere(next.chosen);
    setPicked(next.picked);
    anchor.current = next.anchor;
    told.current = next.chosen;
    onChoose?.(next.chosen);
  };
  const setChosen = (document: number | null) => take({ chosen: document, picked: document === null ? [] : [document], anchor: document });
  const choose = (document: number, mods: { toggle: boolean; range: boolean }) =>
    take(pickRows({ chosen, picked, anchor: anchor.current }, document, mods, shownRef.current.map((row) => row.id)));
  // A row deleted or gone leaves the choice of several.
  const keepPresent = useCallback((present: Set<number>) => setPicked((before) => keepPicked({ chosen: null, picked: before, anchor: null }, present).picked), []);
  return { chosen, picked, setChosen, choose, keepPresent };
}

/** The width of the list, measured, so the table shows the columns it holds; null until measured. */
export function useListRoom(): [RefObject<HTMLElement | null>, number | null] {
  const listBox = useRef<HTMLElement>(null);
  const [listRoom, setListRoom] = useState<number | null>(null);
  useLayoutEffect(() => {
    const element = listBox.current;
    if (!element) return;
    const measure = () => setListRoom(element.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  });
  return [listBox, listRoom];
}

export function useDocumentList(onWaitingChanged: (() => void) | undefined, keepPresent: (present: Set<number>) => void) {
  const waitingChanged = useRef(onWaitingChanged);
  waitingChanged.current = onWaitingChanged;
  const [rows, setRows] = useState<DocumentRow[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const reload = useCallback(async () => {
    const listed = await commands.listDocuments();
    if (listed.status === "ok") {
      setRows(listed.data);
      setFailed(null);
      keepPresent(new Set(listed.data.map((row) => row.id)));
    } else setFailed(listed.error.message);
    // A correction, a filing undone, a kind changed or a deletion can change what waits.
    waitingChanged.current?.();
  }, [keepPresent]);
  useEffect(() => {
    void reload();
  }, [reload]);
  useIntakeChanged(() => void reload());
  return { rows, failed, reload };
}

/** "Importieren": the files or the folder the owner picks go into the queue, and the line of counts says so. */
export function useImport(setQueued: (line: string | null) => void) {
  const [busy, setBusy] = useState(false);
  const importChosen = async (which: "files" | "folder") => {
    setBusy(true);
    const result = which === "files" ? await commands.importFiles() : await commands.importFolder();
    setBusy(false);
    setQueued(result.status === "ok" ? queuedLine(result.data.files) : result.error.message);
  };
  return { busy, importChosen };
}

/**
 * "Groß lesen" of the chosen row. A document that cannot be read large ends it, else it would stay set and open by
 * itself on the next PDF.
 */
export function useReadLarge(chosenRow: DocumentRow | null) {
  const [large, setLarge] = useState(false);
  const largeFits = chosenRow !== null && chosenRow.fileType !== "mail" && chosenRow.fileType !== "csv";
  useEffect(() => {
    if (large && !largeFits) setLarge(false);
  }, [large, largeFits]);
  return { large: large && largeFits, setLarge };
}
