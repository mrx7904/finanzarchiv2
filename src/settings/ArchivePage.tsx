import { useEffect, useState } from "react";
import { type ArchiveInfo, type TrashInfo, commands } from "../bindings";
import { Button, Consequences, Dialog, Failure } from "../ui";
import { LoadFailure, Page, Panel, Pending, Row, Section, StateWord } from "./Page";
import { lastSnapshot, pdfState } from "./steps";

export function ArchivePage() {
  const { info, unread, loadInfo } = useArchiveInfo();
  const { trash, trashUnread, loadTrash } = useTrash();
  const [emptying, setEmptying] = useState(false);
  /** An action the core refused, where the owner acted. */
  const [failure, setFailure] = useState<string | null>(null);
  const [trashFailure, setTrashFailure] = useState<string | null>(null);
  const revealTrash = async () => {
    const result = await commands.revealTrash();
    setTrashFailure(result.status === "error" ? result.error.message : null);
  };
  const emptyTrash = async () => {
    const result = await commands.emptyTrash();
    setEmptying(false);
    setTrashFailure(result.status === "error" ? result.error.message : null);
    await loadTrash();
  };
  const revealLog = async () => {
    const result = await commands.revealLog();
    setFailure(result.status === "error" ? result.error.message : null);
  };
  return (
    <Page
      id="archiv"
      actions={
        <Button kind="plain" icon="folder" onClick={() => void revealLog()}>
          Protokoll im Ordner zeigen
        </Button>
      }
      sections={{
        ort: unread && !info ? <LoadFailure text={unread} onRetry={loadInfo} /> : placeSection(info, failure),
        papierkorb: trashSection({ trash, trashUnread, trashFailure, loadTrash, revealTrash, onEmpty: () => setEmptying(true) }),
        // The snapshots themselves lie in the folder, the page says only that the archive is saved and how often.
        sicherungen: info ? snapshotsSection(info) : undefined,
      }}
    >
      <Dialog
        open={emptying}
        onClose={() => setEmptying(false)}
        size="narrow"
        title="Papierkorb leeren?"
        actions={
          <>
            <Button onClick={() => setEmptying(false)}>Abbrechen</Button>
            <Button kind="danger" icon="trash" onClick={() => void emptyTrash()}>
              Leeren
            </Button>
          </>
        }
      >
        <Consequences goes={[`${filesText(trash?.files ?? 0)} für immer, nicht rückgängig zu machen`]} stays={["Das Archiv und seine Dokumente"]} />
      </Dialog>
    </Page>
  );
}

/** Where the archive lies and whether PDFs can be read; `unread` says why not, in place of its rows. */
function useArchiveInfo() {
  const [info, setInfo] = useState<ArchiveInfo | null>(null);
  const [unread, setUnread] = useState<string | null>(null);
  const loadInfo = () => {
    void commands.archiveInfo().then((result) => {
      if (result.status === "ok") setInfo(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(() => {
    loadInfo();
  }, []);
  return { info, unread, loadInfo };
}

function useTrash() {
  const [trash, setTrash] = useState<TrashInfo | null>(null);
  const [trashUnread, setTrashUnread] = useState<string | null>(null);
  const loadTrash = async () => {
    const result = await commands.trashInfo();
    if (result.status === "ok") setTrash(result.data);
    setTrashUnread(result.status === "error" ? result.error.message : null);
  };
  useEffect(() => {
    void loadTrash();
  }, []);
  return { trash, trashUnread, loadTrash };
}

const filesText = (count: number) => `${count.toLocaleString("de-DE")} ${count === 1 ? "Datei" : "Dateien"}`;

function placeSection(info: ArchiveInfo | null, failure: string | null) {
  return (
    <Section title="Speicherort">
      <Panel>
        <Row name="Ort">{info ? info.folder : <Pending width="w-56" />}</Row>
        <Row name="PDFs">{info ? <StateWord state={pdfState(info.pdfProblem)} /> : <Pending width="w-16" />}</Row>
      </Panel>
      <Failure text={failure} className="px-4" />
    </Section>
  );
}

type TrashOf = { trash: TrashInfo | null; trashUnread: string | null; trashFailure: string | null; loadTrash: () => Promise<void>; revealTrash: () => Promise<void>; onEmpty: () => void };

function trashSection({ trash, trashUnread, trashFailure, loadTrash, revealTrash, onEmpty }: TrashOf) {
  return (
    <Section
      title="Papierkorb"
      actions={
        <>
          <Button size="small" kind="plain" icon="folder" onClick={() => void revealTrash()}>
            Im Ordner zeigen
          </Button>
          <Button size="small" kind="plain" icon="trash" disabled={!trash || trash.files === 0} onClick={onEmpty}>
            Leeren …
          </Button>
        </>
      }
    >
      {trashUnread && !trash ? (
        <LoadFailure text={trashUnread} onRetry={() => void loadTrash()} />
      ) : (
        <Panel>
          <Row name="Inhalt">{trash ? <span className="text-fg-muted tabular-nums">{trash.files === 0 ? "leer" : `${filesText(trash.files)} · ${trash.size}`}</span> : <Pending width="w-28" />}</Row>
        </Panel>
      )}
      <Failure text={trashFailure} className="px-4" />
    </Section>
  );
}

function snapshotsSection(info: ArchiveInfo) {
  const last = lastSnapshot(info.snapshots);
  return (
    <Section title="Sicherungen">
      <Panel>
        <Row name="Zuletzt">
          <span className="text-fg-muted tabular-nums">{last ? new Date(last).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" }) : "noch keine"}</span>
        </Row>
        <Row name="Rhythmus">täglich und vor jeder Umstellung</Row>
      </Panel>
    </Section>
  );
}
