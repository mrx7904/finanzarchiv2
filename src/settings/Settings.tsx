// "Einstellungen" (#49, knowledge/decision-views.md): what is set up once, as a view with pages. The list of pages at
// the left, the chosen page at the right, the path "Einstellungen › <Seite>". The pages Ordner, Postfächer, Namen and
// Kategorien hold what four dialogs held before, with the same commands. Since #114 every page stands on the grid of
// `Page.tsx`: sections under a name, rows with their name at the left and their control on one edge.
import { useEffect, useState } from "react";
import { type ArchiveInfo, type BackgroundRow, type ModelRow, type ModelStatus, type TrashInfo, commands } from "../bindings";
import { FoldersPage } from "../documents/Folders";
import { MailboxesPage } from "../documents/Mailboxes";
import { TemplatesPage } from "../documents/Names";
import { CategoriesPage } from "../money/Categories";
import type { BookingJump } from "../navigation";
import { PartiesPage } from "./Parties";
import { Button, ChooseField, Consequences, Dialog, Failure, Icon, Kbd, Segmented, Switch, isMac, applySize, cn, readSize, writeLayout, type IconName, type Size } from "../ui";
import { LoadFailure, Page, Panel, Pending, Row, Section } from "./Page";
import { chooseTheme, storedTheme, type Theme } from "./theme";
import { modelLabel, setupSteps, waitingLine } from "./model";
import { KEYS, keyLabel } from "../keys";

export type SettingsPageId = "ordner" | "postfaecher" | "namen" | "kategorien" | "partner" | "modell" | "archiv" | "hintergrund" | "darstellung" | "ueber";

/** The pages with the words the owner may search them by (rule 22). */
export const settingsPages: { id: SettingsPageId; label: string; icon: IconName; words: string }[] = [
  { id: "ordner", label: "Ordner", icon: "folder", words: "Ordner beobachten, Eingang, Downloads" },
  { id: "postfaecher", label: "Postfächer", icon: "mail", words: "Gmail, Mail, E-Mail, Postfach, App-Passwort" },
  { id: "namen", label: "Namen", icon: "document", words: "Namensvorlagen, Dateinamen, Umbenennen" },
  { id: "kategorien", label: "Kategorien", icon: "receipt", words: "Kategorie, Ausgaben, Einnahmen" },
  { id: "partner", label: "Partner", icon: "card", words: "Zahlungspartner, Empfänger, Schreibweisen, Zusammenführen" },
  { id: "modell", label: "Modell", icon: "scale", words: "KI, Ollama, lokales Modell, Verbindung" },
  { id: "archiv", label: "Archiv", icon: "inbox", words: "Archivordner, Sicherungen, Speicherort" },
  { id: "hintergrund", label: "Hintergrund", icon: "home", words: "Autostart, mit dem Computer starten, weiterlaufen, Tray, Menüleiste" },
  { id: "darstellung", label: "Darstellung", icon: "gear", words: "Hell, Dunkel, Farbschema, Aussehen" },
  { id: "ueber", label: "Über", icon: "more", words: "Version, Lizenzen, Tasten, Tastenkürzel" },
];

