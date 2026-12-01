// "Einstellungen" (#49, knowledge/decision-views.md): what is set up once, as a view with pages. The list of pages at
// the left, the chosen page at the right, the path "Einstellungen › <Seite>". The pages Ordner, Postfächer, Namen and
// Kategorien hold what four dialogs held before, with the same commands.
import { useEffect, useState } from "react";
import { type ArchiveInfo, type BackgroundRow, type ModelRow, type ModelStatus, type TrashInfo, commands } from "../bindings";
import { FoldersPage } from "../documents/Folders";
import { MailboxesPage } from "../documents/Mailboxes";
import { TemplatesPage } from "../documents/Names";
import { CategoriesPage } from "../money/Categories";
import type { BookingJump } from "../navigation";
import { PartiesPage } from "./Parties";
import { Button, ChooseField, Consequences, Dialog, Failure, Icon, Segmented, Switch, isMac, applySize, cn, readSize, writeLayout, type IconName, type Size } from "../ui";
import { Page, Panel } from "./Page";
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
  useEffect(() => {
    // failure: a list that failed marks nothing here, its own page shows the failure.
    void Promise.all([commands.listFolders(), commands.listMailboxes()]).then(([folders, mailboxes]) => {
      const found = new Set<SettingsPageId>();
      if (folders.status === "ok" && folders.data.some((folder) => folder.problem)) found.add("ordner");
      if (mailboxes.status === "ok" && mailboxes.data.some((mailbox) => mailbox.problem)) found.add("postfaecher");
      setProblems(found);
    });
  }, [page]);
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[200px_minmax(0,1fr)] gap-6 px-6 pt-4 pb-6">
      <nav aria-label="Seiten der Einstellungen" className="flex flex-col gap-px">
        {settingsPages.map((entry) => (
          <button
            key={entry.id}
            type="button"
            aria-current={entry.id === page ? "page" : undefined}
            onClick={() => onPage(entry.id)}
            className={cn(
              "flex h-8 items-center gap-2.5 rounded-row px-2 text-left transition-quick",
              entry.id === page ? "bg-selected font-medium text-fg" : "text-fg-muted hover:bg-hover hover:text-fg",
            )}
          >
            <Icon name={entry.icon} size={16} />
            <span className="flex-1">{entry.label}</span>
            {problems.has(entry.id) && <span aria-label="Problem" className="size-2 rounded-full bg-danger" />}
          </button>
        ))}
      </nav>
      <div className="flex min-h-0 flex-col overflow-y-auto">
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

function Row({ name, children }: { name: string; children: React.ReactNode }) {
  return (
    <div className="flex min-h-11 items-center gap-4 border-b border-line py-2 last:border-b-0">
      <span className="w-36 shrink-0 text-small text-fg-muted">{name}</span>
      <span className="min-w-0 flex-1 truncate">{children}</span>
    </div>
  );
}

