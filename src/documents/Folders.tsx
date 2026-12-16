import { useEffect, useState } from "react";
import { type DownloadsState, type FolderCount, type FolderRow, type LeftOutRow, commands } from "../bindings";
import { ConfirmRemove, EmptyPanel, LoadFailure, LoadingPanel, Page, Panel, ProblemLine, Row, Section, StateWord } from "../settings/Page";
import { firstProblem, folderState } from "../settings/steps";
import { Button, Dialog, Failure, Menu, Switch, type MenuEntry } from "../ui";

const CLOUD_LOOK_MS = 5000;

// "Ordner" of Einstellungen: the watched folders with the inbox first. A file saved into one of them comes into the
// archive by itself, nothing in them is moved or deleted. A file the archive does not read makes no job, and a folder
// of more than 1,000 files is counted before it is watched. A folder is one row: its path, "wird beobachtet" as a gray
// word or the dot of a problem, "Öffnen" and a menu with the rest. The files left out show under the folders when the
// menu asks for them.
export function FoldersPage() {
  const [removing, setRemoving] = useState<FolderRow | null>(null);
  const watched = useFolders();
  const { folders, unread, error, asking, setAsking, leftOut, setLeftOut, downloads, load, run } = watched;
  const withProblem = firstProblem(folders ?? []);
  const leftOutOf = leftOut ? (folders?.find((folder) => folder.id === leftOut.folder) ?? null) : null;
  const addButton = (kind: "primary" | "secondary") => (
    <Button kind={kind} icon="plus" onClick={() => void watched.add()}>
      Ordner hinzufügen …
    </Button>
  );
  return (
    <Page
      id="ordner"
      actions={addButton("primary")}
      problem={withProblem ? <ProblemLine text={withProblem.problem} action={<Button size="small" onClick={() => void run(() => commands.recheckFolders())}>Erneut prüfen</Button>} /> : undefined}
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
              <FolderRows folders={folders} entries={(folder) => entriesOf(folder, watched, setRemoving)} onOpen={(folder) => void watched.openFolder(folder)} />
            )}
            <Failure text={error} className="px-4" />
          </Section>
        ),
        ausgelassen: leftOut && leftOutOf ? <LeftOutSection path={leftOutOf.path} rows={leftOut.rows} onHide={() => setLeftOut(null)} /> : undefined,
        downloads: <DownloadsSection downloads={downloads} failure={watched.downloadsError} onRetry={load} onSwitch={watched.switchDownloads} />,
      }}
    >
      <LargeFolderDialog asking={asking} onCancel={() => setAsking(null)} onWatch={() => void run(() => commands.addFolderAnyway())} />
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

type Watched = ReturnType<typeof useFolders>;

/** Reads the list again while files come from a cloud, so their count goes as they arrive. */
function useCloudLook(loading: boolean, load: () => void) {
  useEffect(() => {
    if (!loading) return;
    const timer = window.setInterval(load, CLOUD_LOOK_MS);
    return () => window.clearInterval(timer);
    // `load` is made anew with each drawing and only sets states: named here, it would start the wait again each time.
  }, [loading]);
}