export function Settings({ page, onPage, onBookings, version }: { page: SettingsPageId; onPage: (page: SettingsPageId) => void; onBookings?: (filter: BookingJump) => void; version: string | null }) {
  // A problem of a folder or a mailbox shows in the list of pages too.
  const [problems, setProblems] = useState<Set<SettingsPageId>>(new Set());
  // Looked at again when the owner comes back to the window, so a problem fixed meanwhile loses its dot (#141).
  const [looked, setLooked] = useState(0);
  useEffect(() => {
    const again = () => setLooked((before) => before + 1);
    window.addEventListener("focus", again);
    window.addEventListener("click", again);
    return () => {
      window.removeEventListener("focus", again);
      window.removeEventListener("click", again);
    };
  }, []);
  useEffect(() => {
    // failure: a list that failed marks nothing here, its own page shows the failure.
    void Promise.all([commands.listFolders(), commands.listMailboxes()]).then(([folders, mailboxes]) => {
      const found = new Set<SettingsPageId>();
      if (folders.status === "ok" && folders.data.some((folder) => folder.problem)) found.add("ordner");
      if (mailboxes.status === "ok" && mailboxes.data.some((mailbox) => mailbox.problem)) found.add("postfaecher");
      setProblems(found);
    });
  }, [page, looked]);
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[200px_minmax(0,1fr)] gap-6 px-6 pt-4">
      <nav aria-label="Seiten der Einstellungen" className="flex min-h-0 flex-col gap-px overflow-y-auto pb-6">
        {settingsPages.map((entry) => {
          const here = entry.id === page;
          return (
            <button
              key={entry.id}
              type="button"
              aria-current={here ? "page" : undefined}
              onClick={() => onPage(entry.id)}
              className={cn(
                "flex h-8 shrink-0 items-center gap-2.5 rounded-row px-2.5 text-left transition-quick",
                here ? "bg-selected font-medium text-fg" : "text-fg-muted hover:bg-hover hover:text-fg",
              )}
            >
              <Icon name={entry.icon} size={16} />
              <span className="min-w-0 flex-1 truncate">{entry.label}</span>
              {problems.has(entry.id) && <span role="img" aria-label="Problem" title="Hier stimmt etwas nicht" className="size-2 shrink-0 rounded-full bg-danger" />}
            </button>
          );
        })}
      </nav>
      <div className="flex min-h-0 min-w-0 flex-col overflow-y-auto pb-6">
        {page === "ordner" && <FoldersPage />}
        {page === "postfaecher" && <MailboxesPage />}
        {page === "namen" && <TemplatesPage />}
        {page === "kategorien" && <CategoriesPage />}
        {page === "partner" && <PartiesPage onBookings={onBookings} />}
        {page === "modell" && <ModelPage />}
        {page === "archiv" && <ArchivePage />}
        {page === "hintergrund" && <BackgroundPage />}
        {page === "darstellung" && <LookPage />}
        {page === "ueber" && <AboutPage version={version} />}
      </div>
    </div>
  );
}

