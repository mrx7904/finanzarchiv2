import { useState } from "react";
import { type ExportOutcome, commands } from "../bindings";
import { Button, Dialog, Failure } from "../ui";

type Result = { status: "ok"; data: ExportOutcome } | { status: "error"; error: { message: string } };

/**
 * An export as the views use it: one call that asks the dialog of the system in the core, then one line of what was
 * written with "Im Ordner zeigen", or the question whether to write into a folder that is not empty. `element` is what
 * the view places under its list.
 */
export function useExport() {
  const [line, setLine] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [asking, setAsking] = useState<(() => Promise<Result>) | null>(null);
  const [busy, setBusy] = useState(false);
  const show = (result: Result, anyway?: () => Promise<Result>) => {
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setFailure(null);
    if (result.data.status === "written") setLine(result.data.line ?? null);
    if (result.data.status === "notEmpty" && anyway) setAsking(() => anyway);
  };
  /** `anyway` writes into the folder the owner picked although it was not empty. */
  const run = async (call: () => Promise<Result>, anyway?: () => Promise<Result>) => {
    setBusy(true);
    setLine(null);
    show(await call(), anyway);
    setBusy(false);
  };
  const reveal = async () => {
    const result = await commands.revealExport();
    setFailure(result.status === "error" ? result.error.message : null);
  };
  const element = (
    <>
      <Failure text={failure} />
      {line && <WrittenLine line={line} onReveal={() => void reveal()} onClose={() => setLine(null)} />}
      <NotEmpty
        asking={asking}
        onCancel={() => setAsking(null)}
        onWrite={(writeAnyway) => {
          setAsking(null);
          void run(writeAnyway);
        }}
      />
    </>
  );
  return { run, busy, element };
}

function WrittenLine({ line, onReveal, onClose }: { line: string; onReveal: () => void; onClose: () => void }) {
  return (
    <div className="flex items-center justify-between gap-3 rounded-panel bg-surface px-4 py-2 shadow-panel">
      <span className="truncate text-small">{line}</span>
      <span className="flex shrink-0 gap-1">
        <Button size="small" kind="plain" icon="folder" onClick={onReveal}>
          Im Ordner zeigen
        </Button>
        <Button size="small" kind="plain" icon="close" label="Schließen" onClick={onClose} />
      </span>
    </div>
  );
}

function NotEmpty({ asking, onCancel, onWrite }: { asking: (() => Promise<Result>) | null; onCancel: () => void; onWrite: (writeAnyway: () => Promise<Result>) => void }) {
  return (
    <Dialog
      open={asking !== null}
      onClose={onCancel}
      size="narrow"
      title="Der Ordner ist nicht leer"
      actions={
        <>
          <Button onClick={onCancel}>Abbrechen</Button>
          <Button
            kind="primary"
            onClick={() => {
              if (asking) onWrite(asking);
              else onCancel();
            }}
          >
            Trotzdem hineinschreiben
          </Button>
        </>
      }
    >
      <p className="text-small text-fg-muted">Vorhandene Dateien bleiben, gleiche Namen bekommen eine Nummer</p>
    </Dialog>
  );
}