function useFolders() {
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
  const [leftOut, setLeftOut] = useState<{ folder: number; rows: LeftOutRow[] } | null>(null);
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
  useCloudLook(folders?.some((folder) => folder.inCloud > 0) ?? false, load);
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
  const toggleLeftOut = async (folder: number) => {
    if (leftOut?.folder === folder) {
      setLeftOut(null);
      return;
    }
    const result = await commands.folderLeftOut(folder);
    if (result.status === "ok") setLeftOut({ folder, rows: result.data });
    else setError(result.error.message);
  };
  const switchDownloads = async (call: () => ReturnType<typeof commands.downloadsState>) => {
    const result = await call();
    if (result.status === "ok") setDownloads(result.data);
    setDownloadsError(result.status === "error" ? result.error.message : null);
    const listed = await commands.listFolders();
    if (listed.status === "ok") setFolders(listed.data);
    else setError(listed.error.message);
  };
  const openFolder = async (folder: number) => {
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
  return { folders, unread, error, downloads, downloadsError, asking, setAsking, leftOut, setLeftOut, load, add, toggleLeftOut, switchDownloads, openFolder, run };
}

function entriesOf(folder: FolderRow, watched: Watched, setRemoving: (folder: FolderRow) => void): MenuEntry[] {
  return [
    { label: "Öffnen", icon: "open", onSelect: () => void watched.openFolder(folder.id) },
    ...(folder.leftOut > 0 ? [{ label: watched.leftOut?.folder === folder.id ? "Ausgelassene ausblenden" : "Ausgelassene zeigen", onSelect: () => void watched.toggleLeftOut(folder.id) }] : []),
    folder.isInbox ? { label: "Verlegen …", onSelect: () => void watched.run(() => commands.moveInbox()) } : { label: "Entfernen …", icon: "trash", danger: true, onSelect: () => setRemoving(folder) },
  ];
}

function FolderRows({ folders, entries, onOpen }: { folders: FolderRow[]; entries: (folder: FolderRow) => MenuEntry[]; onOpen: (folder: number) => void }) {
  return (
    <Panel>
      {folders.map((folder) => (
        <Row key={folder.id} name={folder.path} icon="folder" tag={folder.isInbox ? "Eingang" : undefined}>
          <StateWord state={folderState(folder)} />
          <span className="-mr-2 flex shrink-0 items-center gap-0.5">
            <Button size="small" kind="plain" icon="open" label={`${folder.path} öffnen`} title="Öffnen" onClick={() => onOpen(folder.id)} />
            <Menu align="end" entries={entries(folder)} trigger={(props) => <Button {...props} size="small" kind="plain" icon="more" label={`Mehr zu ${folder.path}`} title="Mehr" />} />
          </span>
        </Row>
      ))}
    </Panel>
  );
}

function LeftOutSection({ path, rows, onHide }: { path: string; rows: LeftOutRow[]; onHide: () => void }) {
  return (
    <Section
      title="Ausgelassen"
      actions={
        <Button size="small" kind="plain" onClick={onHide}>
          Ausblenden
        </Button>
      }
    >
      <Panel>
        <Row name="Ordner" icon="folder" dense>
          {path}
        </Row>
        {rows.map((row) => (
          <Row key={row.name} name={row.name} dense>
            {row.reason}
          </Row>
        ))}
      </Panel>
    </Section>
  );
}

type DownloadsProps = { downloads: DownloadsState | null; failure: string | null; onRetry: () => void; onSwitch: (call: () => ReturnType<typeof commands.downloadsState>) => Promise<void> };

function DownloadsSection({ downloads, failure, onRetry, onSwitch }: DownloadsProps) {
  const switchDownloads = (call: () => ReturnType<typeof commands.downloadsState>) => void onSwitch(call);
  return (
    <Section title="Downloads">
      {failure && downloads === null ? (
        <LoadFailure text={failure} onRetry={onRetry} />
      ) : (
        <Panel>
          <Row name="Downloads beobachten" info="Nimmt aus den Downloads nur auf, was wie eine Rechnung, Gehaltsabrechnung, Quittung oder ein Kontoauszug aussieht">
            <Switch label="Downloads beobachten" hideLabel checked={downloads?.on ?? false} disabled={downloads === null} onChange={(on) => switchDownloads(() => commands.setDownloads(on))} />
          </Row>
          {/* Files that lay there before the switch was turned on are looked at only when the owner asks. */}
          {downloads?.on && downloads.lying > 0 ? (
            <Row name="Vorhandene prüfen">
              <Button size="small" onClick={() => switchDownloads(() => commands.recheckDownloads())}>
                Prüfen
              </Button>
            </Row>
          ) : null}
        </Panel>
      )}
      {downloads !== null && <Failure text={failure} className="px-4" />}
    </Section>
  );
}

function LargeFolderDialog({ asking, onCancel, onWatch }: { asking: FolderCount | null; onCancel: () => void; onWatch: () => void }) {
  return (
    <Dialog
      open={asking !== null}
      onClose={onCancel}
      size="narrow"
      title={asking ? `Der Ordner enthält ${asking.files.toLocaleString("de-DE")} Dateien, ${asking.readable.toLocaleString("de-DE")} davon kann das Archiv lesen` : ""}
      actions={
        <>
          <Button onClick={onCancel}>Abbrechen</Button>
          <Button
            kind="primary"
            onClick={() => {
              onCancel();
              onWatch();
            }}
          >
            Beobachten
          </Button>
        </>
      }
    >
      <p className="text-fg-muted">Das Archiv nimmt nur die lesbaren auf, die anderen bleiben, wo sie sind.</p>
    </Dialog>
  );
}