function ModelPage() {
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [models, setModels] = useState<ModelRow[]>([]);
  const [busy, setBusy] = useState(false);
  /** The status could not be read: the page says so where its rows would stand. */
  const [unread, setUnread] = useState<string | null>(null);
  /** A change the core refused, under the rows where the owner acted. */
  const [failure, setFailure] = useState<string | null>(null);
  /** One line after a change: which model reads from now on, or when the workers count. */
  const [told, setTold] = useState<string | null>(null);
  const test = async () => {
    setBusy(true);
    // failure: the status shows its failure in place of the rows, without Ollama the list stays empty and the steps say what to do.
    const [result, listed] = await Promise.all([commands.modelStatus(), commands.listModels()]);
    setBusy(false);
    if (result.status === "ok") setStatus(result.data);
    setModels(listed.status === "ok" ? listed.data : []);
    setUnread(result.status === "error" ? result.error.message : null);
  };
  useEffect(() => {
    void test();
  }, []);
  const choose = async (name: string) => {
    const result = await commands.chooseModel(name);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setFailure(null);
    setTold(`Ab dem nächsten Dokument liest ${name}`);
    await test();
  };
  const withoutModel = async (on: boolean) => {
    const result = await commands.setWithoutModel(on);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setFailure(null);
    setTold(on ? "Wartende Dokumente gehen ohne Modell weiter" : null);
    await test();
  };
  const workers = async (count: number) => {
    const result = await commands.setWorkers(count);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setFailure(null);
    setTold("Die Arbeiter zählen ab dem nächsten Start");
    await test();
  };
  const recheck = () => {
    // failure: the command has no failure of its own; the status read next shows what stands.
    void commands.recheckModel().then(test);
  };
  const steps = status ? setupSteps(status) : [];
  const waiting = status ? waitingLine(status.waiting) : null;
  const names = models.some((one) => one.name === status?.name) || !status ? models : [{ name: status.name, size: "fehlt", default: status.name === status.defaultName }, ...models];
  return (
    <Page
      actions={
        <Button kind="primary" busy={busy} onClick={recheck}>
          Erneut prüfen
        </Button>
      }
    >
      {unread && !status ? (
        <LoadFailure text={unread} onRetry={recheck} />
      ) : (
        <Section title="Lokales Modell">
          <Panel>
            <Row name="Modell">
              {status && names.length > 0 ? (
                <ChooseField label="Modell" hideLabel value={status.name} onChange={(name) => void choose(name)} options={names.map((one) => ({ value: one.name, label: modelLabel(one) }))} className="w-full max-w-sm" />
              ) : status ? (
                status.name
              ) : (
                <Pending width="w-48" />
              )}
            </Row>
            <Row name="Adresse">{status ? status.address : <Pending width="w-40" />}</Row>
            <Row name="Zustand">
              {status ? (
                <span className="inline-flex min-w-0 items-center gap-2">
                  <span aria-hidden className={cn("size-2 shrink-0 rounded-full", status.installed ? "bg-ok" : "bg-danger")} />
                  <span className="min-w-0">{status.installed ? "bereit" : (status.problem ?? "nicht erreichbar")}</span>
                </span>
              ) : (
                <Pending width="w-16" />
              )}
            </Row>
            {waiting && <Row name="Warten auf das Modell">{waiting}</Row>}
          </Panel>
        </Section>
      )}
      {status && (
        <Section title="Lesen">
          <Panel>
            <Row name="Ohne Modell lesen" help={status.withoutModel ? "Fehlende Werte werden zu Fragen in „Prüfen“." : "Ein Dokument wartet, bis das Modell bereit ist."}>
              <Switch label="Ohne Modell lesen" hideLabel checked={status.withoutModel} onChange={(on) => void withoutModel(on)} />
            </Row>
            <Row name="Arbeiter" help={`So viele Dokumente liest das Archiv zugleich, ab dem nächsten Start. Standard ${status.defaultWorkers}.`}>
              <Segmented label="Arbeiter" value={String(status.workers)} onChange={(value) => void workers(Number(value))} options={[1, 2, 3, 4].map((count) => ({ value: String(count), label: String(count) }))} />
            </Row>
          </Panel>
          {told && <p className="px-4 text-small text-fg-muted">{told}</p>}
          <Failure text={failure} className="px-4" />
        </Section>
      )}
      {steps.length > 0 && (
        <Section title="Einrichten">
          <Panel>
            <ol className="flex flex-col">
              {steps.map((step, at) => (
                <li key={step.text} className="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1 border-b border-line py-2 last:border-b-0">
                  <span className="w-4 shrink-0 text-small text-fg-muted tabular-nums">{at + 1}</span>
                  <span className="min-w-0 flex-1">{step.text}</span>
                  {step.command && (
                    <span className="flex min-w-0 items-center gap-1">
                      <code title={step.command} className="min-w-0 truncate rounded-control bg-field px-2 py-1 text-small">
                        {step.command}
                      </code>
                      <Button size="small" kind="plain" onClick={() => void navigator.clipboard.writeText(step.command ?? "")}>
                        Kopieren
                      </Button>
                    </span>
                  )}
                </li>
              ))}
            </ol>
          </Panel>
        </Section>
      )}
    </Page>
  );
}

