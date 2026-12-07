import { type CSSProperties, type ReactNode, useRef, useState } from "react";
import { type DocumentRow_Serialize as DocumentRow, type SearchHit, commands } from "../bindings";
import type { ReviewAt } from "../review/Review";
import { useExport } from "../export/useExport";
import { EdgeHill, LoadingRows, atLeast, cn, columnStyle, useColumn, useViewStep, type Step } from "../ui";
import { countsLine, dayOf, documentColumns, filterRows, inPeriod, sortRows } from "./describe";
import { BesideBlocks, MonthStrip, SenderBlock } from "./Beside";
import { DocumentRows } from "./DocumentRows";
import { DocumentsBar, LoadFailed, NoDocuments } from "./DocumentsBar";
import { Filters } from "./Filters";
import { PageColumn } from "./PageColumn";
import { ReadLarge } from "./PageView";
import { DeleteSeveral, SeveralPanel } from "./Several";
import { type Mark, type Place, type FilterState, useClearedFilters, useDocumentFilters, useDocumentList, useImport, useListRoom, useReadLarge, useRowChoice, useSearchHits, useValuesShown } from "./useDocuments";
import { Values } from "./Values";

// "Dokumente" (knowledge/decision-views.md, "Dokumente in four steps"): the list with its search, kind and state at the
// left, the page of the chosen document, and its values with where each stands. Below 1300 px the values stand under
// the page. Strg and Umschalt with a click choose several rows, which the column of values then acts on.

type DocumentsProps = {
  /** "Zur Frage" of a waiting document: its first question in "Prüfen". */
  onQuestion?: (at: ReviewAt) => void;
  focus?: number | null;
  /** The view keeps the document chosen in the list as its place. */
  onChoose?: (document: number | null) => void;
  /** A jump to another document, such as the paired receipt, that the arrow back leads from. */
  onJump?: (document: number) => void;
  onOpenBooking?: (booking: number) => void;
  onOrders?: () => void;
  /** The state a jump chose for the filter "Zustand", such as "überfällig" from Start. */
  initialState?: string;
  /** The list was loaded again after a change, so the count of "Prüfen" follows. */
  onWaitingChanged?: () => void;
};

/** The padding of the list on both sides, which its table cannot use, in px. */
const LIST_PADDING_PX = 24;

export function Documents(props: DocumentsProps) {
  const view = useDocumentsView(props);
  const { busy, importChosen, exporting, shownRef, rows, failed, reload } = view;
  const bar = <DocumentsBar busy={busy} onImport={(which) => void importChosen(which)} onOrders={props.onOrders} onExport={() => void exporting.run(() => commands.exportDocuments(shownRef.current.map((row) => row.id)))} />;
  if (failed) return <LoadFailed bar={bar} text={failed} onRetry={() => void reload()} />;
  if (rows !== null && rows.length === 0) return <NoDocuments bar={bar} busy={busy} onImport={() => void importChosen("files")} />;
  const shown = shownRows(rows, view.hits, view.filters);
  shownRef.current = shown;
  return <DocumentsShown props={props} view={view} bar={bar} shown={shown} />;
}

/** Every hook of the view, in the order it calls them: above the early returns, so they are the same in every render. */
function useDocumentsView({ focus = null, onChoose, initialState = "", onWaitingChanged }: DocumentsProps) {
  const filters = useDocumentFilters(initialState);
  const { hits, searchFailure } = useSearchHits(filters.search);
  const [queued, setQueued] = useState<string | null>(null);
  const exporting = useExport();
  /** The rows the filters leave, for "Als Tabelle exportieren …" of the menu, which is drawn before them. */
  const shownRef = useRef<DocumentRow[]>([]);
  const { busy, importChosen } = useImport(setQueued);
  const [listWidth, listDivider] = useColumn({ key: "documents.list", initial: 360, least: 280, most: 560, label: "Breite der Liste" });
  const [valuesShown, showValues] = useValuesShown();
  const choice = useRowChoice(focus, onChoose, shownRef);
  const step = useViewStep();
  const [mark, setMark] = useState<Mark | null>(null);
  /** Where each value of the chosen document stands, so a line of the text leads to its place too. */
  const [places, setPlaces] = useState<Record<string, Place>>({});
  const [listBox, listRoom] = useListRoom();
  /** The documents "Entf" asks to delete. */
  const [removing, setRemoving] = useState<number[] | null>(null);
  const { rows, failed, reload } = useDocumentList(onWaitingChanged, choice.keepPresent);
  useClearedFilters(rows, filters);
  const selected = rows?.find((row) => row.id === choice.chosen) ?? null;
  const { large, setLarge } = useReadLarge(selected);
  return { filters, hits, searchFailure, queued, setQueued, exporting, shownRef, busy, importChosen, listWidth, listDivider, valuesShown, showValues, choice, step, mark, setMark, places, setPlaces, listBox, listRoom, removing, setRemoving, rows, failed, reload, selected, large, setLarge };
}

