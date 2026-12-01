import { useCallback, useEffect, useRef, useState } from "react";
import { type DocumentDetail, type DocumentRow_Serialize as DocumentRow, type FieldChoice, type SearchHit, commands } from "../bindings";
import type { ReviewAt } from "../review/Review";
import { queuedLine } from "../intake/describe";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { BarActions, Button, columnStyle, Consequences, readFlag, useColumn, writeLayout, Dialog, EmptyState, Failure, Icon, List, ListRow, LoadingRows, Menu, SelectField, TextField, ValueRow, readChoice, useWindow, type ValueSource } from "../ui";
import { ORDERS, ORDER_LABELS, RANGE, type Order, countsLine, filterRows, hasState, inPeriod, kindLabel, kindsOf, marked, periodOptions, rowDetail, rowMark, sortRows } from "./describe";
import { Filing } from "./Filing";
import { isKey } from "../keys";
import { keepPicked, pick as pickRows } from "./pick";
import { DeleteSeveral, SeveralPanel } from "./Several";
import { useExport } from "../export/useExport";
import { MailMark, MailText } from "./MailText";
import { AssignTax } from "../taxes/Taxes";
import { PageImage } from "./PageImage";
import { PageView, ReadLarge } from "./PageView";
import { Together } from "../joined/Together";

// "Dokumente" as designed (#46, knowledge/decision-views.md): the list with its search, kind and state at the left,
// the page of the chosen document, and its values with where each stands, the booking that paid it, "Warum?" and
// "Rückgängig". Three columns from 1300 px, below that the values stand under the page. The top bar holds
// "Importieren" and "…"; the menu at the document holds "Umbenennen …", "Öffnen", "Datei im Ordner zeigen" and
// "Löschen …". Strg and Umschalt with a click choose several rows, which the column of values then acts on (#72).

type DocumentsProps = {
  /** "Zur Frage" of a waiting document: its first question in "Prüfen" (#61). */
  onQuestion?: (at: ReviewAt) => void;
  focus?: number | null;
  /** The owner chose a document in the list: the view keeps it as its place (#44). */
  onChoose?: (document: number | null) => void;
  /** A jump to another document, such as the paired receipt, that the arrow back leads from (#44). */
  onJump?: (document: number) => void;
  /** A jump to the booking that paid it (#58). */
  onOpenBooking?: (booking: number) => void;
  /** The page "Bestellungen" below Dokumente. */
  onOrders?: () => void;
  /** The state a jump chose for the filter "Zustand", such as "überfällig" from Start (#63). */
  initialState?: string;
};

const states = ["prüfen", "bestätigt", "läuft", "offen", "überfällig"];