function ModelPage() {
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [models, setModels] = useState<ModelRow[]>([]);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  /** One line after a change: which model reads from now on, or when the workers count. */
  const [told, setTold] = useState<string | null>(null);
  const test = async () => {
    setBusy(true);
    // failure: the status shows its failure below, without Ollama the list stays empty and the steps say what to do.
    const [result, listed] = await Promise.all([commands.modelStatus(), commands.listModels()]);
    setBusy(false);
    if (result.status === "ok") setStatus(result.data);
    setModels(listed.status === "ok" ? listed.data : []);
    setFailure(result.status === "error" ? result.error.message : null);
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
    setTold(`Ab dem nächsten Dokument liest ${name}`);
    await test();
  };
  const withoutModel = async (on: boolean) => {
    const result = await commands.setWithoutModel(on);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setTold(on ? "Wartende Dokumente gehen ohne Modell weiter" : null);
    await test();
  };
  const workers = async (count: number) => {
    const result = await commands.setWorkers(count);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setTold("Die Arbeiter zählen ab dem nächsten Start");
    await test();
  };
  const steps = status ? setupSteps(status) : [];
  const waiting = status ? waitingLine(status.waiting) : null;
  const names = models.some((one) => one.name === status?.name) || !status ? models : [{ name: status.name, size: "fehlt", default: status.name === status.defaultName }, ...models];
  return (
    <Page
      actions={
        <Button
          kind="primary"
          busy={busy}
          onClick={() => {
            // failure: the command has no failure of its own; the status read next shows what stands.
            void commands.recheckModel().then(test);
          }}
        >
          Erneut prüfen
        </Button>
      }
    >
      <Panel>
        <Row name="Modell">
          {status && names.length > 0 ? (
            <ChooseField label="Modell" value={status.name} onChange={(name) => void choose(name)} options={names.map((one) => ({ value: one.name, label: modelLabel(one) }))} className="max-w-md" />
          ) : (
            (status?.name ?? "…")
          )}
        </Row>
        <Row name="Adresse">{status?.address || "…"}</Row>
        <Row name="Zustand">
          {status ? (
            <span className="inline-flex items-center gap-2">
              <span className={cn("size-2 rounded-full", status.installed ? "bg-ok" : "bg-danger")} />
              {status.installed ? "bereit" : (status.problem ?? "nicht erreichbar")}
            </span>
          ) : (
            "…"
          )}
        </Row>
        {waiting && <Row name="Warten auf das Modell">{waiting}</Row>}
        <Row name="Ohne Modell lesen">
          {status ? (
            <span className="inline-flex items-center gap-3">
              <Switch label="Ohne Modell lesen" checked={status.withoutModel} onChange={(on) => void withoutModel(on)} />
              <span className="text-small text-fg-muted">{status.withoutModel ? "Fehlende Werte werden zu Fragen in Prüfen" : "Aus"}</span>
            </span>
          ) : (
            "…"
          )}
        </Row>
        <Row name="Arbeiter">
          {status ? (
            <span className="inline-flex items-center gap-3">
              <Segmented label="Arbeiter" value={String(status.workers)} onChange={(value) => void workers(Number(value))} options={[1, 2, 3, 4].map((count) => ({ value: String(count), label: String(count) }))} />
              <span className="text-small text-fg-muted">Standard {status.defaultWorkers}</span>
            </span>
          ) : (
            "…"
          )}
        </Row>
      </Panel>
      {told && <p className="text-small text-fg-muted">{told}</p>}
      <Failure text={failure} />
      {steps.length > 0 && (
        <section aria-label="Einrichten" className="flex flex-col gap-2">
          <span className="text-small font-medium text-fg-muted">Einrichten</span>
          <ol className="flex flex-col rounded-panel bg-surface px-4 py-1 shadow-panel">
            {steps.map((step, at) => (
              <li key={step.text} className="flex min-h-11 items-center gap-3 border-b border-line py-2 last:border-b-0">
                <span className="w-5 text-small text-fg-muted tabular-nums">{at + 1}</span>
                <span className="flex-1">{step.text}</span>
                {step.command && (
                  <>
                    <code className="rounded-control bg-field px-2 py-1 text-small">{step.command}</code>
                    <Button size="small" kind="plain" onClick={() => void navigator.clipboard.writeText(step.command ?? "")}>
                      Kopieren
                    </Button>
                  </>
                )}
              </li>
            ))}
          </ol>
        </section>
      )}
    </Page>
  );
}

