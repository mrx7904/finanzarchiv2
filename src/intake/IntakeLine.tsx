// The intake seen from every view: one quiet line at the foot of the sidebar, shown only while something is read,
// paused or refused. A native popover, as the menu is: it lies in the top layer and closes on Escape and on a click
// beside it.
import { useCallback, useEffect, useId, useState } from "react";
import { type IntakeOverview_Serialize as IntakeOverview, commands } from "../bindings";
import { Button, Failure, Spinner, cn } from "../ui";
import { footLine, stageLabel } from "./describe";
import { useIntakeChanged } from "./useIntakeChanged";

export function IntakeLine({ rail = false, onModel }: { rail?: boolean; /** Einstellungen › Modell. */ onModel?: () => void }) {
  const id = useId();
  const { overview, failure, reload, act } = useOverview();
  const line = overview ? footLine(overview) : null;
  if (!overview || !line) return null;
  return (
    <>
      <FootButton id={id} rail={rail} line={line} overview={overview} />
      <div id={id} popover="auto" className="fa-menu fixed inset-auto bottom-14 left-3 m-0 w-[380px] rounded-dialog bg-raised text-fg shadow-raised">
        <div className="flex flex-col">
          <PauseHead paused={overview.paused} reload={reload} />
          <Failure text={failure} className="px-4 pb-2" />
          {overview.running.length > 0 && <RunningJobs overview={overview} />}
          {overview.waitingForModel > 0 && <ModelNote overview={overview} onModel={onModel} />}
          {overview.failed.length > 0 && <RefusedFiles overview={overview} onDismiss={() => void act(() => commands.dismissFailed())} />}
        </div>
      </div>
    </>
  );
}

function useOverview() {
  const [overview, setOverview] = useState<IntakeOverview | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const reload = useCallback(async () => {
    const result = await commands.intakeOverview();
    if (result.status === "ok") setOverview(result.data);
    // The line keeps what it showed, the open panel says what failed.
    setFailure(result.status === "error" ? result.error.message : null);
  }, []);
  const act = async (call: () => Promise<{ status: "ok" } | { status: "error"; error: { message: string } }>) => {
    const result = await call();
    if (result.status === "error") setFailure(result.error.message);
    else await reload();
  };
  useEffect(() => {
    void reload();
  }, [reload]);
  useIntakeChanged(() => void reload());
  return { overview, failure, reload, act };
}

function FootButton({ id, rail, line, overview }: { id: string; rail: boolean; line: string; overview: IntakeOverview }) {
  // A job that waits for the model is not being read: no turning sign for it.
  const reading = overview.open - overview.waitingForModel > 0 && !overview.paused;
  return (
    <button
      type="button"
      popoverTarget={id}
      aria-label={rail ? `Eingang, ${line}` : undefined}
      title={rail ? `Eingang, ${line}` : undefined}
      className={cn("flex h-8 items-center gap-2.5 rounded-row text-left text-fg-muted transition-quick hover:bg-hover hover:text-fg", rail ? "w-8 justify-center" : "w-full px-2")}
    >
      {reading ? (
        <Spinner size={16} />
      ) : (
        <span className="flex w-4 justify-center">
          <span className={cn("size-2 rounded-full", overview.failed.length > 0 && !overview.paused ? "bg-danger" : "bg-fg-muted")} />
        </span>
      )}
      {!rail && <span className="flex-1 truncate">{line}</span>}
    </button>
  );
}

function PauseHead({ paused, reload }: { paused: boolean; reload: () => Promise<void> }) {
  return (
    <div className="flex items-center justify-between px-4 pt-3.5 pb-2">
      <span className="text-heading font-semibold">Eingang</span>
      <Button size="small" onClick={() => {
          // failure: the command only sets a flag and has no failure, the reload shows the new state.
          void commands.setIntakePaused(!paused).then(reload);
        }}
      >
        {paused ? "Fortsetzen" : "Pausieren"}
      </Button>
    </div>
  );
}

function RunningJobs({ overview }: { overview: IntakeOverview }) {
  return (
    <ul className="flex max-h-72 flex-col overflow-y-auto px-4 pb-2">
      {overview.running.map((job) => (
        <li key={job.id} className="flex h-9 items-center gap-2.5">
          {job.stage === "queued" || job.stage === "model" || overview.paused ? (
            <span className="flex w-3.5 shrink-0 justify-center">
              <span className="size-1.5 rounded-full bg-fg-muted" />
            </span>
          ) : (
            <Spinner />
          )}
          <span className="min-w-0 flex-1 truncate">{job.name}</span>
          <span className="max-w-48 shrink-0 truncate text-small text-fg-muted" title={job.stage === "model" ? (job.error ?? undefined) : undefined}>
            {overview.paused ? "angehalten" : stageLabel(job.stage)}
          </span>
        </li>
      ))}
    </ul>
  );
}

function ModelNote({ overview, onModel }: { overview: IntakeOverview; onModel?: () => void }) {
  return (
    <div className="flex flex-col gap-1 border-t border-line px-4 py-3">
      <span className="text-small text-fg-muted">{overview.running.find((job) => job.stage === "model")?.error ?? "Das Modell antwortet nicht"}</span>
      {onModel && (
        <div>
          <Button size="small" kind="plain" className="-ml-2" onClick={onModel}>
            Modell ansehen
          </Button>
        </div>
      )}
    </div>
  );
}

function RefusedFiles({ overview, onDismiss }: { overview: IntakeOverview; onDismiss: () => void }) {
  return (
    <div className="flex flex-col gap-1 border-t border-line px-4 py-3">
      <span className="text-small font-medium text-fg-muted">Nicht angenommen</span>
      <ul className="flex max-h-48 flex-col gap-1 overflow-y-auto">
        {overview.failed.map((job) => (
          <li key={job.id} className="flex items-center gap-2.5">
            <span className="flex w-3.5 shrink-0 justify-center">
              <span className="size-2 rounded-full bg-danger" />
            </span>
            <span className="min-w-0 flex-1 truncate">{job.name}</span>
            <span className="max-w-48 shrink-0 truncate text-small text-fg-muted" title={job.error ?? undefined}>
              {job.error}
            </span>
          </li>
        ))}
      </ul>
      <div>
        <Button size="small" kind="plain" className="-ml-2" onClick={onDismiss}>
          Ausblenden
        </Button>
      </div>
    </div>
  );
}
