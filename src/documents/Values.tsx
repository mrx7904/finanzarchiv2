import { type ReactNode, useEffect, useState } from "react";
import { type DocumentDetail, type DocumentRow_Serialize as DocumentRow, type FieldChoice, commands } from "../bindings";
import type { ReviewAt } from "../review/Review";
import { Together } from "../joined/Together";
import { AssignTax } from "../taxes/Taxes";
import { Button, Failure, Icon, Menu, SelectField, TextField, ValueRow, atLeast, type MenuEntry, type Step, type ValueSource } from "../ui";
import { civilDay, formatDay } from "./describe";
import { Filing } from "./Filing";
import { PaidByDialog } from "./PaidByDialog";
import type { Place } from "./useDocuments";
import { DeleteDocumentDialog, KindDialog, RenameDialog } from "./ValueDialogs";

type ValuesProps = {
  row: DocumentRow;
  step: Step;
  /** A value chosen: its page turns and its place is marked. */
  onMark: (value: Place & { field: string }) => void;
  /** Where each value stands, once the values are loaded. */
  onPlaces: (places: Record<string, Place>) => void;
  onChanged: () => void;
  onDeleted: () => void;
  onJump: (document: number) => void;
  onOpenBooking?: (booking: number) => void;
  onQuestion?: (at: ReviewAt) => void;
};

/** The field being corrected or added, as the dialog of a field names it. */
type Edited = { field: string; name: string; amount: boolean };

/** The dialog of the values that is open. */
type Opened = "rename" | "kind" | "tax" | "paidBy" | "delete" | null;

/** The values of one document with where each stands, the booking that paid it, "Warum?" and "Rückgängig". */
export function Values({ row, step, onMark, onPlaces, onChanged, onDeleted, onJump, onOpenBooking, onQuestion }: ValuesProps) {
  const [detail, setDetail] = useState<DocumentDetail | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [opened, setOpened] = useState<Opened>(null);
  const [revision, changed] = useRevision(onChanged);
  const editing = useValueEditing(row.id, revision, { setDetail, setFailure, changed });
  useDocumentDetail(row.id, revision, { setDetail, setFailure, onPlaces });
  const notes = usePaymentNotes(row.id, changed, setFailure);
  const kind = useKindChange(row.id, changed);
  const close = () => setOpened(null);
  /** "Öffnen" and "Datei im Ordner zeigen": a failure stands above the values. */
  const act = async (call: () => Promise<{ status: "ok" } | { status: "error"; error: { message: string } }>) => {
    const result = await call();
    setFailure(result.status === "error" ? result.error.message : null);
  };
  const entries = menuOf(row, {
    open: setOpened,
    kind: kind.open,
    markPaidOutside: () => void notes.markPaidOutside(),
    openFile: () => void act(() => commands.openDocument(row.id)),
    reveal: () => void act(() => commands.revealDocument(row.id)),
  });
  return (
    <div className="flex flex-col gap-3 p-4">
      <ValuesHead row={row} entries={entries} />
      <Failure text={failure} />
      {detail && <ValueList detail={detail} step={step} editing={editing} onMark={onMark} onUndo={(field) => void editing.undoValue(field)} />}
      {detail && !editing.edited && <AddValue detail={detail} fields={editing.fields} onAdd={(field) => editing.edit(field, "")} />}
      {detail?.paidBy.map((booking) => <PaidByLine key={booking.booking} booking={booking} onOpen={() => onOpenBooking?.(booking.booking)} />)}
      {detail?.payer && (
        <PaymentNote title={<>Bezahlt von {detail.payer.name}</>} share figure={detail.payer.share} why={detail.payer.why} shown={notes.payerWhy} onWhy={notes.togglePayerWhy} onUndo={() => void notes.undoPayer()} />
      )}
      {detail?.outside && <PaymentNote title="Bezahlt über ein Konto ohne Auszüge" figure={detail.outside.amount} why={detail.outside.why} shown={notes.outsideWhy} onWhy={notes.toggleOutsideWhy} onUndo={() => void notes.undoPaidOutside()} />}
      {row.paired && <PairedLink paired={row.paired} onOpen={() => onJump(row.paired?.document ?? row.id)} />}
      {!atLeast(step, "M") && <Together of={{ document: row.id }} onChanged={onChanged} />}
      <Filing document={row.id} revision={revision} onChanged={onChanged} onQuestion={onQuestion ? () => void toQuestion(row.id, setFailure, onQuestion) : undefined} />
      <KindDialog open={kind.kinding} current={row.kind} failure={kind.kindError} onClose={kind.close} onKind={(next) => void kind.changeKind(next)} />
      <AssignTax open={opened === "tax"} document={row.id} onClose={close} />
      <PaidByDialog open={opened === "paidBy"} document={row.id} onClose={close} onDone={changed} />
      <RenameDialog open={opened === "rename"} document={row.id} name={row.name} onClose={close} onRenamed={onChanged} />
      <DeleteDocumentDialog open={opened === "delete"} document={row.id} statement={row.kind === "statement"} paid={(detail?.paidBy.length ?? 0) > 0} onClose={close} onDeleted={onDeleted} />
    </div>
  );
}