function ArchivePage() {
  const [info, setInfo] = useState<ArchiveInfo | null>(null);
  const [trash, setTrash] = useState<TrashInfo | null>(null);
  const [emptying, setEmptying] = useState(false);
  /** What the archive or the trash could not read, in place of its rows. */
  const [unread, setUnread] = useState<string | null>(null);
  const [trashUnread, setTrashUnread] = useState<string | null>(null);
  /** An action the core refused, where the owner acted. */
  const [failure, setFailure] = useState<string | null>(null);
  const [trashFailure, setTrashFailure] = useState<string | null>(null);
  const loadTrash = async () => {
    const result = await commands.trashInfo();
    if (result.status === "ok") setTrash(result.data);
    setTrashUnread(result.status === "error" ? result.error.message : null);
  };
  const loadInfo = () => {
    void commands.archiveInfo().then((result) => {
      if (result.status === "ok") setInfo(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(() => {
    loadInfo();
    void loadTrash();
  }, []);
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
  const number = (count: number) => count.toLocaleString("de-DE");
  const files = (count: number) => `${number(count)} ${count === 1 ? "Datei" : "Dateien"}`;
  const counted = (value: number | undefined) => (value === undefined ? <Pending width="w-12" /> : <span className="tabular-nums">{number(value)}</span>);
  return (
    <Page
      actions={
        <Button kind="plain" icon="folder" onClick={() => void revealLog()}>
          Protokoll im Ordner zeigen
        </Button>
      }
    >
      <Failure text={failure} className="px-4" />
      {unread && !info ? (
        <LoadFailure text={unread} onRetry={loadInfo} />
      ) : (
        <Section title="Ort und Inhalt">
          <Panel>
            <Row name="Ort">{info ? info.folder : <Pending width="w-56" />}</Row>
            <Row name="Besteht aus">{info ? info.parts : <Pending width="w-64" />}</Row>
            <Row name="Dokumente">{counted(info?.documents)}</Row>
            <Row name="Buchungen">{counted(info?.bookings)}</Row>
            <Row name="Konten">{counted(info?.accounts)}</Row>
            <Row name="PDFs">{info ? <span className={info.pdf === "bereit" ? undefined : "text-danger"}>{info.pdf}</span> : <Pending width="w-16" />}</Row>
          </Panel>
        </Section>
      )}
      <Section
        title="Papierkorb"
        actions={
          <>
            <Button size="small" kind="plain" icon="folder" onClick={() => void revealTrash()}>
              Im Ordner zeigen
            </Button>
            <Button size="small" kind="plain" icon="trash" disabled={!trash || trash.files === 0} onClick={() => setEmptying(true)}>
              Papierkorb leeren …
            </Button>
          </>
        }
      >
        {trashUnread && !trash ? (
          <LoadFailure text={trashUnread} onRetry={() => void loadTrash()} />
        ) : (
          <Panel>
            <Row name="Inhalt">{trash ? <span className="tabular-nums">{trash.files === 0 ? "leer" : `${files(trash.files)} · ${trash.size}`}</span> : <Pending width="w-28" />}</Row>
          </Panel>
        )}
        <Failure text={trashFailure} className="px-4" />
      </Section>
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
        <Consequences goes={[`${files(trash?.files ?? 0)} für immer, nicht rückgängig zu machen`]} stays={["Das Archiv und seine Dokumente"]} />
      </Dialog>
      {info && (
        <Section title="Sicherungen">
          <Panel>
            {info.snapshots.length === 0 ? (
              <p className="flex min-h-11 items-center py-2 text-fg-muted">Noch keine. Das Archiv sichert sich von selbst, einmal am Tag.</p>
            ) : (
              info.snapshots.map((snapshot) => (
                <Row key={snapshot.name} name={<span className="tabular-nums">{new Date(snapshot.takenAt).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" })}</span>}>
                  {snapshot.reason}
                </Row>
              ))
            )}
          </Panel>
        </Section>
      )}
    </Page>
  );
}

/** "Hintergrund" (#71): the archive fills while the window is closed. Both switches are off until the owner turns them on. */
function BackgroundPage() {
  const [row, setRow] = useState<BackgroundRow | null>(null);
  const [unread, setUnread] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const load = () => {
    void commands.backgroundSettings().then((result) => {
      if (result.status === "ok") setRow(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);
  const set = async (which: "start" | "keep", on: boolean) => {
    if (which === "start") {
      const started = await commands.setStartWithComputer(on);
      setFailure(started.status === "error" ? started.error.message : null);
    } else {
      const kept = await commands.setKeepRunning(on);
      setFailure(kept.status === "error" ? kept.error.message : null);
    }
    load();
  };
  const bar = isMac ? "Menüleiste" : "Taskleiste";
  return (
    <Page>
      {unread && !row ? (
        <LoadFailure text={unread} onRetry={load} />
      ) : (
        <Section title="Im Hintergrund">
          <Panel>
            <Row name="Mit dem Computer starten" help="Ohne Fenster. Ordner und Postfächer werden still gelesen.">
              <Switch label="Mit dem Computer starten" hideLabel checked={row?.startWithComputer ?? false} disabled={row === null} onChange={(on) => void set("start", on)} />
            </Row>
            <Row name="Beim Schließen weiterlaufen" help={`Ein Symbol in der ${bar} öffnet das Fenster, pausiert den Eingang, beendet die App und zeigt, wie viele Dokumente in „Prüfen“ warten. Es meldet sich nie von selbst.`}>
              <Switch label="Beim Schließen weiterlaufen" hideLabel checked={row?.keepRunning ?? false} disabled={row === null} onChange={(on) => void set("keep", on)} />
            </Row>
          </Panel>
          <Failure text={failure} className="px-4" />
        </Section>
      )}
    </Page>
  );
}

function LookPage() {
  const [theme, setTheme] = useState<Theme>(storedTheme());
  const [size, setSize] = useState<Size>(readSize());
  useEffect(() => {
    const follow = () => setSize(readSize());
    window.addEventListener("finanzarchiv:size", follow);
    return () => window.removeEventListener("finanzarchiv:size", follow);
  }, []);
  return (
    <Page>
      <Section title="Fenster">
        <Panel>
          <Row name="Farbschema">
            <Segmented
              label="Farbschema"
              value={theme}
              onChange={(value) => {
                setTheme(value);
                chooseTheme(value);
              }}
              options={[
                { value: "system", label: "Wie das System" },
                { value: "light", label: "Hell" },
                { value: "dark", label: "Dunkel" },
              ]}
            />
          </Row>
          <Row name="Größe" help={`Auch mit ${isMac ? "⌘" : "Strg"} und +, − oder 0.`}>
            <Segmented
              label="Größe"
              value={size}
              onChange={(value) => {
                setSize(value);
                writeLayout("size", value === "mittel" ? null : value);
                void applySize(value);
              }}
              options={[
                { value: "klein", label: "Klein" },
                { value: "mittel", label: "Mittel" },
                { value: "gross", label: "Groß" },
              ]}
            />
          </Row>
        </Panel>
      </Section>
    </Page>
  );
}

/** The pieces and packages of the window with their sources and licences (knowledge/decision-ui-libraries.md). */
export const licences: { name: string; what: string; licence: string }[] = [
  { name: "React 19.3.1", what: "Oberfläche", licence: "MIT" },
  { name: "Tauri 2", what: "Fenster und Kern", licence: "MIT oder Apache-2.0" },
  { name: "motion 14.14.0", what: "Bewegung", licence: "MIT" },
  { name: "cmdk 1.1.1", what: "Schnellsuche", licence: "MIT" },
  { name: "clsx 2.1.1", what: "Klassen", licence: "MIT" },
  { name: "Beautiful UI", what: "Liste, Menü, Felder, leerer Zustand", licence: "MIT, Shane Levine" },
  { name: "Magic UI", what: "Einblenden des leeren Zustands", licence: "MIT" },
  { name: "Aceternity UI", what: "Ideen für Dialog und Knopf", licence: "nur die Idee" },
  { name: "RareUI", what: "Ideen für Spinner, Schalter, Segmente", licence: "nur die Idee" },
  { name: "21st.dev", what: "Ideen für Pfad, Tasten, Ladezeilen, Filter", licence: "nur die Idee" },
  { name: "PDFium", what: "Seiten der Dokumente", licence: "BSD-3-Clause und Apache-2.0" },
];

/** A row of two texts, the second quieter, each shown in full on hover where it is cut. */
function TwoTexts({ text, note }: { text: string; note: string }) {
  return (
    <>
      <span title={text} className="min-w-0 flex-1 truncate">
        {text}
      </span>
      <span title={note} className="max-w-[45%] shrink-0 truncate text-small text-fg-muted">
        {note}
      </span>
    </>
  );
}

function AboutPage({ version }: { version: string | null }) {
  return (
    <Page>
      <Section title="Finanzarchiv">
        <Panel>
          <Row name="Version">{version ?? <Pending width="w-16" />}</Row>
        </Panel>
      </Section>
      <Section title="Tasten">
        <Panel>
          {Object.values(KEYS).map((entry) => (
            <Row
              key={entry.what}
              name={
                <span className="inline-flex flex-wrap gap-1">
                  {keyLabel(entry, isMac)
                    .split(" ")
                    .map((key) => (
                      <Kbd key={key}>{key}</Kbd>
                    ))}
                </span>
              }
            >
              <TwoTexts text={entry.what} note={entry.where} />
            </Row>
          ))}
        </Panel>
      </Section>
      <Section title="Lizenzen">
        <Panel>
          {licences.map((entry) => (
            <Row key={entry.name} name={entry.name}>
              <TwoTexts text={entry.what} note={entry.licence} />
            </Row>
          ))}
        </Panel>
      </Section>
    </Page>
  );
}
