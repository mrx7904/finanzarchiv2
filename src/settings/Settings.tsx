// "Einstellungen" (#49, knowledge/decision-views.md): what is set up once, as a view with pages. The list of pages at
// the left, the chosen page at the right, the path "Einstellungen › <Seite>". The pages Ordner, Postfächer, Namen and
// Kategorien hold what four dialogs held before, with the same commands.
// Since #165 it is plain settings in the manner of the settings of a system, as the owner chose in #164: the list of
// pages in three groups, a page sections of rows with a name and its control, no evaluation, no figure and no colour
// but the dot of a problem. The step of the view (`useViewStep`) gives the same settings calmer room: one column at S,
// two from M on, three at XL (`steps.ts`).
import { useEffect, useState, type KeyboardEvent, type ReactNode } from "react";
import { type ArchiveInfo, type BackgroundRow, type ModelRow, type ModelStatus, type TrashInfo, commands } from "../bindings";
import { FoldersPage } from "../documents/Folders";
import { MailboxesPage } from "../documents/Mailboxes";
import { TemplatesPage } from "../documents/Names";
import { useModelMissing } from "../intake/useModelMissing";
import { CategoriesPage } from "../money/Categories";
import type { BookingJump } from "../navigation";
import { PartiesPage } from "./Parties";
import { Button, ChooseField, Consequences, Dialog, Failure, Kbd, Segmented, Switch, isMac, applySize, cn, nextOption, readSize, useViewStep, writeLayout, type Size } from "../ui";
import { KeyRow, LoadFailure, Page, Panel, Pending, ProblemLine, Row, Section, StateWord } from "./Page";
import { PageList } from "./PageList";
import { chooseTheme, storedTheme, type Theme } from "./theme";
import { modelLabel, setupSteps } from "./model";
import { frameOf, lastSnapshot, modelState, pdfState, problemPages, settingsPages, type SettingsPageId } from "./steps";
import { KEYS, keyLabel } from "../keys";

export { settingsPages, type SettingsPageId };

type Seen = { folders?: { problem?: string | null }[] | undefined; mailboxes?: { problem?: string | null }[] | undefined };

export function Settings({ page, onPage, onBookings, version }: { page: SettingsPageId; onPage: (page: SettingsPageId) => void; onBookings?: (filter: BookingJump) => void; version: string | null }) {
  const step = useViewStep();
  const frame = frameOf(step);
  // A problem of a folder, a mailbox or the model shows in the list of pages too.
  const [seen, setSeen] = useState<Seen>({});
  const missingAtFirst = useModelMissing();
  /** What the page Modell read last, once it was opened: it is newer than the first look. */
  const [modelMissing, setModelMissing] = useState<boolean | null>(null);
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
      setSeen({ folders: folders.status === "ok" ? folders.data : undefined, mailboxes: mailboxes.status === "ok" ? mailboxes.data : undefined });
    });
  }, [page, looked]);
  const problems = problemPages({ ...seen, modelMissing: modelMissing ?? (missingAtFirst !== null) });
  return (
    <div
      data-settings={step}
      className="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)]"
      style={{ gridTemplateColumns: `${frame.nav}px minmax(0, 1fr)`, columnGap: frame.gap, padding: `${frame.pad[0]}px ${frame.pad[1]}px 0`, ["--settings-row" as string]: `${frame.row}px` }}
    >
      <PageList page={page} problems={problems} onPage={onPage} step={step} />
      {/* One pixel of room around what scrolls, so the hairline around a panel is not cut at its edge. */}
      <div className="-m-px flex min-h-0 min-w-0 flex-col overflow-y-auto p-px" style={{ paddingBottom: frame.pad[2] }}>
        {page === "ordner" && <FoldersPage />}
        {page === "postfaecher" && <MailboxesPage />}
        {page === "namen" && <TemplatesPage />}
        {page === "kategorien" && <CategoriesPage />}
        {page === "partner" && <PartiesPage onBookings={onBookings} />}
        {page === "modell" && <ModelPage onMissing={setModelMissing} />}
        {page === "archiv" && <ArchivePage />}
        {page === "hintergrund" && <BackgroundPage />}
        {page === "darstellung" && <LookPage />}
        {page === "ueber" && <AboutPage version={version} />}
      </div>
    </div>
  );
}