export function Documents({ focus = null, onChoose, onJump, onOpenBooking, onOrders, onQuestion, initialState = "" }: DocumentsProps) {
  const [rows, setRows] = useState<DocumentRow[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [chosen, setChosenHere] = useState<number | null>(focus);
  const [search, setSearch] = useState("");
  const [kind, setKind] = useState("");
  const [state, setState] = useState(initialState);
  useEffect(() => {
    if (initialState) setState(initialState);
  }, [initialState]);
  /** What the core found for the search (#62), by document; null while nothing is searched. */
  const [hits, setHits] = useState<Map<number, SearchHit> | null>(null);
  const [searchFailure, setSearchFailure] = useState<string | null>(null);
  const [period, setPeriod] = useState("");
  const [rangeFrom, setRangeFrom] = useState("");
  const [rangeTo, setRangeTo] = useState("");
  const [order, setOrderHere] = useState<Order>(() => readChoice("documents.order", ORDERS, "new"));
  const setOrder = (next: string) => {
    const chosen = ORDERS.find((one) => one === next) ?? "new";
    setOrderHere(chosen);
    writeLayout("documents.order", chosen === "new" ? null : chosen);
  };
  // The core searches the text, the window waits 200 ms after the last key and keeps only the newest answer.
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
    }, 200);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [search]);
  const [queued, setQueued] = useState<string | null>(null);
  const exporting = useExport();
  /** The rows the filters leave, for "Als Tabelle exportieren …" of the menu, which is drawn before them. */
  const shownRef = useRef<DocumentRow[]>([]);
  const [busy, setBusy] = useState(false);
  const [large, setLarge] = useState(false);
  // What the owner fits (#53): the width of the list, and whether the values show.
  const [listWidth, listDivider] = useColumn({ key: "documents.list", initial: 360, least: 280, most: 560, label: "Breite der Liste" });
  const [valuesShown, setValuesShown] = useState(() => readFlag("documents.values", true));
  const showValues = (shown: boolean) => {
    setValuesShown(shown);
    writeLayout("documents.values", shown ? null : false);
  };
  /** Several rows chosen by Strg and Umschalt (#72); one row is the chosen one alone. */
  const [picked, setPicked] = useState<number[]>(focus !== null ? [focus] : []);
  const anchor = useRef<number | null>(focus);
  /** The documents "Entf" asks to delete. */
  const [removing, setRemoving] = useState<number[] | null>(null);
  /** The row this view told the app it chose: coming back as `focus`, it leaves the choice of several alone. */
  const told = useRef<number | null>(focus);
  useEffect(() => {
    if (focus !== null && focus !== told.current) {
      told.current = focus;
      setChosenHere(focus);
      setPicked([focus]);
      anchor.current = focus;
    }
  }, [focus]);
  const setChosen = (document: number | null) => {
    setChosenHere(document);
    setPicked(document === null ? [] : [document]);
    anchor.current = document;
    told.current = document;
    onChoose?.(document);
  };
  const choose = (document: number, mods: { toggle: boolean; range: boolean }) => {
    const next = pickRows({ chosen, picked, anchor: anchor.current }, document, mods, shownRef.current.map((row) => row.id));
    setChosenHere(next.chosen);
    setPicked(next.picked);
    anchor.current = next.anchor;
    told.current = next.chosen;
    onChoose?.(next.chosen);
  };
  // failure: "Öffnen" shows its failure where the list counts its rows.
  const openFile = (document: number) => void commands.openDocument(document).then((result) => setQueued(result.status === "error" ? result.error.message : null));

  const reload = useCallback(async () => {
    const listed = await commands.listDocuments();
    if (listed.status === "ok") {
      setRows(listed.data);
      setFailed(null);
      // A row deleted or gone leaves the choice of several.
      const present = new Set(listed.data.map((row) => row.id));
      setPicked((before) => keepPicked({ chosen: null, picked: before, anchor: null }, present).picked);
    } else setFailed(listed.error.message);
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);
  useIntakeChanged(() => void reload());

  const pick = async (which: "files" | "folder") => {
    setBusy(true);
    const result = which === "files" ? await commands.importFiles() : await commands.importFolder();
    setBusy(false);
    setQueued(result.status === "ok" ? queuedLine(result.data.files) : result.error.message);
  };

  const barActions = (
    <BarActions>
      <Button kind="plain" aria-pressed={valuesShown} className={valuesShown ? "bg-selected" : undefined} onClick={() => showValues(!valuesShown)}>
        Angaben
      </Button>
      <Menu
        align="end"
        entries={[
          { label: "Dateien auswählen …", icon: "upload", onSelect: () => void pick("files") },
          { label: "Ordner auswählen …", icon: "folder", onSelect: () => void pick("folder") },
        ]}
        trigger={(props) => (
          <Button {...props} kind="primary" icon="plus" busy={busy}>
            Importieren
          </Button>
        )}
      />
      <Menu
        align="end"
        entries={[
          ...(onOrders ? [{ label: "Bestellungen", icon: "receipt" as const, onSelect: onOrders }] : []),
          { label: "Als Tabelle exportieren …", icon: "upload", onSelect: () => void exporting.run(() => commands.exportDocuments(shownRef.current.map((row) => row.id))) },
        ]}
        trigger={(props) => <Button {...props} kind="plain" icon="more" label="Mehr" />}
      />
    </BarActions>
  );

  if (failed) {
    return (
      <>
        {barActions}
        <div className="flex flex-col items-start gap-3 px-6 pt-6">
          <p className="text-danger">{failed}</p>
          <Button onClick={() => void reload()}>Erneut versuchen</Button>
        </div>
      </>
    );
  }
  if (rows !== null && rows.length === 0) {
    return (
      <>
        {barActions}
        <div className="flex flex-1 items-center justify-center">
          <EmptyState
            icon="document"
            title="Noch keine Dokumente"
            hint="Ziehe Dateien ins Fenster oder wähle sie aus."
            actions={
              <Button kind="primary" icon="upload" busy={busy} onClick={() => void pick("files")}>
                Dateien auswählen …
              </Button>
            }
          />
        </div>
      </>
    );
  }

  // "Zustand ausblenden" filters nothing, it only hides the states (rule 25).
  const found = rows ? rows.filter((row) => (hits === null ? search.trim() === "" : hits.has(row.id)) && inPeriod(row, period, rangeFrom, rangeTo)) : [];
  const shown = sortRows(filterRows(found, "", kind === "unknown" ? "" : kind, state === "hide" ? "" : state).filter((row) => kind !== "unknown" || !["invoice", "receipt", "statement", "payslip", "other"].includes(row.kind)), order);
  shownRef.current = shown;
  const selected = rows?.find((row) => row.id === chosen) ?? null;
  return (
    <>
      {barActions}
      {large && selected && selected.fileType !== "mail" && <ReadLarge document={selected.id} name={selected.name} pages={selected.pages ?? 1} onClose={() => setLarge(false)} />}
      <div
        style={columnStyle("--list", listWidth)}
        className={`grid min-h-0 flex-1 grid-cols-[var(--list)_minmax(320px,1fr)] gap-4 px-6 pt-4 pb-6 min-[1300px]:grid-rows-1 ${valuesShown ? "grid-rows-[minmax(0,1fr)_auto] min-[1300px]:grid-cols-[var(--list)_minmax(320px,1fr)_minmax(280px,340px)]" : "grid-rows-1"}`}
      >
        <section aria-label="Dokumente" className={`relative flex min-h-0 flex-col rounded-panel bg-surface shadow-panel min-[1300px]:row-span-1 ${valuesShown ? "row-span-2" : ""}`}>
          {listDivider}
          <div className="flex flex-col gap-2 border-b border-line p-3">
            <TextField label="Suchen" value={search} onChange={setSearch} icon="search" clearable placeholder="Text, Absender, Nummer, Betrag" data-search />
            <Failure text={searchFailure} />
            <div className="grid grid-cols-2 gap-2">
              <SelectField label="Art" value={kind} onChange={setKind} options={[{ value: "", label: "Jede Art" }, ...kindsOf(rows ?? []).map((value) => ({ value, label: kindLabel(value) }))]} />
              <SelectField
                label="Zustand"
                value={state}
                onChange={setState}
                options={[
                  { value: "", label: "Jeder Zustand" },
                  ...states.map((value) => ({ value, label: value, count: (rows ?? []).filter((row) => hasState(row, value)).length })),
                  { divider: true },
                  { value: "hide", label: state === "hide" ? "Ausgeblendet" : "Zustand ausblenden" },
                ]}
              />
              <SelectField label="Zeitraum" value={period} onChange={setPeriod} options={[{ value: "", label: "Jede Zeit" }, { value: RANGE, label: "Von … bis …" }, { divider: true }, ...periodOptions(rows ?? [])]} />
              <SelectField label="Reihenfolge" value={order} onChange={setOrder} options={ORDERS.map((value) => ({ value, label: ORDER_LABELS[value] }))} />
              {period === RANGE && (
                <>
                  <TextField label="Von" type="date" value={rangeFrom} onChange={setRangeFrom} />
                  <TextField label="Bis" type="date" value={rangeTo} onChange={setRangeTo} />
                </>
              )}
            </div>
            <span className="text-small text-fg-muted tabular-nums">{queued ?? (rows ? countsLine(shown) : "")}</span>
            {exporting.element}
          </div>
          {rows === null ? (
            <div className="min-h-0 flex-1 overflow-y-auto">
              <LoadingRows loading rows={8} />
            </div>
          ) : (
            <DocumentRows
              rows={shown}
              chosen={chosen}
              picked={picked}
              states={state !== "hide"}
              hits={hits}
              search={search}
              onChoose={choose}
              onLarge={() => setLarge(true)}
              onOpen={openFile}
              onRemove={(document) => setRemoving(picked.length > 1 && picked.includes(document) ? picked : [document])}
            />
          )}
        </section>

        <section
          aria-label="Seite"
          className="flex min-h-[320px] flex-col items-center justify-center overflow-hidden rounded-panel bg-surface p-4 shadow-panel"
        >
          {selected ? (
            selected.fileType === "mail" ? (
              <MailText key={selected.id} document={selected.id} />
            ) : (
              <PageView key={selected.id} document={selected.id} name={selected.name} pages={selected.pages ?? 1} page={hits?.get(selected.id)?.page ?? 1} onLarge={() => setLarge(true)} />
            )
          ) : (
            <p className="self-center text-fg-muted">Kein Dokument gewählt</p>
          )}
        </section>

        <section aria-label="Angaben" className={`${valuesShown ? "flex" : "hidden"} min-h-0 flex-col overflow-y-auto rounded-panel bg-surface shadow-panel min-[1300px]:col-start-3 min-[1300px]:row-start-1`}>
          {picked.length > 1 ? (
            <SeveralPanel
              documents={picked}
              onChanged={() => void reload()}
              onDeleted={() => {
                setChosen(null);
                void reload();
              }}
            />
          ) : selected && (
            <Values
              key={`${selected.id}-${selected.state}`}
              row={selected}
              onChanged={() => void reload()}
              onDeleted={() => {
                setChosen(null);
                void reload();
              }}
              onJump={(document) => (onJump ? onJump(document) : setChosen(document))}
              onOpenBooking={onOpenBooking}
              onQuestion={onQuestion}
            />
          )}
        </section>
      </div>
      <DeleteSeveral
        open={removing !== null}
        documents={removing ?? []}
        onClose={() => setRemoving(null)}
        onDeleted={() => {
          setChosen(null);
          void reload();
        }}
      />
    </>
  );
}

