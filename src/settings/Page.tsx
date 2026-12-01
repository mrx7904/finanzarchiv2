// The frame of one page of "Einstellungen" (#49): its actions in the top bar (rule 2), its content in one column, and
// the question before something is removed, with what goes and what stays (rule 18).
// Since #114 every page stands on one grid: the head of a section, the name of a row and the text of a panel start at
// one edge 16 px into the panel, every control of a row starts at one second edge, and a page that could not load says
// so with "Erneut versuchen" where its content would stand (rules 14 to 16 of knowledge/decision-views.md).
import type { ReactNode } from "react";
import { BarActions, Button, Consequences, Dialog, EmptyState, Failure, LoadingRows, useDelayed, cn, type IconName } from "../ui";

export function Page({ actions, children, wide = false }: { actions?: ReactNode; children: ReactNode; wide?: boolean }) {
  return (
    <>
      {actions && <BarActions>{actions}</BarActions>}
      <div className={cn("@container flex w-full flex-col gap-6", wide ? "max-w-5xl" : "max-w-2xl")}>{children}</div>
    </>
  );
}

/** A panel of a page: rows of what is set up, with a hairline between them. */
export function Panel({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn("flex flex-col rounded-panel bg-surface px-4 py-1 shadow-panel", className)}>{children}</div>;
}

/** A part of a page under its name, the name on the edge of the text in the panel, the actions of the part at its right. */
export function Section({ title, actions, children }: { title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex flex-col gap-2">
      <div className="flex min-h-6 flex-wrap items-center justify-between gap-x-3 gap-y-1 px-4">
        <h2 className="text-small font-medium text-fg-muted">{title}</h2>
        {actions && <span className="-mr-2 flex flex-wrap gap-1">{actions}</span>}
      </div>
      {children}
    </section>
  );
}

/**
 * One setting or one value: its name at the left, the value or the control on the second edge, and what it does in a
 * short line under the control. A text that is cut shows in full on hover. Where the page is narrow, the name stands
 * above the value.
 */
export function Row({ name, help, children, className }: { name: ReactNode; help?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <div className={cn("grid items-start gap-x-4 border-b border-line py-1.5 last:border-b-0 @md:grid-cols-[11rem_minmax(0,1fr)]", className)}>
      {/* The name and the first line of the value share the height of a control, so a name stands level with its field. */}
      <span className="flex min-h-6 min-w-0 items-center text-small text-fg-muted @md:min-h-(--control-height)">{name}</span>
      <span className="flex min-w-0 flex-col gap-0.5">
        {typeof children === "string" ? (
          <span className="flex min-h-(--control-height) min-w-0 items-center">
            <span title={children} className="truncate">
              {children}
            </span>
          </span>
        ) : (
          <span className="flex min-h-(--control-height) min-w-0 flex-wrap items-center gap-x-3 gap-y-1">{children}</span>
        )}
        {help && <span className="pb-1 text-small text-fg-muted">{help}</span>}
      </span>
    </div>
  );
}

/** The place of a value while it loads: nothing for 200 ms, then a gray bar (rule 15). */
export function Pending({ width = "w-28" }: { width?: string }) {
  const shown = useDelayed(true);
  return <span role="status" aria-label="Wird geladen" className={cn("block h-2.5 rounded-full", width, shown ? "bg-line" : "bg-transparent")} />;
}

/** A panel of gray rows while a list of a page loads. */
export function LoadingPanel({ rows = 3 }: { rows?: number }) {
  return (
    <Panel className="px-2">
      <LoadingRows loading rows={rows} />
    </Panel>
  );
}

/** What could not be loaded, where it would stand, with the way to try again (rule 16). */
export function LoadFailure({ text, onRetry }: { text: string; onRetry: () => void }) {
  return (
    <Panel>
      <div className="flex min-h-11 flex-wrap items-center justify-between gap-x-3 gap-y-1 py-2">
        <Failure text={text} />
        <Button size="small" onClick={onRetry}>
          Erneut versuchen
        </Button>
      </div>
    </Panel>
  );
}

/** A list of a page that has nothing yet: one sentence, what to do, and at most two actions (rule 14). */
export function EmptyPanel({ icon, title, hint, actions }: { icon: IconName; title: string; hint: string; actions?: ReactNode }) {
  return (
    <Panel>
      <EmptyState icon={icon} title={title} hint={hint} actions={actions} className="py-8" />
    </Panel>
  );
}

type ConfirmRemoveProps = {
  open: boolean;
  title: string;
  goes: string[];
  stays: string[];
  onCancel: () => void;
  onRemove: () => void;
};

export function ConfirmRemove({ open, title, goes, stays, onCancel, onRemove }: ConfirmRemoveProps) {
  return (
    <Dialog
      open={open}
      onClose={onCancel}
      size="narrow"
      title={title}
      actions={
        <>
          <Button onClick={onCancel}>Abbrechen</Button>
          <Button kind="danger" icon="trash" onClick={onRemove}>
            Entfernen
          </Button>
        </>
      }
    >
      <Consequences goes={goes} stays={stays} />
    </Dialog>
  );
}