type View = ReturnType<typeof useDocumentsView>;

function DocumentsShown({ props, view, bar, shown }: { props: DocumentsProps; view: View; bar: ReactNode; shown: DocumentRow[] }) {
  const { step, selected, choice, rows, reload, valuesShown, mark, places, setMark } = view;
  const wide = atLeast(step, "M");
  const deleted = () => {
    choice.setChosen(null);
    void reload();
  };
  const jump = (document: number) => (props.onJump ? props.onJump(document) : choice.setChosen(document));
  const markOf = selected && mark?.document === selected.id ? mark : null;
  return (
    <>
      {bar}
      {view.large && selected && <ReadLarge document={selected.id} name={selected.name} pages={selected.pages ?? 1} onClose={() => view.setLarge(false)} />}
      <div data-steps style={{ ...columnStyle("--list", view.listWidth), ...(wide ? LAYOUT[step] : {}) } as CSSProperties} className={cn("relative grid min-h-0 flex-1 gap-4 px-6 pt-4 pb-6", !wide && gridBelowM(valuesShown))}>
        {step === "L" && (
          <section data-block="strip" aria-label="Dokumente je Monat" style={{ gridArea: "strip" }} className="min-w-0 rounded-panel bg-surface px-4 pt-3 pb-2 shadow-panel">
            <MonthStrip chosen={selected ? dayOf(selected).slice(0, 7) : null} onMonth={(month) => view.filters.setPeriod(month)} />
          </section>
        )}
        <ListBlock view={view} wide={wide} shown={shown} />
        <PageColumn selected={selected} step={step} wide={wide} mark={markOf} searchedPage={selected ? view.hits?.get(selected.id)?.page : undefined} onOpenBooking={props.onOpenBooking} onLarge={() => view.setLarge(true)} />
        <ValuesBlock props={props} view={view} wide={wide} deleted={deleted} jump={jump} />
        {!wide && <ValuesHill shown={valuesShown} onToggle={() => view.showValues(!valuesShown)} />}
        {wide && selected && choice.picked.length <= 1 && (
          <BesideBlocks
            row={selected}
            step={step}
            page={markOf ? markOf.page : 1}
            onChanged={() => void reload()}
            onOpen={jump}
            onValue={(field) => {
              const place = places[field];
              if (place) setMark({ document: selected.id, field, ...place });
            }}
          />
        )}
      </div>
      <DeleteSeveral open={view.removing !== null} documents={view.removing ?? []} statements={statementsAmong(rows, view.removing ?? [])} onClose={() => view.setRemoving(null)} onDeleted={deleted} />
    </>
  );
}

/** The list with its filters and its line of counts; gray rows while the list loads. */
function ListBlock({ view, wide, shown }: { view: View; wide: boolean; shown: DocumentRow[] }) {
  const { filters, rows, choice, listRoom } = view;
  return (
    <section ref={view.listBox} data-block="list" aria-label="Dokumente" style={wide ? { gridArea: "list" } : undefined} className={cn("relative flex min-h-0 flex-col rounded-panel bg-surface shadow-panel", !wide && `min-[1300px]:row-span-1 ${view.valuesShown ? "row-span-2" : ""}`)}>
      {!wide && view.listDivider}
      <div className="flex flex-col gap-2 border-b border-line p-3">
        <Filters filters={filters} rows={rows} wide={wide} searchFailure={view.searchFailure} />
        <span className="text-small text-fg-muted tabular-nums">{view.queued ?? (rows ? countsLine(shown) : "")}</span>
        {view.exporting.element}
      </div>
      {rows === null ? (
        <div className="min-h-0 flex-1 overflow-y-auto">
          <LoadingRows loading rows={8} />
        </div>
      ) : (
        <DocumentRows
          rows={shown}
          chosen={choice.chosen}
          picked={choice.picked}
          statesShown={filters.state !== "hide"}
          hits={view.hits}
          search={filters.search}
          columns={wide ? (listRoom === null ? [] : documentColumns(listRoom - LIST_PADDING_PX)) : null}
          order={filters.order}
          onOrder={filters.setOrder}
          onChoose={choice.choose}
          onLarge={() => view.setLarge(true)}
          onOpen={(document) => openDocument(document, view.setQueued)}
          onRemove={(document) => view.setRemoving(choice.picked.length > 1 && choice.picked.includes(document) ? choice.picked : [document])}
        />
      )}
    </section>
  );
}