/**
 * The rows of Dokumente, drawn only where they are in view (#60): 5,000 documents open and scroll like fifty. A row
 * chosen from outside, such as by a jump, is scrolled into view.
 */
type RowsProps = {
  rows: DocumentRow[];
  chosen: number | null;
  picked: number[];
  states: boolean;
  hits: Map<number, SearchHit> | null;
  search: string;
  onChoose: (document: number, mods: { toggle: boolean; range: boolean }) => void;
  onLarge: () => void;
  onOpen: (document: number) => void;
  onRemove: (document: number) => void;
};

function DocumentRows({ rows, chosen, picked, states, hits, search, onChoose, onLarge, onOpen, onRemove }: RowsProps) {
  const view = useRef<HTMLDivElement>(null);
  /** The modifiers of the click that chooses a row; a choice by the keys has none. */
  const mods = useRef({ toggle: false, range: false });
  const chooseRow = (document: number) => {
    onChoose(document, mods.current);
    mods.current = { toggle: false, range: false };
  };
  const at = useWindow(view, rows.length);
  const index = chosen === null ? -1 : rows.findIndex((row) => row.id === chosen);
  useEffect(() => {
    const element = view.current;
    if (!element || index < 0 || at.row <= 0) return;
    const top = index * at.row;
    if (top < element.scrollTop || top + at.row > element.scrollTop + element.clientHeight) element.scrollTop = top - element.clientHeight / 2;
    // Only a new choice scrolls, not every move of the window.
  }, [index, at.row > 0]);
  // Home and End lead to the first and the last of all rows, not of the rows drawn.
  const onKeyDownCapture = (event: React.KeyboardEvent) => {
    const target = event.key === "Home" ? rows[0] : event.key === "End" ? rows.at(-1) : undefined;
    if (!target || !(event.target instanceof HTMLElement) || event.target.getAttribute("role") !== "option") return;
    event.preventDefault();
    event.stopPropagation();
    chooseRow(target.id);
    const focus = () => view.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
    requestAnimationFrame(() => requestAnimationFrame(focus));
  };
  return (
    <div ref={view} className="min-h-0 flex-1 overflow-y-auto" onKeyDownCapture={onKeyDownCapture}>
      <List label="Dokumente">
        {at.above > 0 && <div aria-hidden style={{ height: at.above }} />}
        {rows.slice(at.start, at.end).map((row) => (
          <div
            key={row.id}
            className="contents"
            onClickCapture={(event) => {
              mods.current = { toggle: event.ctrlKey || event.metaKey, range: event.shiftKey };
            }}
            onKeyDown={(event) => {
              if (chosen !== row.id) return;
              // The space bar reads the chosen row large, Enter opens it, Entf asks to delete it (#72).
              if (isKey("large", event)) onLarge();
              else if (isKey("open", event)) onOpen(row.id);
              else if (isKey("remove", event)) onRemove(row.id);
              else return;
              event.preventDefault();
            }}
          >
            <ListRow
              title={row.name}
              detail={(() => {
                // A row found by its text shows the line that matched, its words marked (#62).
                const line = hits?.get(row.id)?.line;
                return line ? marked(line, search).map((part, at) => (part.hit ? <mark key={at} className="rounded-[3px] bg-selected px-0.5 text-fg">{part.text}</mark> : <span key={at}>{part.text}</span>)) : rowDetail(row);
              })()}
              leading={
                row.fileType === "mail" ? (
                  <MailMark className="h-10 w-8 rounded-[3px] shadow-panel" />
                ) : (
                  <PageImage document={row.id} width={160} label={`Erste Seite von ${row.name}`} className="h-10 w-8 rounded-[3px] shadow-panel" />
                )
              }
              state={states ? rowMark(row) : undefined}
              selected={chosen === row.id || picked.includes(row.id)}
              onSelect={() => chooseRow(row.id)}
            />
          </div>
        ))}
        {at.below > 0 && <div aria-hidden style={{ height: at.below }} />}
      </List>
    </div>
  );
}

