import type { ReactNode } from "react";
import { BarActions, Button, EmptyState, Menu } from "../ui";

/** The top bar of Dokumente: "Importieren" and "…" with "Bestellungen" and the export of the rows shown. */
export function DocumentsBar({ busy, onImport, onOrders, onExport }: { busy: boolean; onImport: (which: "files" | "folder") => void; onOrders?: () => void; onExport: () => void }) {
  return (
    <BarActions>
      <Menu
        align="end"
        entries={[
          { label: "Dateien auswählen …", icon: "upload", onSelect: () => onImport("files") },
          { label: "Ordner auswählen …", icon: "folder", onSelect: () => onImport("folder") },
        ]}
        trigger={(props) => (
          <Button {...props} kind="primary" icon="plus" busy={busy}>
            Importieren
          </Button>
        )}
      />
      <Menu
        align="end"
        entries={[...(onOrders ? [{ label: "Bestellungen", icon: "receipt" as const, onSelect: onOrders }] : []), { label: "Als Tabelle exportieren …", icon: "upload", onSelect: onExport }]}
        trigger={(props) => <Button {...props} kind="plain" icon="more" label="Mehr" />}
      />
    </BarActions>
  );
}

export function LoadFailed({ bar, text, onRetry }: { bar: ReactNode; text: string; onRetry: () => void }) {
  return (
    <>
      {bar}
      <div className="flex flex-col items-start gap-3 px-6 pt-6">
        <p className="text-danger">{text}</p>
        <Button onClick={onRetry}>Erneut versuchen</Button>
      </div>
    </>
  );
}

export function NoDocuments({ bar, busy, onImport }: { bar: ReactNode; busy: boolean; onImport: () => void }) {
  return (
    <>
      {bar}
      <div className="flex flex-1 items-center justify-center">
        <EmptyState
          icon="document"
          title="Noch keine Dokumente"
          hint="Ziehe Dateien ins Fenster oder wähle sie aus."
          actions={
            <Button kind="primary" icon="upload" busy={busy} onClick={onImport}>
              Dateien auswählen …
            </Button>
          }
        />
      </div>
    </>
  );
}