/** The values of the chosen document, or what fits several chosen at once. Below M the sender stands under them. */
function ValuesBlock({ props, view, wide, deleted, jump }: { props: DocumentsProps; view: View; wide: boolean; deleted: () => void; jump: (document: number) => void }) {
  const { choice, selected, rows, reload, step } = view;
  return (
    <section data-block="values" aria-label="Angaben" style={wide ? { gridArea: "values" } : undefined} className={cn(view.valuesShown || wide ? "flex" : "hidden", "peer/values min-h-0 flex-col overflow-y-auto rounded-panel bg-surface shadow-panel", !wide && "min-[1300px]:col-start-3 min-[1300px]:row-start-1")}>
      {choice.picked.length > 1 ? (
        <SeveralPanel documents={choice.picked} statements={statementsAmong(rows, choice.picked)} onChanged={() => void reload()} onDeleted={deleted} />
      ) : selected && (
        <>
          <Values
            key={`${selected.id}-${selected.state}-${selected.kind}`}
            row={selected}
            step={step}
            onMark={(value) => view.setMark({ document: selected.id, ...value })}
            onPlaces={view.setPlaces}
            onChanged={() => void reload()}
            onDeleted={deleted}
            onJump={jump}
            onOpenBooking={props.onOpenBooking}
            onQuestion={props.onQuestion}
          />
          {!wide && (
            <div className="px-4 pb-4">
              <SenderBlock document={selected.id} step={step} onOpen={jump} />
            </div>
          )}
        </>
      )}
    </section>
  );
}

/** The places of the blocks from M on, as `knowledge/decision-views.md` draws each step. */
const LAYOUT: Record<Step, CSSProperties> = {
  S: {},
  M: { gridTemplateColumns: "minmax(0,560px) minmax(0,1fr) minmax(400px,460px) minmax(320px,420px)", gridTemplateRows: "minmax(0,1fr) minmax(0,1fr)", gridTemplateAreas: '"list page values together" "list page values sender"' },
  L: { gridTemplateColumns: "minmax(0,760px) minmax(0,1fr) minmax(420px,480px) minmax(360px,520px)", gridTemplateRows: "auto repeat(3, minmax(0,1fr))", gridTemplateAreas: '"strip strip strip strip" "list page values together" "list page values sender" "list page values text"' },
  XL: { gridTemplateColumns: "minmax(0,640px) minmax(0,1fr) minmax(420px,460px) minmax(320px,420px) minmax(320px,440px)", gridTemplateRows: "minmax(0,1fr) minmax(0,1fr)", gridTemplateAreas: '"list page values text sender" "list page together text sender"' },
};

function gridBelowM(valuesShown: boolean) {
  return `grid-cols-[var(--list)_minmax(320px,1fr)] min-[1300px]:grid-rows-1 ${valuesShown ? "grid-rows-[minmax(320px,1fr)_minmax(0,45%)] min-[1300px]:grid-cols-[var(--list)_minmax(320px,1fr)_minmax(280px,340px)]" : "grid-rows-1"}`;
}

/**
 * The rows the search and the filters leave, in the order chosen. "Zustand ausblenden" filters nothing, it only hides
 * the states. While the first answer of a search is out, the list stays as it was.
 */
function shownRows(rows: DocumentRow[] | null, hits: Map<number, SearchHit> | null, { kind, state, period, rangeFrom, rangeTo, order }: FilterState) {
  const found = rows ? rows.filter((row) => (hits === null ? true : hits.has(row.id)) && inPeriod(row, period, rangeFrom, rangeTo)) : [];
  return sortRows(filterRows(found, "", kind === "unknown" ? "" : kind, state === "hide" ? "" : state).filter((row) => kind !== "unknown" || !["invoice", "receipt", "statement", "payslip", "other"].includes(row.kind)), order);
}

function statementsAmong(rows: DocumentRow[] | null, documents: number[]) {
  return (rows ?? []).filter((row) => documents.includes(row.id) && row.kind === "statement").length;
}

function openDocument(document: number, setQueued: (line: string | null) => void) {
  // failure: "Öffnen" shows its failure where the list counts its rows.
  void commands.openDocument(document).then((result) => setQueued(result.status === "error" ? result.error.message : null));
}

/**
 * The values fold away by a hill on their edge, or come back by one on the page's. From the step M on they always
 * stand. Placed in the grid area of its panel with both lines named: an absolute item without its end line reaches to
 * the padding.
 */
function ValuesHill({ shown, onToggle }: { shown: boolean; onToggle: () => void }) {
  const label = shown ? "Angaben ausblenden" : "Angaben einblenden";
  return (
    <EdgeHill
      grows={shown ? "left" : "right"}
      points={shown ? "right" : "left"}
      fill="var(--surface)"
      label={label}
      title={label}
      onClick={onToggle}
      className={shown ? "right-full col-start-2 row-start-2 row-end-3 peer-hover/values:opacity-100 min-[1300px]:col-start-3 min-[1300px]:row-start-1 min-[1300px]:row-end-2" : "left-full col-start-2 col-end-3 row-start-1 row-end-2 peer-hover/page:opacity-100"}
    />
  );
}