function ModelPage({ onMissing }: { onMissing: (missing: boolean) => void }) {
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
    if (result.status === "ok") {
      setStatus(result.data);
      onMissing(!result.data.installed);
    }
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
  const state = status ? modelState(status) : null;
  const names = models.some((one) => one.name === status?.name) || !status ? models : [{ name: status.name, size: "fehlt", default: status.name === status.defaultName }, ...models];
  return (
    <Page
      id="modell"
      actions={
        <Button kind="primary" icon="refresh" busy={busy} onClick={recheck}>
          Erneut prüfen
        </Button>
      }
      problem={
        state?.problem ? (
          <ProblemLine
            text={state.why ?? state.word}
            action={
              <Button size="small" busy={busy} onClick={recheck}>
                Erneut prüfen
              </Button>
            }
          />
        ) : undefined
      }
      sections={{
        modell:
          unread && !status ? (
            <LoadFailure text={unread} onRetry={recheck} />
          ) : (
            <Section title="Lokales Modell">
              <Panel>
                <Row name="Modell">
                  {status && names.length > 0 ? (
                    <ChooseField label="Modell" hideLabel value={status.name} onChange={(name) => void choose(name)} options={names.map((one) => ({ value: one.name, label: modelLabel(one) }))} className="w-85 max-w-full" />
                  ) : status ? (
                    status.name
                  ) : (
                    <Pending width="w-48" />
                  )}
                </Row>
                <Row name="Adresse">{status ? status.address : <Pending width="w-40" />}</Row>
                <Row name="Zustand">{state ? <StateWord state={state} /> : <Pending width="w-16" />}</Row>
              </Panel>
            </Section>
          ),
        lesen: status ? (
          <Section title="Lesen">
            <Panel>
              <Row name="Ohne Modell lesen" info="Fehlende Werte werden zu Fragen in Prüfen. Sonst wartet ein Dokument, bis das Modell bereit ist">
                <Switch label="Ohne Modell lesen" hideLabel checked={status.withoutModel} onChange={(on) => void withoutModel(on)} />
              </Row>
              <Row name="Arbeiter" info={`So viele Dokumente liest das Archiv zugleich, ab dem nächsten Start. Standard ${status.defaultWorkers}`}>
                <Segmented label="Arbeiter" value={String(status.workers)} onChange={(value) => void workers(Number(value))} options={[1, 2, 3, 4].map((count) => ({ value: String(count), label: String(count) }))} />
              </Row>
            </Panel>
            {told && <p className="px-4 text-small text-fg-muted">{told}</p>}
            <Failure text={failure} className="px-4" />
          </Section>
        ) : undefined,
        einrichten:
          steps.length > 0 ? (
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
          ) : undefined,
      }}
    />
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
  const files = (count: number) => `${count.toLocaleString("de-DE")} ${count === 1 ? "Datei" : "Dateien"}`;
  const last = info ? lastSnapshot(info.snapshots) : null;
  return (
    <Page
      id="archiv"
      actions={
        <Button kind="plain" icon="folder" onClick={() => void revealLog()}>
          Protokoll im Ordner zeigen
        </Button>
      }
      sections={{
        ort:
          unread && !info ? (
            <LoadFailure text={unread} onRetry={loadInfo} />
          ) : (
            <Section title="Speicherort">
              <Panel>
                <Row name="Ort">{info ? info.folder : <Pending width="w-56" />}</Row>
                <Row name="PDFs">{info ? <StateWord state={pdfState(info.pdf)} /> : <Pending width="w-16" />}</Row>
              </Panel>
              <Failure text={failure} className="px-4" />
            </Section>
          ),
        papierkorb: (
          <Section
            title="Papierkorb"
            actions={
              <>
                <Button size="small" kind="plain" icon="folder" onClick={() => void revealTrash()}>
                  Im Ordner zeigen
                </Button>
                <Button size="small" kind="plain" icon="trash" disabled={!trash || trash.files === 0} onClick={() => setEmptying(true)}>
                  Leeren …
                </Button>
              </>
            }
          >
            {trashUnread && !trash ? (
              <LoadFailure text={trashUnread} onRetry={() => void loadTrash()} />
            ) : (
              <Panel>
                <Row name="Inhalt">{trash ? <span className="text-fg-muted tabular-nums">{trash.files === 0 ? "leer" : `${files(trash.files)} · ${trash.size}`}</span> : <Pending width="w-28" />}</Row>
              </Panel>
            )}
            <Failure text={trashFailure} className="px-4" />
          </Section>
        ),
        // The snapshots themselves lie in the folder, the page says only that the archive is saved and how often (#164).
        sicherungen: info ? (
          <Section title="Sicherungen">
            <Panel>
              <Row name="Zuletzt">
                <span className="text-fg-muted tabular-nums">{last ? new Date(last).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" }) : "noch keine"}</span>
              </Row>
              <Row name="Rhythmus">täglich und vor jeder Umstellung</Row>
            </Panel>
          </Section>
        ) : undefined,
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
        <Consequences goes={[`${files(trash?.files ?? 0)} für immer, nicht rückgängig zu machen`]} stays={["Das Archiv und seine Dokumente"]} />
      </Dialog>
    </Page>
  );
}

/** "Hintergrund" (#71): the archive fills while the window is closed. Both switches are off until the owner turns them on. */
function BackgroundPage() {
  const [row, setRow] = useState<BackgroundRow | null>(null);
  const [unread, setUnread] = useState<string | null>(null);
  /** What the core refused, under the switch the owner turned. */
  const [failure, setFailure] = useState<{ at: "start" | "keep"; text: string } | null>(null);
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
      setFailure(started.status === "error" ? { at: which, text: started.error.message } : null);
    } else {
      const kept = await commands.setKeepRunning(on);
      setFailure(kept.status === "error" ? { at: which, text: kept.error.message } : null);
    }
    load();
  };
  const bar = isMac ? "Menüleiste" : "Taskleiste";
  return (
    <Page
      id="hintergrund"
      sections={
        unread && !row
          ? { start: <LoadFailure text={unread} onRetry={load} /> }
          : {
              start: (
                <Section title="Start">
                  <Panel>
                    <Row name="Mit dem Computer starten" info="Ohne Fenster. Ordner und Postfächer werden still gelesen">
                      <Switch label="Mit dem Computer starten" hideLabel checked={row?.startWithComputer ?? false} disabled={row === null} onChange={(on) => void set("start", on)} />
                    </Row>
                  </Panel>
                  <Failure text={failure?.at === "start" ? failure.text : null} className="px-4" />
                </Section>
              ),
              schliessen: (
                <Section title="Schließen">
                  <Panel>
                    <Row name="Beim Schließen weiterlaufen" info={`Ein Symbol in der ${bar} öffnet das Fenster, pausiert den Eingang, beendet die App und zeigt, wie viele Dokumente in Prüfen warten. Es meldet sich nie von selbst`}>
                      <Switch label="Beim Schließen weiterlaufen" hideLabel checked={row?.keepRunning ?? false} disabled={row === null} onChange={(on) => void set("keep", on)} />
                    </Row>
                  </Panel>
                  <Failure text={failure?.at === "keep" ? failure.text : null} className="px-4" />
                </Section>
              ),
            }
      }
    />
  );
}

type Tile<T extends string> = { value: T; label: string; picture: ReactNode };

/**
 * A choice of one as tiles with a small picture of what each gives (#164, drawn for this app after the drafts): the
 * chosen tile carries a ring, the arrow keys move the choice as in the segments.
 */
function Tiles<T extends string>({ label, value, onChange, options }: { label: string; value: T; onChange: (value: T) => void; options: Tile<T>[] }) {
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = nextOption(options, value, event.key);
    if (!next) return;
    event.preventDefault();
    onChange(next.value);
    event.currentTarget.querySelectorAll<HTMLElement>("[role='radio']")[options.findIndex((option) => option.value === next.value)]?.focus();
  };
  return (
    <div role="radiogroup" aria-label={label} onKeyDown={onKeyDown} className="flex gap-5 py-5">
      {options.map((option) => {
        const on = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onChange(option.value)}
            className={cn("flex max-w-50 min-w-0 flex-1 flex-col items-center gap-2.5 rounded-control text-small outline-offset-4 transition-quick", on ? "text-fg" : "text-fg-muted hover:text-fg")}
          >
            <span className={cn("relative block w-full overflow-hidden rounded-control", on ? "shadow-[0_0_0_2px_var(--fg)]" : "shadow-[inset_0_0_0_1px_var(--line-strong)]")}>{option.picture}</span>
            <span className="max-w-full truncate">{option.label}</span>
          </button>
        );
      })}
    </div>
  );
}