/** Counts the changes of the owner here, so the fields and the reasons load again after each. */
function useRevision(onChanged: () => void): [number, () => void] {
  const [revision, setRevision] = useState(0);
  const changed = () => {
    setRevision((before) => before + 1);
    onChanged();
  };
  return [revision, changed];
}

/** The fields a value can be added to, and the one being corrected or added with its text and why it was refused. */
function useValueEditing(document: number, revision: number, { setDetail, setFailure, changed }: { setDetail: (detail: DocumentDetail) => void; setFailure: (failure: string) => void; changed: () => void }) {
  const [edited, setEdited] = useState<Edited | null>(null);
  const [draft, setDraft] = useState("");
  const [editError, setEditError] = useState<string | undefined>();
  const [fields, setFields] = useState<FieldChoice[]>([]);
  useEffect(() => {
    setEdited(null);
    void commands.documentFields(document).then((result) => {
      if (result.status === "ok") setFields(result.data);
      else setFailure(result.error.message);
    });
  }, [document, revision]);
  const edit = (field: Edited, value: string) => {
    setEdited(field);
    setDraft(value);
    setEditError(undefined);
  };
  const save = async () => {
    if (!edited) return;
    const result = await commands.correctValue(document, edited.field, draft);
    if (result.status === "error") {
      setEditError(result.error.message);
      return;
    }
    setDetail(result.data);
    setEdited(null);
    changed();
  };
  const undoValue = async (field: string) => {
    const result = await commands.undoCorrection(document, field);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setDetail(result.data);
    changed();
  };
  return { edited, cancel: () => setEdited(null), draft, setDraft, editError, fields, edit, save, undoValue };
}

type Editing = ReturnType<typeof useValueEditing>;

