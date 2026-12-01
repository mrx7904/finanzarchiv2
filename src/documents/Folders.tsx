import { useEffect, useState } from "react";
import { type DownloadsState, type FolderCount, type FolderRow, type LeftOutRow, commands } from "../bindings";
import { ConfirmRemove, EmptyPanel, LoadFailure, LoadingPanel, Page, Panel, Row, Section } from "../settings/Page";
import { Button, Dialog, Failure, Switch } from "../ui";
import { downloadsLine, folderCounts } from "./describe";

// "Ordner" of #27, a page of Einstellungen since #49: the watched folders with the inbox first. A file saved into one
// of them comes into the archive by itself, nothing in them is moved or deleted. Since #78 a file the archive does not
// read makes no job: each folder counts what it took and left out, and a folder of more than 1,000 files is counted
// before it is watched.
export function FoldersPage() {
  const [removing, setRemoving] = useState<FolderRow | null>(null);
  const [folders, setFolders] = useState<FolderRow[] | null>(null);
  /** The list could not be read: said where it would stand, with "Erneut versuchen". */
  const [unread, setUnread] = useState<string | null>(null);
  /** An action the core refused, under the list. */
  const [error, setError] = useState<string | null>(null);
  const [downloads, setDownloads] = useState<DownloadsState | null>(null);
  const [downloadsError, setDownloadsError] = useState<string | null>(null);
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

  const load = () => {
    void commands.listFolders().then((result) => {
      if (result.status === "ok") setFolders(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
    void commands.downloadsState().then((result) => {
      if (result.status === "ok") setDownloads(result.data);
      setDownloadsError(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);

  const switchDownloads = async (call: () => ReturnType<typeof commands.downloadsState>) => {
    const result = await call();
    if (result.status === "ok") setDownloads(result.data);
    setDownloadsError(result.status === "error" ? result.error.message : null);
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

  const addButton = (kind: "primary" | "secondary") => (
    <Button kind={kind} icon="plus" onClick={() => void add()}>
      Ordner hinzufügen …
    </Button>
  );

  return (
    <Page actions={addButton("primary")}>
      <Section title="Beobachtete Ordner">
        {unread && folders === null ? (
          <LoadFailure text={unread} onRetry={load} />
        ) : folders === null ? (
          <LoadingPanel rows={2} />
        ) : folders.length === 0 ? (
          <EmptyPanel icon="folder" title="Kein Ordner beobachtet" hint="Was in einen beobachteten Ordner kommt, nimmt das Archiv von selbst auf." actions={addButton("secondary")} />
        ) : (
          <Panel>
            <ul className="flex flex-col">
              {folders.map((folder) => {
                const counts = folderCounts(folder);
                return (
                  <li key={folder.id} className="flex flex-col border-b border-line py-2.5 last:border-b-0">
                    <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
                      <span className="flex min-w-0 flex-1 basis-56 flex-col">
                        <span title={folder.path} className="truncate text-body">
                          {folder.path}
                        </span>
                        {/* The state and the counts break between each other, never inside one. */}
                        <span className="flex flex-wrap gap-x-1 text-small text-fg-muted tabular-nums">
                          <span className={folder.problem ? "text-danger" : undefined}>{folder.problem ?? (folder.isInbox ? "Eingang, von Anfang an beobachtet" : "Beobachtet, mit Unterordnern")}</span>
                          {counts && <span className="whitespace-nowrap">· {counts}</span>}
                        </span>
                      </span>
                      <span className="-mr-2 flex shrink-0 flex-wrap justify-end gap-1">
                        {folder.problem && (
                          <Button size="small" kind="plain" onClick={() => void run(() => commands.recheckFolders())}>
                            Erneut prüfen
                          </Button>
                        )}
                        {folder.leftOut > 0 && (
                          <Button size="small" kind="plain" aria-expanded={shownOut?.folder === folder.id} onClick={() => void showOut(folder.id)}>
                            {shownOut?.folder === folder.id ? "Ausgelassene ausblenden" : "Ausgelassene"}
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
                            Entfernen …
                          </Button>
                        )}
                      </span>
                    </div>
                    {shownOut?.folder === folder.id && (
                      <ul aria-label="Ausgelassen" className="mt-2 flex max-h-48 flex-col overflow-y-auto border-t border-line pt-1.5 text-small">
                        {shownOut.rows.map((row) => (
                          <li key={row.name} className="flex min-h-6 items-center justify-between gap-3">
                            <span title={row.name} className="min-w-0 truncate">
                              {row.name}
                            </span>
                            <span className="shrink-0 text-fg-muted">{row.reason}</span>
                          </li>
                        ))}
                      </ul>
                    )}
                  </li>
                );
              })}
            </ul>
          </Panel>
        )}
        <Failure text={error} className="px-4" />
      </Section>
      <Section title="Downloads">
        {downloadsError && downloads === null ? (
          <LoadFailure text={downloadsError} onRetry={load} />
        ) : (
          <Panel>
            <Row name="Downloads beobachten" help={downloads ? downloadsLine(downloads) : undefined}>
              <Switch label="Downloads beobachten" hideLabel checked={downloads?.on ?? false} disabled={downloads === null} onChange={(on) => void switchDownloads(() => commands.setDownloads(on))} />
              {downloads?.on && downloads.lying > 0 ? (
                <Button size="small" kind="plain" onClick={() => void switchDownloads(() => commands.recheckDownloads())}>
                  Vorhandene prüfen
                </Button>
              ) : null}
            </Row>
          </Panel>
        )}
        {downloads !== null && <Failure text={downloadsError} className="px-4" />}
      </Section>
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
        <p className="text-fg-muted">Das Archiv nimmt nur die lesbaren auf, die anderen bleiben, wo sie sind.</p>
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
