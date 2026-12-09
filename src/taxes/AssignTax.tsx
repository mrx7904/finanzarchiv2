import { useEffect, useState } from "react";
import { type DocumentRow_Serialize as DocumentRow, type TaxCategoryRow, commands } from "../bindings";
import { centsText } from "../money/hand";
import { formatIsoDay } from "../money/describe";
import { Button, Dialog, Failure, SelectField, TextField } from "../ui";
import { assignmentAmounts } from "./steuern";

type AssignProps = { open: boolean; document?: number; documents?: number[]; booking?: number; onClose: () => void };

/** "Für die Steuer …" of a document or a booking, or of several documents at once, each with the same assignment. */
export function AssignTax({ open, document, documents, booking, onClose }: AssignProps) {
  const form = useAssignment(open, document, booking);
  const { categories, category, setCategory, shareText, setShareText, refunded, setRefunded, labour, setLabour, failure, setFailure } = form;
  const chosen = categories.find((one) => one.key === category);
  const save = async () => {
    const why = await saveAssignment(form, chosen, targetsOf(document, documents, booking));
    if (why === null) onClose();
    else setFailure(why);
  };
  const unassign = () => {
    void commands.unassignTax(document ?? null, booking ?? null).then((result) => {
      if (result.status === "ok") onClose();
      else setFailure(result.error.message);
    });
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Wofür zählt es bei der Steuer?"
      actions={
        <>
          {(document !== undefined || booking !== undefined) && (
            <Button kind="plain" onClick={unassign}>
              Keine Steuer
            </Button>
          )}
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={!category} onClick={() => void save()}>
            Zuordnen
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <SelectField label="Kategorie" value={category} onChange={setCategory} options={[{ value: "", label: "Wählen" }, ...categories.map((one) => ({ value: one.key, label: one.label }))]} />
        {chosen && <span className="text-small text-fg-muted">{chosen.elster}</span>}
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Anteil beruflich in %" inputMode="numeric" value={shareText} onChange={setShareText} />
          <TextField label="Erstattet in €" inputMode="decimal" value={refunded} onChange={setRefunded} />
          {chosen?.key === "handwerker" && <TextField label="Lohnanteil in €" inputMode="decimal" value={labour} onChange={setLabour} />}
        </div>
        {failure && <p className="text-small text-danger">{failure}</p>}
        <p className="text-small text-fg-muted">Keine Steuerberatung, bitte selbst prüfen.</p>
      </div>
    </Dialog>
  );
}

const INITIAL = { category: "", shareText: "100", refunded: "0", labour: "" };

/** The fields of the dialog, each time it opens loaded with the assignment as it stands, so saving keeps what it does not change. */
function useAssignment(open: boolean, document: number | undefined, booking: number | undefined) {
  const [categories, setCategories] = useState<TaxCategoryRow[]>([]);
  const [category, setCategory] = useState(INITIAL.category);
  const [shareText, setShareText] = useState(INITIAL.shareText);
  const [refunded, setRefunded] = useState(INITIAL.refunded);
  const [labour, setLabour] = useState(INITIAL.labour);
  const [failure, setFailure] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setFailure(undefined);
    // failure: the command has no failure of its own, a fault of the bridge leaves the list empty and says so.
    void commands.taxCategories().then(setCategories, () => setFailure("Die Kategorien ließen sich nicht laden."));
    setCategory(INITIAL.category);
    setShareText(INITIAL.shareText);
    setRefunded(INITIAL.refunded);
    setLabour(INITIAL.labour);
    if (document === undefined && booking === undefined) return;
    let current = true;
    void commands.taxAssignment(document ?? null, booking ?? null).then((result) => {
      if (!current) return;
      if (result.status === "error") {
        setFailure(result.error.message);
        return;
      }
      const found = result.data;
      if (!found) return;
      setCategory(found.category);
      setShareText(String(found.sharePercent));
      setRefunded(centsText(found.refundedCents));
      setLabour(found.labourCents === null ? "" : centsText(found.labourCents));
    });
    return () => {
      current = false;
    };
  }, [open, document, booking]);
  return { categories, category, setCategory, shareText, setShareText, refunded, setRefunded, labour, setLabour, failure, setFailure };
}

type Target = { document: number | null; booking: number | null };

function targetsOf(document: number | undefined, documents: number[] | undefined, booking: number | undefined): Target[] {
  return documents && documents.length > 0 ? documents.map((one) => ({ document: one, booking: null })) : [{ document: document ?? null, booking: booking ?? null }];
}

/** Saves the assignment for every target in turn, `null` when all were saved, else why not. */
async function saveAssignment(form: ReturnType<typeof useAssignment>, chosen: TaxCategoryRow | undefined, targets: Target[]): Promise<string | null> {
  const amounts = assignmentAmounts(form.refunded, chosen?.key === "handwerker" ? form.labour : "");
  if ("error" in amounts) return amounts.error;
  const percent = typedShare(form.shareText);
  if (percent === null) return "Bitte den Anteil als ganze Zahl von 1 bis 100 eingeben.";
  for (const target of targets) {
    const result = await commands.assignTax({ ...target, category: form.category, sharePercent: percent, ...amounts });
    if (result.status === "error") return result.error.message;
  }
  return null;
}

const SHARE_LEAST = 1;
const SHARE_MOST = 100;

export function typedShare(text: string): number | null {
  const percent = /^\d+$/.test(text.trim()) ? Number(text.trim()) : NaN;
  return percent >= SHARE_LEAST && percent <= SHARE_MOST ? percent : null;
}

const DOCUMENTS_SHOWN = 8;

/** "Beleg zuordnen …": a document of the archive chosen by its name, then "Wofür zählt es bei der Steuer?". */
export function PickDocument({ open, onClose, onPick }: { open: boolean; onClose: () => void; onPick: (document: number) => void }) {
  const [rows, setRows] = useState<DocumentRow[]>([]);
  const [text, setText] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    setText("");
    void commands.listDocuments().then((result) => {
      if (result.status === "ok") setRows(result.data);
      setFailure(result.status === "error" ? result.error.message : null);
    });
  }, [open]);
  const words = text.trim().toLowerCase();
  const shown = rows.filter((row) => row.kind !== "statement" && (words === "" || row.name.toLowerCase().includes(words))).slice(0, DOCUMENTS_SHOWN);
  return (
    <Dialog open={open} onClose={onClose} title="Beleg zuordnen" actions={<Button onClick={onClose}>Abbrechen</Button>}>
      <div className="flex flex-col gap-3">
        <TextField label="Beleg suchen" value={text} onChange={setText} />
        <Failure text={failure} />
        <div className="flex flex-col">
          {shown.map((row) => (
            <button key={row.id} type="button" onClick={() => onPick(row.id)} className="flex h-9 items-center justify-between gap-3 rounded-row border-t border-line px-2 text-left text-small transition-quick hover:bg-hover">
              <span className="truncate">{row.name}</span>
              <span className="text-fg-muted tabular-nums">{row.day ? formatIsoDay(row.day) : ""}</span>
            </button>
          ))}
          {shown.length === 0 && <p className="py-2 text-small text-fg-muted">Kein Beleg passt.</p>}
        </div>
      </div>
    </Dialog>
  );
}