/** A small window in one scheme, drawn from the tokens of that scheme: the sidebar, a title and three lines. */
function SchemePicture({ of, rightHalf = false }: { of: "light" | "dark"; rightHalf?: boolean }) {
  return (
    <span data-theme={of} aria-hidden className="absolute inset-0 bg-canvas" style={rightHalf ? { clipPath: "inset(0 0 0 50%)" } : undefined}>
      <span className="absolute inset-y-0 left-0 w-[30%] bg-surface shadow-[1px_0_0_var(--line)]" />
      <span className="absolute top-[14%] left-[36%] h-[8%] w-[30%] rounded-[3px] bg-line-strong" />
      <span className="absolute top-[34%] left-[36%] h-[7%] w-[54%] rounded-[3px] bg-line-strong opacity-70" />
      <span className="absolute top-[50%] left-[36%] h-[7%] w-[40%] rounded-[3px] bg-line-strong opacity-70" />
      <span className="absolute top-[66%] left-[36%] h-[7%] w-[54%] rounded-[3px] bg-line-strong opacity-70" />
    </span>
  );
}

const scheme = (picture: ReactNode) => <span className="block aspect-[16/10] w-full">{picture}</span>;
const letters = (size: string) => (
  <span aria-hidden className="flex aspect-[2/1] w-full items-center justify-center bg-field leading-none text-fg" style={{ fontSize: size }}>
    Aa
  </span>
);

