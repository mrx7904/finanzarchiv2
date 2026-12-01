import { useEffect, useState } from "react";
import { type DownloadsState, type FolderCount, type FolderRow, type LeftOutRow, commands } from "../bindings";
import { ConfirmRemove, Page, Panel } from "../settings/Page";
import { Button, Dialog } from "../ui";
import { downloadsLine, folderCounts } from "./describe";

// "Ordner" of #27, a page of Einstellungen since #49: the watched folders with the inbox first. A file saved into one
// of them comes into the archive by itself, nothing in them is moved or deleted. Since #78 a file the archive does not
// read makes no job: each folder counts what it took and left out, and a folder of more than 1,000 files is counted
// before it is watched.
export function FoldersPage() {
  const [removing, setRemoving] = useState<FolderRow | null>(null);
  const [folders, setFolders] = useState<FolderRow[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [downloads, setDownloads] = useState<DownloadsState | null>(null);
  /** The count of a large folder the owner is asked about. */
  const [asking, setAsking] = useState<FolderCount | null>(null);
  /** The folder whose files left out are shown, with them. */
  const [shownOut, setShownOut] = useState<{ folder: number; rows: LeftOutRow[] } | null>(null);
  const add = async () => {
    const result = await commands.addFolder();
    if (result.status === "error") {
      setError(result.error.message);
      return;
    }
    setError(null);
    setFolders(result.data.folders);
    setAsking(result.data.ask);
  };
  const showOut = async (folder: number) => {
    if (shownOut?.folder === folder) {
      setShownOut(null);
      return;
    }
    const result = await commands.folderLeftOut(folder);
    if (result.status === "ok") setShownOut({ folder, rows: result.data });
    else setError(result.error.message);
  };

  useEffect(() => {
    void commands.listFolders().then((result) => {
      if (result.status === "ok") setFolders(result.data);
      else setError(result.error.message);
    });
    void commands.downloadsState().then((result) => {
      if (result.status === "ok") setDownloads(result.data);
      else setError(result.error.message);
    });
  }, []);

  const switchDownloads = async (call: () => ReturnType<typeof commands.downloadsState>) => {
    const result = await call();
    if (result.status === "ok") setDownloads(result.data);
    else setError(result.error.message);
    const listed = await commands.listFolders();
    if (listed.status === "ok") setFolders(listed.data);
    else setError(listed.error.message);
  };
  const open = async (folder: number) => {
    const result = await commands.openFolder(folder);
    setError(result.status === "error" ? result.error.message : null);
  };

  const run = async (call: () => ReturnType<typeof commands.listFolders>) => {
    const result = await call();
    if (result.status === "ok") {
      setFolders(result.data);
      setError(null);
    } else setError(result.error.message);
  };

  return (
    <Page
      actions={
        <Button kind="primary" icon="plus" onClick={() => void add()}>
          Ordner hinzufügen …
        </Button>
      }
    >
      <Panel>
      <ul className="flex flex-col">
        {folders.map((folder) => (
          <li key={folder.id} className="flex min-h-14 items-center justify-between gap-3 border-b border-line py-2 last:border-b-0">
            <span className="min-w-0">
              <span className="block truncate text-body">{folder.path}</span>
              <span className={folder.problem ? "text-small text-danger" : "text-small text-fg-muted"}>
                {folder.problem ?? (folder.isInbox ? "Eingang, von Anfang an beobachtet" : "beobachtet, mit Unterordnern")}
              </span>
              <span className="block text-small text-fg-muted tabular-nums">{folderCounts(folder)}</span>
              {shownOut?.folder === folder.id && (
                <ul aria-label="Ausgelassen" className="mt-1 flex max-h-48 flex-col overflow-y-auto text-small">
                  {shownOut.rows.map((row) => (
                    <li key={row.name} className="flex justify-between gap-3">
                      <span className="truncate">{row.name}</span>
                      <span className="shrink-0 text-fg-muted">{row.reason}</span>
                    </li>
                  ))}
                </ul>
              )}
            </span>
            <span className="flex shrink-0 gap-1">
              {folder.problem && (
                <Button size="small" kind="plain" onClick={() => void run(() => commands.recheckFolders())}>
                  Erneut prüfen
                </Button>
              )}
              {folder.leftOut > 0 && (
                <Button size="small" kind="plain" aria-expanded={shownOut?.folder === folder.id} onClick={() => void showOut(folder.id)}>
                  Ausgelassene
                </Button>
              )}
              <Button size="small" kind="plain" icon="folder" onClick={() => void open(folder.id)}>
                Öffnen
              </Button>
              {folder.isInbox ? (
                <Button size="small" kind="plain" onClick={() => void run(() => commands.moveInbox())}>
                  Verlegen …
                </Button>
              ) : (
                <Button size="small" kind="plain" icon="trash" onClick={() => setRemoving(folder)}>
                  Entfernen
                </Button>
              )}
            </span>
          </li>
        ))}
      </ul>
      </Panel>
      {downloads ? (
        <div className="flex flex-col gap-1.5 rounded-panel bg-surface px-4 py-3 shadow-panel">
          <div className="flex items-center justify-between gap-3">
            <span className="text-body font-medium">Downloads beobachten</span>
            <Button size="small" kind={downloads.on ? "plain" : "secondary"} onClick={() => void switchDownloads(() => commands.setDownloads(!downloads.on))}>
              {downloads.on ? "Ausschalten" : "Einschalten"}
            </Button>
          </div>
          <p className="text-small text-fg-muted">{downloadsLine(downloads)}</p>
          {downloads.on && downloads.lying > 0 ? (
            <div>
              <Button size="small" kind="plain" onClick={() => void switchDownloads(() => commands.recheckDownloads())}>
                Vorhandene prüfen
              </Button>
            </div>
          ) : null}
        </div>
      ) : null}
      {error ? <p className="text-small text-danger">{error}</p> : null}
      <Dialog
        open={asking !== null}
        onClose={() => setAsking(null)}
        size="narrow"
        title={asking ? `Der Ordner enthält ${asking.files.toLocaleString("de-DE")} Dateien, ${asking.readable.toLocaleString("de-DE")} davon kann das Archiv lesen` : ""}
        actions={
          <>
            <Button onClick={() => setAsking(null)}>Abbrechen</Button>
            <Button
              kind="primary"
              onClick={() => {
                setAsking(null);
                void run(() => commands.addFolderAnyway());
              }}
            >
              Beobachten
            </Button>
          </>
        }
      >
        <span />
      </Dialog>
      <ConfirmRemove
        open={removing !== null}
        title="Ordner nicht mehr beobachten?"
        goes={["Das Beobachten dieses Ordners"]}
        stays={["Die Dateien im Ordner", "Die Dokumente im Archiv"]}
        onCancel={() => setRemoving(null)}
        onRemove={() => {
          const folder = removing;
          setRemoving(null);
          if (folder) void run(() => commands.removeFolder(folder.id));
        }}
      />
    </Page>
  );
}