/** The values of a document chosen before never stand under the one chosen now. */
function useDocumentDetail(document: number, revision: number, { setDetail, setFailure, onPlaces }: { setDetail: (detail: DocumentDetail | null) => void; setFailure: (failure: string | null) => void; onPlaces: (places: Record<string, Place>) => void }) {
  useEffect(() => {
    let current = true;
    setDetail(null);
    setFailure(null);
    void commands.documentDetail(document).then((result) => {
      if (!current) return;
      if (result.status === "ok") {
        setDetail(result.data);
        onPlaces(Object.fromEntries(result.data.values.flatMap((value) => (value.page ? [[value.field, { page: value.page, box: value.mark ?? null }]] : []))));
      } else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [document, revision]);
}

/**
 * "Bezahlt von …" and "Bezahlt über ein Konto ohne Auszüge" with their "Warum?" and "Rückgängig". The core decides
 * whether the invoice may be marked and what then counts, the window sends the owner's word.
 */
function usePaymentNotes(document: number, changed: () => void, setFailure: (failure: string | null) => void) {
  const [payerWhy, setPayerWhy] = useState(false);
  const [outsideWhy, setOutsideWhy] = useState(false);
  const undoPayer = async () => {
    const result = await commands.undoPaidBy(document);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setPayerWhy(false);
    changed();
  };
  const settle = async (result: { status: "ok" } | { status: "error"; error: { message: string } }) => {
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setFailure(null);
    setOutsideWhy(false);
    changed();
  };
  return {
    payerWhy,
    togglePayerWhy: () => setPayerWhy(!payerWhy),
    outsideWhy,
    toggleOutsideWhy: () => setOutsideWhy(!outsideWhy),
    undoPayer,
    markPaidOutside: async () => settle(await commands.markPaidOutside(document)),
    undoPaidOutside: async () => settle(await commands.undoPaidOutside(document)),
  };
}

/** "Art ändern …": the dialog of the kinds, and why the core refused one. */
function useKindChange(document: number, changed: () => void) {
  const [kinding, setKinding] = useState(false);
  const [kindError, setKindError] = useState<string | null>(null);
  const changeKind = async (kind: string) => {
    const result = await commands.changeKind(document, kind);
    if (result.status === "error") {
      setKindError(result.error.message);
      return;
    }
    setKinding(false);
    changed();
  };
  const open = () => {
    setKindError(null);
    setKinding(true);
  };
  return { kinding, kindError, open, close: () => setKinding(false), changeKind };
}

/** "Zur Frage": the first question of the document, found among the questions of its reason. */
async function toQuestion(document: number, setFailure: (failure: string | null) => void, onQuestion: (at: ReviewAt) => void) {
  const key = await commands.documentQuestion(document);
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
  const question = questions.data.find((one) => one.document === document);
  if (group && question) onQuestion({ group, question });
}

type MenuActions = { open: (dialog: Opened) => void; kind: () => void; markPaidOutside: () => void; openFile: () => void; reveal: () => void };

/** The menu at the document. An open or overdue invoice that is filed can be marked as paid another way. */
function menuOf(row: DocumentRow, actions: MenuActions): MenuEntry[] {
  return [
    { label: "Umbenennen …", onSelect: () => actions.open("rename") },
    { label: "Art ändern …", onSelect: actions.kind },
    { label: "Für die Steuer …", icon: "scale", onSelect: () => actions.open("tax") },
    ...(row.state === "filed" && (row.payment === "open" || row.payment === "overdue")
      ? [
          { label: "Von jemand anderem bezahlt …", onSelect: () => actions.open("paidBy") },
          { label: "Bezahlt über ein Konto ohne Auszüge", onSelect: actions.markPaidOutside },
        ]
      : []),
    { label: "Öffnen", onSelect: actions.openFile },
    { label: "Datei im Ordner zeigen", icon: "folder", onSelect: actions.reveal },
    { label: "Löschen …", icon: "trash", danger: true, onSelect: () => actions.open("delete") },
  ];
}

function ValuesHead({ row, entries }: { row: DocumentRow; entries: MenuEntry[] }) {
  return (
    <div className="flex items-start gap-2">
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="font-medium break-words">{row.name}</span>
        {row.name !== row.originalName && <span className="truncate text-small text-fg-muted">{row.originalName}</span>}
        {/* The day it came stands here, the list shows the document's own date. */}
        <span className="text-small text-fg-muted">Eingefügt am {formatDay(row.importedAt)}</span>
      </div>
      <Menu align="end" entries={entries} trigger={(props) => <Button {...props} kind="plain" size="small" icon="more" label="Mehr zum Dokument" />} />
    </div>
  );
}

/** The values with where each was read; from M on each names its reader, from L on also its page. */
function ValueList({ detail, step, editing, onMark, onUndo }: { detail: DocumentDetail; step: Step; editing: Editing; onMark: ValuesProps["onMark"]; onUndo: (field: string) => void }) {
  if (detail.values.length === 0 && !editing.edited) return null;
  return (
    <div className="flex flex-col">
      {detail.values.map((value) =>
        editing.edited?.field === value.field ? null : (
          <ValueRow
            key={value.field}
            name={value.name}
            value={value.value}
            source={value.source as ValueSource}
            amount={value.amount}
            by={atLeast(step, "M") ? `${value.reader}${atLeast(step, "L") && value.page ? `, S. ${value.page}` : ""}` : undefined}
            onSelect={value.page ? () => onMark({ field: value.field, page: value.page ?? 1, box: value.mark ?? null }) : undefined}
            actions={
              <>
                {value.source === "owner" && (
                  <Button size="small" kind="plain" onClick={() => onUndo(value.field)}>
                    Rückgängig
                  </Button>
                )}
                <Button size="small" kind="plain" onClick={() => editing.edit({ field: value.field, name: value.name, amount: value.amount }, value.value)}>
                  Ändern
                </Button>
              </>
            }
          />
        ),
      )}
      {editing.edited && <EditForm editing={editing} label={editing.edited.name} />}
    </div>
  );
}

function EditForm({ editing, label }: { editing: Editing; label: string }) {
  return (
    <form
      className="flex items-end gap-2 border-b border-line py-2 last:border-b-0"
      onSubmit={(event) => {
        event.preventDefault();
        void editing.save();
      }}
    >
      <TextField label={label} value={editing.draft} onChange={editing.setDraft} error={editing.editError} className="flex-1" />
      <Button type="submit" size="small" kind="primary">
        Übernehmen
      </Button>
      <Button size="small" kind="plain" onClick={editing.cancel}>
        Abbrechen
      </Button>
    </form>
  );
}

/** "Wert hinzufügen": the fields the document has no value in yet. */
function AddValue({ detail, fields, onAdd }: { detail: DocumentDetail; fields: FieldChoice[]; onAdd: (field: Edited) => void }) {
  const missing = fields.filter((one) => !detail.values.some((value) => value.field === one.field));
  if (missing.length === 0) return null;
  return (
    <SelectField
      label="Wert hinzufügen"
      value=""
      onChange={(field) => {
        const chosen = fields.find((one) => one.field === field);
        if (chosen) onAdd({ field: chosen.field, name: chosen.name, amount: false });
      }}
      options={[{ value: "", label: "Feld wählen" }, ...missing.map((one) => ({ value: one.field, label: one.name }))]}
    />
  );
}

/** A booking that paid the document; it leads to the booking. */
function PaidByLine({ booking, onOpen }: { booking: DocumentDetail["paidBy"][number]; onOpen: () => void }) {
  return (
    <button type="button" onClick={onOpen} className="flex items-center gap-2 rounded-row px-2 py-1.5 text-left transition-quick hover:bg-hover">
      <Icon name="card" size={16} className="text-fg-muted" />
      <span className="flex-1 truncate">
        {civilDay(booking.day)} · {booking.accountName}
      </span>
      <span className="font-medium tabular-nums">
        {booking.incoming ? "+" : ""}
        {booking.amount}
      </span>
    </button>
  );
}

type PaymentNoteProps = { title: ReactNode; share?: boolean; figure: string; why: string; shown: boolean; onWhy: () => void; onUndo: () => void };

/** A payment the owner told: who or what paid, with "Warum?" and "Rückgängig". `share`: the figure is the owner's part. */
function PaymentNote({ title, share = false, figure, why, shown, onWhy, onUndo }: PaymentNoteProps) {
  return (
    <div className="flex flex-col gap-1 px-2 py-1.5">
      <div className="flex items-baseline gap-2">
        <span className="min-w-0 flex-1 truncate">{title}</span>
        {share && <span className="text-small text-fg-muted">Dein Anteil</span>}
        <span className="font-medium tabular-nums">{figure}</span>
      </div>
      <div className="flex gap-2">
        <Button size="small" kind="plain" onClick={onWhy} aria-expanded={shown}>
          Warum?
        </Button>
        <Button size="small" kind="plain" onClick={onUndo}>
          Rückgängig
        </Button>
      </div>
      {shown && <p className="text-small text-fg-muted">{why}</p>}
    </div>
  );
}

function PairedLink({ paired, onOpen }: { paired: NonNullable<DocumentRow["paired"]>; onOpen: () => void }) {
  return (
    <button type="button" onClick={onOpen} className="flex items-center gap-2 rounded-row px-2 py-1.5 text-left transition-quick hover:bg-hover">
      <Icon name="receipt" size={16} className="text-fg-muted" />
      <span className="flex-1 truncate">{paired.name}</span>
      <span className="text-small text-fg-muted">{paired.invoice ? "Rechnung" : "Beleg"}</span>
    </button>
  );
}