function ArchivePage() {
  const [info, setInfo] = useState<ArchiveInfo | null>(null);
  const [trash, setTrash] = useState<TrashInfo | null>(null);
  const [emptying, setEmptying] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const loadTrash = async () => {
    const result = await commands.trashInfo();
    if (result.status === "ok") setTrash(result.data);
    else setFailure(result.error.message);
  };
  useEffect(() => {
    void commands.archiveInfo().then((result) => {
      if (result.status === "ok") setInfo(result.data);
      else setFailure(result.error.message);
    });
    void loadTrash();
  }, []);
  const revealTrash = async () => {
    const result = await commands.revealTrash();
    setFailure(result.status === "error" ? result.error.message : null);
  };
  const emptyTrash = async () => {
    const result = await commands.emptyTrash();
    setEmptying(false);
    setFailure(result.status === "error" ? result.error.message : null);
    await loadTrash();
  };
  const number = (count: number) => count.toLocaleString("de-DE");
  const revealLog = async () => {
    const result = await commands.revealLog();
    setFailure(result.status === "error" ? result.error.message : null);
  };
  return (
    <Page
      actions={
        <Button kind="plain" icon="folder" onClick={() => void revealLog()}>
          Protokoll im Ordner zeigen
        </Button>
      }
    >
      <Panel>
        <Row name="Ort">{info?.folder ?? "…"}</Row>
        <Row name="Besteht aus">{info?.parts ?? "…"}</Row>
        <Row name="Dokumente">{info ? number(info.documents) : "…"}</Row>
        <Row name="Buchungen">{info ? number(info.bookings) : "…"}</Row>
        <Row name="Konten">{info ? number(info.accounts) : "…"}</Row>
        <Row name="PDFs">{info ? <span className={info.pdf === "bereit" ? undefined : "text-danger"}>{info.pdf}</span> : "…"}</Row>
      </Panel>
      <Failure text={failure} />
      <section aria-label="Papierkorb" className="flex flex-col gap-2">
        <span className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-small font-medium text-fg-muted">Papierkorb</span>
          <span className="flex gap-1">
            <Button size="small" kind="plain" icon="folder" onClick={() => void revealTrash()}>
              Im Ordner zeigen
            </Button>
            <Button size="small" kind="plain" icon="trash" disabled={!trash || trash.files === 0} onClick={() => setEmptying(true)}>
              Papierkorb leeren …
            </Button>
          </span>
        </span>
        <Panel>
          <Row name="Inhalt">{trash ? <span className="tabular-nums">{trash.files === 0 ? "leer" : `${number(trash.files)} ${trash.files === 1 ? "Datei" : "Dateien"} · ${trash.size}`}</span> : "…"}</Row>
        </Panel>
      </section>
      <Dialog
        open={emptying}
        onClose={() => setEmptying(false)}
        size="narrow"
        title="Papierkorb leeren"
        actions={
          <>
            <Button onClick={() => setEmptying(false)}>Abbrechen</Button>
            <Button kind="danger" icon="trash" onClick={() => void emptyTrash()}>
              Leeren
            </Button>
          </>
        }
      >
        <Consequences goes={[`${trash ? number(trash.files) : 0} ${trash?.files === 1 ? "Datei" : "Dateien"} für immer, nicht rückgängig zu machen`]} stays={["Das Archiv und seine Dokumente"]} />
      </Dialog>
      {info && info.snapshots.length > 0 && (
        <section aria-label="Sicherungen" className="flex flex-col gap-2">
          <span className="text-small font-medium text-fg-muted">Sicherungen</span>
          <Panel>
            {info.snapshots.map((snapshot) => (
              <Row key={snapshot.name} name={new Date(snapshot.takenAt).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" })}>
                <span className="text-fg-muted">{snapshot.reason}</span>
              </Row>
            ))}
          </Panel>
        </section>
      )}
    </Page>
  );
}

/** "Hintergrund" (#71): the archive fills while the window is closed. Both switches are off until the owner turns them on. */
function BackgroundPage() {
  const [row, setRow] = useState<BackgroundRow | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const load = () => {
    void commands.backgroundSettings().then((result) => {
      if (result.status === "ok") setRow(result.data);
      else setFailure(result.error.message);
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
  return (
    <Page>
      <Failure text={failure} />
      <Panel>
        <Row name="Mit dem Computer starten">
          <Switch label="Mit dem Computer starten" checked={row?.startWithComputer ?? false} disabled={row === null} onChange={(on) => void set("start", on)} />
        </Row>
        <Row name="Beim Schließen weiterlaufen">
          <Switch label="Beim Schließen weiterlaufen" checked={row?.keepRunning ?? false} disabled={row === null} onChange={(on) => void set("keep", on)} />
        </Row>
      </Panel>
      <p className="max-w-2xl text-small text-fg-muted">
        Gestartet mit dem Computer öffnet Finanzarchiv kein Fenster und liest Ordner und Postfächer still. Läuft es beim Schließen weiter, bleibt ein Symbol in der {isMac ? "Menüleiste" : "Taskleiste"}: es öffnet das Fenster, pausiert den Eingang, beendet die App und zeigt, wie viele Dokumente in „Prüfen“ warten. Es meldet sich nie von selbst.
      </p>
    </Page>
  );
}

function LookPage() {
  const [theme, setTheme] = useState<Theme>(storedTheme());
  const [size, setSize] = useState<Size>(readSize());
  return (
    <Page>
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
        <Row name="Größe">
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

function AboutPage({ version }: { version: string | null }) {
  return (
    <Page>
      <Panel>
        <Row name="Version">{version ?? "…"}</Row>
      </Panel>
      <section aria-label="Tasten" className="flex flex-col gap-2">
        <span className="text-small font-medium text-fg-muted">Tasten</span>
        <Panel>
          {Object.values(KEYS).map((entry) => (
            <Row key={entry.what} name={keyLabel(entry, isMac)}>
              <span className="flex justify-between gap-3">
                <span className="truncate">{entry.what}</span>
                <span className="shrink-0 text-small text-fg-muted">{entry.where}</span>
              </span>
            </Row>
          ))}
        </Panel>
      </section>
      <section aria-label="Lizenzen" className="flex flex-col gap-2">
        <span className="text-small font-medium text-fg-muted">Lizenzen</span>
        <Panel>
          {licences.map((entry) => (
            <Row key={entry.name} name={entry.name}>
              <span className="flex justify-between gap-3">
                <span className="truncate">{entry.what}</span>
                <span className="shrink-0 text-small text-fg-muted">{entry.licence}</span>
              </span>
            </Row>
          ))}
        </Panel>
      </section>
    </Page>
  );
}
