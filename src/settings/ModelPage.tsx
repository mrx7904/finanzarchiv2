import { useEffect, useState } from "react";
import { type ModelRow, type ModelStatus, commands } from "../bindings";
import { Button, ChooseField, Failure, Segmented, Switch } from "../ui";
import { LoadFailure, Page, Panel, Pending, ProblemLine, Row, Section, StateWord } from "./Page";
import { type SetupStep, chatOptions, modelLabel, setupSteps } from "./model";
import { type RowState, modelState } from "./steps";

type Answer = { status: "ok" } | { status: "error"; error: { message: string } };

export function ModelPage({ onMissing }: { onMissing: (missing: boolean) => void }) {
  const { status, models, busy, unread, readStatus } = useModelStatus(onMissing);
  /** A change the core refused, under the rows where the owner acted. */
  const [failure, setFailure] = useState<string | null>(null);
  /** One line after a change: which model reads from now on, or when the workers count. */
  const [told, setTold] = useState<string | null>(null);
  const act = async (call: Promise<Answer>, said: string | null) => {
    const result = await call;
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    setFailure(null);
    setTold(said);
    await readStatus();
  };
  const choose = (name: string) => act(commands.chooseModel(name), `Ab dem nächsten Dokument liest ${name}`);
  const chooseChat = (name: string) => act(commands.chooseChatModel(name), name ? `Ab der nächsten Frage antwortet ${name}` : "Der Chat fragt wieder das Modell zum Lesen");
  const withoutModel = (on: boolean) => act(commands.setWithoutModel(on), on ? "Wartende Dokumente gehen ohne Modell weiter" : null);
  const workers = (count: number) => act(commands.setWorkers(count), "Die Arbeiter zählen ab dem nächsten Start");
  const recheck = () => {
    // failure: the command has no failure of its own; the status read next shows what stands.
    void commands.recheckModel().then(readStatus);
  };
  const state = status ? modelState(status) : null;
  return (
    <Page
      id="modell"
      actions={
        <Button kind="primary" icon="refresh" busy={busy} onClick={recheck}>
          Erneut prüfen
        </Button>
      }
      problem={state?.problem ? problemLine(state, busy, recheck) : undefined}
      sections={{
        modell: unread && !status ? <LoadFailure text={unread} onRetry={recheck} /> : modelSection({ status, models, state, choose, chooseChat }),
        lesen: status ? readingSection({ status, told, failure, withoutModel, workers }) : undefined,
        einrichten: setupSection(status ? setupSteps(status) : []),
      }}
    />
  );
}

/** The status of the model and the models Ollama holds, read when the page opens and after every change. */
function useModelStatus(onMissing: (missing: boolean) => void) {
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [models, setModels] = useState<ModelRow[]>([]);
  const [busy, setBusy] = useState(false);
  /** The status could not be read: the page says so where its rows would stand. */
  const [unread, setUnread] = useState<string | null>(null);
  const readStatus = async () => {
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
    void readStatus();
  }, []);
  return { status, models, busy, unread, readStatus };
}

/** The models to choose from, the chosen one first as missing where Ollama does not hold it. */
function modelRows(status: ModelStatus | null, models: ModelRow[]): ModelRow[] {
  return models.some((one) => one.name === status?.name) || !status ? models : [{ name: status.name, size: "fehlt", default: status.name === status.defaultName }, ...models];
}

function problemLine(state: RowState, busy: boolean, recheck: () => void) {
  return (
    <ProblemLine
      text={state.why ?? state.word}
      action={
        <Button size="small" busy={busy} onClick={recheck}>
          Erneut prüfen
        </Button>
      }
    />
  );
}

type ModelSectionProps = { status: ModelStatus | null; models: ModelRow[]; state: RowState | null; choose: (name: string) => Promise<void>; chooseChat: (name: string) => Promise<void> };

function modelSection({ status, models, state, choose, chooseChat }: ModelSectionProps) {
  const rows = modelRows(status, models);
  return (
    <Section title="Lokales Modell">
      <Panel>
        <Row name="Modell">
          {status && rows.length > 0 ? (
            <ChooseField label="Modell" hideLabel value={status.name} onChange={(name) => void choose(name)} options={rows.map((one) => ({ value: one.name, label: modelLabel(one) }))} className="w-85 max-w-full" />
          ) : status ? (
            status.name
          ) : (
            <Pending width="w-48" />
          )}
        </Row>
        <Row name="Chat" info="Beantwortet die Fragen im Chat. Solange das Archiv gerade liest, antwortet das Modell zum Lesen">
          {status && models.length > 0 ? (
            <ChooseField label="Modell des Chats" hideLabel value={status.chatOwn ? status.chatName : ""} onChange={(name) => void chooseChat(name)} options={chatOptions(status, models)} className="w-85 max-w-full" />
          ) : status ? (
            status.chatName
          ) : (
            <Pending width="w-48" />
          )}
        </Row>
        <Row name="Adresse">{status ? status.address : <Pending width="w-40" />}</Row>
        <Row name="Zustand">{state ? <StateWord state={state} /> : <Pending width="w-16" />}</Row>
      </Panel>
    </Section>
  );
}

function readingSection({ status, told, failure, withoutModel, workers }: { status: ModelStatus; told: string | null; failure: string | null; withoutModel: (on: boolean) => Promise<void>; workers: (count: number) => Promise<void> }) {
  return (
    <Section title="Lesen">
      <Panel>
        <Row name="Ohne Modell lesen" info="Fehlende Werte werden zu Fragen in Prüfen. Sonst wartet ein Dokument, bis das Modell bereit ist">
          <Switch label="Ohne Modell lesen" hideLabel checked={status.withoutModel} onChange={(on) => void withoutModel(on)} />
        </Row>
        <Row name="Arbeiter" info={`So viele Dokumente liest das Archiv zugleich, ab dem nächsten Start. Standard ${status.defaultWorkers}`}>
          <Segmented label="Arbeiter" value={String(status.workers)} onChange={(value) => void workers(Number(value))} options={Array.from({ length: status.mostWorkers }, (_, at) => ({ value: String(at + 1), label: String(at + 1) }))} />
        </Row>
      </Panel>
      {told && <p className="px-4 text-small text-fg-muted">{told}</p>}
      <Failure text={failure} className="px-4" />
    </Section>
  );
}

function setupSection(steps: SetupStep[]) {
  return steps.length > 0 ? (
    <Section title="Einrichten">
      <Panel>
        <ol className="flex flex-col">
          {steps.map((setupStep, at) => (
            <li key={setupStep.text} className="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1 border-b border-line py-2 last:border-b-0">
              <span className="w-4 shrink-0 text-small text-fg-muted tabular-nums">{at + 1}</span>
              <span className="min-w-0 flex-1">{setupStep.text}</span>
              {setupStep.command && (
                <span className="flex min-w-0 items-center gap-1">
                  <code title={setupStep.command} className="min-w-0 truncate rounded-control bg-field px-2 py-1 text-small">
                    {setupStep.command}
                  </code>
                  {/* A clipboard the system refuses copies nothing, and the command still stands to be read. */}
                  <Button size="small" kind="plain" onClick={() => void navigator.clipboard.writeText(setupStep.command ?? "")}>
                    Kopieren
                  </Button>
                </span>
              )}
            </li>
          ))}
        </ol>
      </Panel>
    </Section>
  ) : undefined;
}