function LookPage() {
  const [theme, setTheme] = useState<Theme>(storedTheme());
  const [size, setSize] = useState<Size>(readSize());
  useEffect(() => {
    const follow = () => setSize(readSize());
    window.addEventListener("finanzarchiv:size", follow);
    return () => window.removeEventListener("finanzarchiv:size", follow);
  }, []);
  const mod = isMac ? "⌘" : "Strg";
  return (
    <Page
      id="darstellung"
      sections={{
        farbschema: (
          <Section title="Farbschema">
            <Panel>
              <Tiles
                label="Farbschema"
                value={theme}
                onChange={(value) => {
                  setTheme(value);
                  chooseTheme(value);
                }}
                options={[
                  {
                    value: "system",
                    label: "Wie das System",
                    picture: scheme(
                      <>
                        <SchemePicture of="light" />
                        <SchemePicture of="dark" rightHalf />
                      </>,
                    ),
                  },
                  { value: "light", label: "Hell", picture: scheme(<SchemePicture of="light" />) },
                  { value: "dark", label: "Dunkel", picture: scheme(<SchemePicture of="dark" />) },
                ]}
              />
            </Panel>
          </Section>
        ),
        groesse: (
          <Section
            title="Größe"
            actions={
              <span className="mr-2 flex items-center gap-1.5">
                {["+", "−", "0"].map((key) => (
                  <Kbd key={key}>{`${mod} ${key}`}</Kbd>
                ))}
              </span>
            }
          >
            <Panel>
              <Tiles
                label="Größe"
                value={size}
                onChange={(value) => {
                  setSize(value);
                  writeLayout("size", value === "mittel" ? null : value);
                  void applySize(value);
                }}
                options={[
                  { value: "klein", label: "Klein", picture: letters("13px") },
                  { value: "mittel", label: "Mittel", picture: letters("16px") },
                  { value: "gross", label: "Groß", picture: letters("20px") },
                ]}
              />
            </Panel>
          </Section>
        ),
      }}
    />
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
    <Page
      id="ueber"
      sections={{
        finanzarchiv: (
          <Section title="Finanzarchiv">
            <Panel>
              <Row name="Version">{version ?? <Pending width="w-16" />}</Row>
            </Panel>
          </Section>
        ),
        tasten: (
          <Section title="Tasten">
            <Panel>
              {Object.values(KEYS).map((entry) => (
                <KeyRow
                  key={entry.what}
                  lead={
                    <span className="inline-flex flex-wrap gap-1">
                      {keyLabel(entry, isMac)
                        .split(" ")
                        .map((key) => (
                          <Kbd key={key}>{key}</Kbd>
                        ))}
                    </span>
                  }
                  text={entry.what}
                  note={entry.where}
                />
              ))}
            </Panel>
          </Section>
        ),
        lizenzen: (
          <Section title="Lizenzen">
            <Panel>
              {licences.map((entry) => (
                <KeyRow key={entry.name} lead={<span className="truncate">{entry.name}</span>} text={entry.what} note={entry.licence} />
              ))}
            </Panel>
          </Section>
        ),
      }}
    />
  );
}
