import { useState } from "react";
import { commands } from "../bindings";
import { AssignTax } from "../taxes/Taxes";
import { Button, Consequences, Dialog, Failure, SelectField } from "../ui";
import { KINDS, deleteConsequences, kindLabel } from "./describe";

// What fits several documents chosen at once in Dokumente: their count and "Löschen …", "Für die Steuer …" and
// "Art ändern …". None of the three can be undone for one document either, so neither can it for several; the dialog
// of deleting names the count and what goes.

export function SeveralPanel({ documents, statements, onChanged, onDeleted }: { documents: number[]; statements: number; onChanged: () => void; onDeleted: () => void }) {
  const [deleting, setDeleting] = useState(false);
  const [taxing, setTaxing] = useState(false);
  const [kinding, setKinding] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-4 p-4">
      <span className="text-title font-semibold tabular-nums">{documents.length} Dokumente</span>
      <div className="flex flex-wrap gap-2">
        <Button icon="scale" onClick={() => setTaxing(true)}>
          Für die Steuer …
        </Button>
        <Button onClick={() => setKinding(true)}>Art ändern …</Button>
        <Button kind="danger" icon="trash" onClick={() => setDeleting(true)}>
          Löschen …
        </Button>
      </div>
      <Failure text={failure} />

      <AssignTax
        open={taxing}
        documents={documents}
        onClose={() => {
          setTaxing(false);
          onChanged();
        }}
      />
      <KindsDialog
        open={kinding}
        documents={documents}
        onClose={() => setKinding(false)}
        onChanged={(refused) => {
          setKinding(false);
          setFailure(refused);
          onChanged();
        }}
      />
      <DeleteSeveral open={deleting} documents={documents} statements={statements} onClose={() => setDeleting(false)} onDeleted={onDeleted} />
    </div>
  );
}

/** "Art ändern …" of several: one kind for all, and how many the core refused. */
function KindsDialog({ open, documents, onClose, onChanged }: { open: boolean; documents: number[]; onClose: () => void; onChanged: (refused: string | null) => void }) {
  const [kind, setKind] = useState("invoice");
  const count = documents.length;
  const changeKinds = async () => {
    let refused = 0;
    let message: string | null = null;
    for (const document of documents) {
      const result = await commands.changeKind(document, kind);
      if (result.status === "error") {
        refused += 1;
        message = result.error.message;
      }
    }
    onChanged(refused === 0 ? null : refused === 1 ? message : `${refused} von ${count} blieben, wie sie waren. ${message ?? ""}`.trim());
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title={`Art von ${count} Dokumenten`}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void changeKinds()}>
            Ändern
          </Button>
        </>
      }
    >
      <SelectField label="Art" value={kind} onChange={setKind} options={KINDS.map((value) => ({ value, label: kindLabel(value) }))} />
    </Dialog>
  );
}

/** The question before several documents go, also for one chosen by "Entf" in the list. */
export function DeleteSeveral({ open, documents, statements, onClose, onDeleted }: { open: boolean; documents: number[]; statements: number; onClose: () => void; onDeleted: () => void }) {
  const [failed, setFailed] = useState<string | null>(null);
  const one = documents.length === 1;
  const consequences = deleteConsequences(documents.length, statements);
  const close = () => {
    setFailed(null);
    onClose();
  };
  const remove = async () => {
    const result = await commands.deleteDocuments(documents);
    if (result.status === "error") {
      setFailed(result.error.message);
      return;
    }
    setFailed(null);
    onClose();
    onDeleted();
  };
  return (
    <Dialog
      open={open}
      onClose={close}
      size="narrow"
      title={one ? "Dokument löschen?" : `${documents.length} Dokumente löschen?`}
      actions={
        <>
          <Button onClick={close}>Abbrechen</Button>
          <Button kind="danger" icon="trash" onClick={() => void remove()}>
            Löschen
          </Button>
        </>
      }
    >
      <Consequences goes={consequences.goes} stays={consequences.stays} />
      <Failure text={failed} />
    </Dialog>
  );
}
