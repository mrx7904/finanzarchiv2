import { useEffect, useState } from "react";
import { commands } from "../bindings";
import { Button, Consequences, Dialog, Failure, TextField } from "../ui";
import { KINDS, kindLabel } from "./describe";

/** "Art ändern …" of one document: a button per kind, the kind it has the primary one. */
export function KindDialog({ open, current, failure, onClose, onKind }: { open: boolean; current: string; failure: string | null; onClose: () => void; onKind: (kind: string) => void }) {
  return (
    <Dialog open={open} onClose={onClose} size="narrow" title="Welche Art hat das Dokument?" actions={<Button onClick={onClose}>Abbrechen</Button>}>
      <div className="flex flex-wrap gap-2">
        {KINDS.map((kind) => (
          <Button key={kind} size="small" kind={kind === current ? "primary" : "secondary"} onClick={() => onKind(kind)}>
            {kindLabel(kind)}
          </Button>
        ))}
      </div>
      <Failure text={failure} />
    </Dialog>
  );
}

type DeleteProps = { open: boolean; document: number; statement: boolean; paid: boolean; onClose: () => void; onDeleted: () => void };

/** "Löschen …" of one document: what goes and what stays, and why the core refused. */
export function DeleteDocumentDialog({ open, document, statement, paid, onClose, onDeleted }: DeleteProps) {
  const [deleteFailed, setDeleteFailed] = useState<string | null>(null);
  const close = () => {
    onClose();
    setDeleteFailed(null);
  };
  const remove = async () => {
    const result = await commands.deleteDocument(document);
    if (result.status === "error") {
      setDeleteFailed(result.error.message);
      return;
    }
    close();
    onDeleted();
  };
  return (
    <Dialog
      open={open}
      onClose={close}
      size="narrow"
      title="Dokument löschen?"
      actions={
        <>
          <Button onClick={close}>Abbrechen</Button>
          <Button kind="danger" icon="trash" onClick={() => void remove()}>
            Löschen
          </Button>
        </>
      }
    >
      <Consequences
        goes={[statement ? "Der Kontoauszug und seine Buchungen" : "Das Dokument und seine Seiten", "Die gelesenen Werte", ...(paid ? ["Die Verknüpfung mit der Buchung"] : [])]}
        stays={["Die Datei im Papierkorb des Archivs", ...(paid && !statement ? ["Die Buchung im Konto"] : [])]}
      />
      <Failure text={deleteFailed} />
    </Dialog>
  );
}

/** "Umbenennen …": an empty name gives the document the name of its template. */
export function RenameDialog({ open, document, name, onClose, onRenamed }: { open: boolean; document: number; name: string; onClose: () => void; onRenamed: () => void }) {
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
