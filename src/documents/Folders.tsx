import { useEffect, useState } from "react";
import { type DownloadsState, type FolderCount, type FolderRow, type LeftOutRow, commands } from "../bindings";
import { ConfirmRemove, EmptyPanel, LoadFailure, LoadingPanel, Page, Panel, ProblemLine, Row, Section, StateWord } from "../settings/Page";
import { firstProblem, folderState } from "../settings/steps";
import { Button, Dialog, Failure, Menu, Switch, type MenuEntry } from "../ui";

// "Ordner" of #27, a page of Einstellungen since #49: the watched folders with the inbox first. A file saved into one
// of them comes into the archive by itself, nothing in them is moved or deleted. Since #78 a file the archive does not
// read makes no job, and a folder of more than 1,000 files is counted before it is watched.
// Since #165 a folder is one row: its path, "wird beobachtet" as a gray word or the dot of a problem, "Öffnen" and a
// menu with the rest. What a folder took and left out is no longer counted here (no figures, #164); the files left
// out show under the folders when the menu asks for them.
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
  const entries = (folder: FolderRow): MenuEntry[] => [
    { label: "Öffnen", icon: "open", onSelect: () => void open(folder.id) },
    ...(folder.leftOut > 0 ? [{ label: shownOut?.folder === folder.id ? "Ausgelassene ausblenden" : "Ausgelassene zeigen", onSelect: () => void showOut(folder.id) }] : []),
    folder.isInbox ? { label: "Verlegen …", onSelect: () => void run(() => commands.moveInbox()) } : { label: "Entfernen …", icon: "trash", danger: true, onSelect: () => setRemoving(folder) },
  ];
  const wrong = firstProblem(folders ?? []);
  const outOf = shownOut ? (folders?.find((folder) => folder.id === shownOut.folder) ?? null) : null;

  return (
    <Page
      id="ordner"
      actions={addButton("primary")}
      problem={
        wrong ? (
          <ProblemLine
            text={wrong.problem}
            action={
              <Button size="small" onClick={() => void run(() => commands.recheckFolders())}>
                Erneut prüfen
              </Button>
            }
          />
        ) : undefined
      }
      sections={{
        ordner: (
          <Section title="Beobachtete Ordner">
            {unread && folders === null ? (
              <LoadFailure text={unread} onRetry={load} />
            ) : folders === null ? (
              <LoadingPanel rows={2} />
            ) : folders.length === 0 ? (
              <EmptyPanel icon="folder" title="Kein Ordner beobachtet" actions={addButton("secondary")} />
            ) : (
              <Panel>
                {folders.map((folder) => (
                  <Row key={folder.id} name={folder.path} icon="folder" tag={folder.isInbox ? "Eingang" : undefined}>
                    <StateWord state={folderState(folder)} />
                    <span className="-mr-2 flex shrink-0 items-center gap-0.5">
                      <Button size="small" kind="plain" icon="open" label={`${folder.path} öffnen`} title="Öffnen" onClick={() => void open(folder.id)} />
                      <Menu align="end" entries={entries(folder)} trigger={(props) => <Button {...props} size="small" kind="plain" icon="more" label={`Mehr zu ${folder.path}`} title="Mehr" />} />
                    </span>
                  </Row>
                ))}
              </Panel>
            )}
            <Failure text={error} className="px-4" />
          </Section>
        ),
        ausgelassen:
          shownOut && outOf ? (
            <Section
              title="Ausgelassen"
              actions={
                <Button size="small" kind="plain" onClick={() => setShownOut(null)}>
                  Ausblenden
                </Button>
              }
            >
              <Panel>
                <Row name="Ordner" icon="folder" dense>
                  {outOf.path}
                </Row>
                {shownOut.rows.map((row) => (
                  <Row key={row.name} name={row.name} dense>
                    {row.reason}
                  </Row>
                ))}
              </Panel>
            </Section>
          ) : undefined,
        downloads: (
          <Section title="Downloads">
            {downloadsError && downloads === null ? (
              <LoadFailure text={downloadsError} onRetry={load} />
            ) : (
              <Panel>
                <Row name="Downloads beobachten" info="Nimmt aus den Downloads nur auf, was wie eine Rechnung, Gehaltsabrechnung, Quittung oder ein Kontoauszug aussieht">
                  <Switch label="Downloads beobachten" hideLabel checked={downloads?.on ?? false} disabled={downloads === null} onChange={(on) => void switchDownloads(() => commands.setDownloads(on))} />
                </Row>
                {/* Files that lay there before the switch was turned on are looked at only when the owner asks. */}
                {downloads?.on && downloads.lying > 0 ? (
                  <Row name="Vorhandene prüfen">
                    <Button size="small" onClick={() => void switchDownloads(() => commands.recheckDownloads())}>
                      Prüfen
                    </Button>
                  </Row>
                ) : null}
              </Panel>
            )}
            {downloads !== null && <Failure text={downloadsError} className="px-4" />}
          </Section>
        ),
      }}
    >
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
