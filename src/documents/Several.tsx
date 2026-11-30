import { useState } from "react";
import { commands } from "../bindings";
import { AssignTax } from "../taxes/Taxes";
import { Button, Consequences, Dialog, Failure, SelectField } from "../ui";
import { kindLabel } from "./describe";

// What fits several documents chosen at once in Dokumente (#72): their count and "Löschen …", "Für die Steuer …" and
// "Art ändern …". None of the three can be undone for one document either, so neither can it for several; the dialog
// of deleting names the count and what goes.

const KINDS = ["invoice", "receipt", "payslip", "statement", "other"];

export function SeveralPanel({ documents, onChanged, onDeleted }: { documents: number[]; onChanged: () => void; onDeleted: () => void }) {
  const [deleting, setDeleting] = useState(false);
  const [taxing, setTaxing] = useState(false);
  const [kinding, setKinding] = useState(false);
  const [kind, setKind] = useState("invoice");
  const [failure, setFailure] = useState<string | null>(null);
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
    setKinding(false);
    setFailure(refused === 0 ? null : refused === 1 ? message : `${refused} von ${count} blieben, wie sie waren. ${message ?? ""}`.trim());
    onChanged();
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <span className="text-title font-semibold tabular-nums">{count} Dokumente</span>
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
      <Dialog
        open={kinding}
        onClose={() => setKinding(false)}
        size="narrow"
        title={`Art von ${count} Dokumenten`}
        actions={
          <>
            <Button onClick={() => setKinding(false)}>Abbrechen</Button>
            <Button kind="primary" onClick={() => void changeKinds()}>
              Ändern
            </Button>
          </>
        }
      >
        <SelectField label="Art" value={kind} onChange={setKind} options={KINDS.map((value) => ({ value, label: kindLabel(value) }))} />
      </Dialog>
      <DeleteSeveral open={deleting} documents={documents} onClose={() => setDeleting(false)} onDeleted={onDeleted} />
    </div>
  );
}

/** The question before several documents go, also for one chosen by "Entf" in the list. */
export function DeleteSeveral({ open, documents, onClose, onDeleted }: { open: boolean; documents: number[]; onClose: () => void; onDeleted: () => void }) {
  const [failed, setFailed] = useState<string | null>(null);
  const one = documents.length === 1;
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
      onClose={() => {
        setFailed(null);
        onClose();
      }}
      size="narrow"
      title={one ? "Dokument löschen?" : `${documents.length} Dokumente löschen?`}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="danger" icon="trash" onClick={() => void remove()}>
            Löschen
          </Button>
        </>
      }
    >
      <Consequences
        goes={[one ? "Das Dokument und seine Seiten" : `${documents.length} Dokumente und ihre Seiten`, "Die gelesenen Werte", "Ihre Verknüpfungen mit Buchungen"]}
        stays={[one ? "Die Datei im Papierkorb des Archivs" : "Die Dateien im Papierkorb des Archivs", "Die Buchungen im Konto"]}
      />
      <Failure text={failed} />
    </Dialog>
  );
}