type ValuesProps = {
  row: DocumentRow;
  onChanged: () => void;
  onDeleted: () => void;
  onJump: (document: number) => void;
  onOpenBooking?: (booking: number) => void;
  onQuestion?: (at: ReviewAt) => void;
};

const KINDS = ["invoice", "receipt", "payslip", "statement", "other"];

function Values({ row, onChanged, onDeleted, onJump, onOpenBooking, onQuestion }: ValuesProps) {
  const [detail, setDetail] = useState<DocumentDetail | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [taxing, setTaxing] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [deleteFailed, setDeleteFailed] = useState<string | null>(null);
  /** The field being corrected or added, its text and why it was refused (#61). */
  const [editing, setEditing] = useState<{ field: string; name: string; amount: boolean } | null>(null);
  const [draft, setDraft] = useState("");
  const [editError, setEditError] = useState<string | undefined>();
  const [fields, setFields] = useState<FieldChoice[]>([]);
  const [kinding, setKinding] = useState(false);
  const [kindError, setKindError] = useState<string | null>(null);
  useEffect(() => {
    setEditing(null);
    void commands.documentFields(row.id).then((result) => {
      if (result.status === "ok") setFields(result.data);
      else setFailure(result.error.message);
    });
  }, [row.id]);
  const edit = (field: string, name: string, amount: boolean, value: string) => {
    setEditing({ field, name, amount });
    setDraft(value);
    setEditError(undefined);
  };
  const save = async () => {
    if (!editing) return;
    const result = await commands.correctValue(row.id, editing.field, draft);
    if (result.status === "error") {
      setEditError(result.error.message);
      return;
    }
    setDetail(result.data);
    setEditing(null);
    onChanged();
  };
  const undoValue = async (field: string) => {
    const result = await commands.undoCorrection(row.id, field);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setDetail(result.data);
    onChanged();
  };
  const changeKind = async (kind: string) => {
    const result = await commands.changeKind(row.id, kind);
    if (result.status === "error") {
      setKindError(result.error.message);
      return;
    }
    setKinding(false);
    onChanged();
  };
  /** "Zur Frage": the first question of the document, found among the questions of its reason. */
  const toQuestion = async () => {
    const key = await commands.documentQuestion(row.id);
    if (key.status === "error") {
      setFailure(key.error.message);
      return;
    }
    if (!key.data) return;
    const [groups, questions] = await Promise.all([commands.reviewGroups(), commands.reviewQuestions(key.data)]);
    if (groups.status === "error" || questions.status === "error") {
      setFailure(groups.status === "error" ? groups.error.message : questions.status === "error" ? questions.error.message : null);
      return;
    }
    const group = groups.data.find((one) => one.key === key.data);
    const question = questions.data.find((one) => one.document === row.id);
    if (group && question) onQuestion?.({ group, question });
  };
  useEffect(() => {
    // The values of a document chosen before do not stand under the one chosen now (#59).
    let current = true;
    setDetail(null);
    setFailure(null);
    void commands.documentDetail(row.id).then((result) => {
      if (!current) return;
      if (result.status === "ok") setDetail(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [row.id]);
  const reveal = async () => {
    const result = await commands.revealDocument(row.id);
    setFailure(result.status === "error" ? result.error.message : null);
  };
  const openFile = async () => {
    const result = await commands.openDocument(row.id);
    setFailure(result.status === "error" ? result.error.message : null);
  };

  const statement = row.kind === "statement";
  const paid = (detail?.paidBy.length ?? 0) > 0;
  return (
    <div className="flex flex-col gap-3 p-4">
      <div className="flex items-start gap-2">
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="font-medium break-words">{row.name}</span>
          {row.name !== row.originalName && <span className="truncate text-small text-fg-muted">{row.originalName}</span>}
        </div>
        <Menu
          align="end"
          entries={[
            { label: "Umbenennen …", onSelect: () => setRenaming(true) },
            { label: "Art ändern …", onSelect: () => {
              setKindError(null);
              setKinding(true);
            } },
            { label: "Für die Steuer …", icon: "scale", onSelect: () => setTaxing(true) },
            { label: "Öffnen", onSelect: () => void openFile() },
            { label: "Datei im Ordner zeigen", icon: "folder", onSelect: () => void reveal() },
            { label: "Löschen …", icon: "trash", danger: true, onSelect: () => setDeleting(true) },
          ]}
          trigger={(props) => <Button {...props} kind="plain" size="small" icon="more" label="Mehr zum Dokument" />}
        />
      </div>

      <Failure text={failure} />
      {detail && (detail.values.length > 0 || editing) && (
        <div className="flex flex-col">
          {detail.values.map((value) =>
            editing?.field === value.field ? null : (
              <ValueRow
                key={value.field}
                name={value.name}
                value={value.value}
                source={value.source as ValueSource}
                amount={value.amount}
                actions={
                  <>
                    {value.source === "owner" && (
                      <Button size="small" kind="plain" onClick={() => void undoValue(value.field)}>
                        Rückgängig
                      </Button>
                    )}
                    <Button size="small" kind="plain" onClick={() => edit(value.field, value.name, value.amount, value.value)}>
                      Ändern
                    </Button>
                  </>
                }
              />
            ),
          )}
          {editing && (
            <form
              className="flex items-end gap-2 border-b border-line py-2 last:border-b-0"
              onSubmit={(event) => {
                event.preventDefault();
                void save();
              }}
            >
              <TextField label={editing.name} value={draft} onChange={setDraft} error={editError} className="flex-1" />
              <Button type="submit" size="small" kind="primary">
                Übernehmen
              </Button>
              <Button size="small" kind="plain" onClick={() => setEditing(null)}>
                Abbrechen
              </Button>
            </form>
          )}
        </div>
      )}
      {detail && !editing && fields.some((one) => !detail.values.some((value) => value.field === one.field)) && (
        <SelectField
          label="Wert hinzufügen"
          value=""
          onChange={(field) => {
            const chosen = fields.find((one) => one.field === field);
            if (chosen) edit(chosen.field, chosen.name, false, "");
          }}
          options={[{ value: "", label: "Feld wählen" }, ...fields.filter((one) => !detail.values.some((value) => value.field === one.field)).map((one) => ({ value: one.field, label: one.name }))]}
        />
      )}

      {detail?.paidBy.map((booking) => (
        <button
          key={booking.booking}
          type="button"
          onClick={() => onOpenBooking?.(booking.booking)}
          className="flex items-center gap-2 rounded-row px-2 py-1.5 text-left transition-quick hover:bg-hover"
        >
          <Icon name="card" size={16} className="text-fg-muted" />
          <span className="flex-1 truncate">
            {booking.day.split("-").reverse().join(".")} · {booking.accountName}
          </span>
          <span className="font-medium tabular-nums">
            {booking.incoming ? "+" : ""}
            {booking.amount}
          </span>
        </button>
      ))}

      {row.paired && (
        <button type="button" onClick={() => onJump(row.paired?.document ?? row.id)} className="flex items-center gap-2 rounded-row px-2 py-1.5 text-left transition-quick hover:bg-hover">
          <Icon name="receipt" size={16} className="text-fg-muted" />
          <span className="flex-1 truncate">{row.paired.name}</span>
          <span className="text-small text-fg-muted">{row.paired.invoice ? "Rechnung" : "Beleg"}</span>
        </button>
      )}

      <Together of={{ document: row.id }} onChanged={onChanged} />

      <Filing document={row.id} onChanged={onChanged} onQuestion={onQuestion ? () => void toQuestion() : undefined} />
      <Dialog
        open={kinding}
        onClose={() => setKinding(false)}
        size="narrow"
        title="Welche Art hat das Dokument?"
        actions={<Button onClick={() => setKinding(false)}>Abbrechen</Button>}
      >
        <div className="flex flex-wrap gap-2">
          {KINDS.map((kind) => (
            <Button key={kind} size="small" kind={kind === row.kind ? "primary" : "secondary"} onClick={() => void changeKind(kind)}>
              {kindLabel(kind)}
            </Button>
          ))}
        </div>
        <Failure text={kindError} />
      </Dialog>

      <AssignTax open={taxing} document={row.id} onClose={() => setTaxing(false)} />
      <RenameDialog open={renaming} document={row.id} name={row.name} onClose={() => setRenaming(false)} onRenamed={onChanged} />
      <Dialog
        open={deleting}
        onClose={() => {
          setDeleting(false);
          setDeleteFailed(null);
        }}
        size="narrow"
        title="Dokument löschen?"
        actions={
          <>
            <Button onClick={() => setDeleting(false)}>Abbrechen</Button>
            <Button
              kind="danger"
              icon="trash"
              onClick={() =>
                void commands.deleteDocument(row.id).then((result) => {
                  if (result.status === "error") {
                    setDeleteFailed(result.error.message);
                    return;
                  }
                  setDeleting(false);
                  setDeleteFailed(null);
                  onDeleted();
                })
              }
            >
              Löschen
            </Button>
          </>
        }
      >
        <Consequences
          goes={[
            statement ? "Der Kontoauszug und seine Buchungen" : "Das Dokument und seine Seiten",
            "Die gelesenen Werte",
            ...(paid ? ["Die Verknüpfung mit der Buchung"] : []),
          ]}
          stays={["Die Datei im Papierkorb des Archivs", ...(paid && !statement ? ["Die Buchung im Konto"] : [])]}
        />
        <Failure text={deleteFailed} />
      </Dialog>
    </div>
  );
}

function RenameDialog({ open, document, name, onClose, onRenamed }: { open: boolean; document: number; name: string; onClose: () => void; onRenamed: () => void }) {
  const [text, setText] = useState(name);
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (open) {
      setText(name);
      setError(undefined);
    }
  }, [open, name]);
  const save = async () => {
    const result = await commands.renameDocument(document, text);
    if (result.status === "ok") {
      onClose();
      onRenamed();
    } else setError(result.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title="Wie soll das Dokument heißen?"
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
        <TextField label="Name" value={text} onChange={setText} hint="Leer: nach der Vorlage" error={error} />
      </form>
    </Dialog>
  );
}
