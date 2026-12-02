// The frame of one page of "Einstellungen" (#49, #114) and, since #165, the pieces of its plain look (the owner on
// 2026-12-02, knowledge/decision-views.md "Einstellungen in four steps (#164)"): a page is sections, each a panel of
// rows, a row a short name at the left and its control at the right. A state that is fine is a gray word, a problem is
// the danger dot with one neutral line and its fix at the top of the page, a word that needs more stands behind an
// "i". The step of the view decides how many columns of sections stand side by side (`steps.ts`), it adds no data.
// The "i" with its tip and the line of a problem are drawn for this app after the drafts `Einst13` to `Einst5K`.
import { Fragment, type ReactNode } from "react";
import { BarActions, Button, Consequences, Dialog, EmptyState, Failure, Icon, LoadingRows, useDelayed, useViewStep, cn, type IconName, type Step } from "../ui";
import { frameOf, listFrame, sectionColumns, type ListPage as ListPageId, type RowState, type SectionOf, type SectionPage } from "./steps";

type PageProps<P extends SectionPage> = {
  id: P;
  /** The actions of the page, drawn into the top bar (rule 2). */
  actions?: ReactNode;
  /** The one line of a problem with its fix, over all columns. */
  problem?: ReactNode;
  /** The sections by their name. One that is missing leaves its place to the next. */
  sections: { [S in SectionOf<P>]?: ReactNode };
  /** Dialogs of the page. */
  children?: ReactNode;
  /** The step, where the page does not stand in the frame of the window (a test). */
  step?: Step;
};

/** A page of sections: one column at S, two from M on and three at XL, each as wide as its step gives it. */
export function Page<P extends SectionPage>({ id, actions, problem, sections, children, step: given }: PageProps<P>) {
  const measured = useViewStep();
  const step = given ?? measured;
  const frame = frameOf(step);
  const shown = sections as unknown as Record<string, ReactNode>;
  const columns = (sectionColumns(id, step) as string[][]).map((keys) => keys.filter((key) => shown[key] !== undefined && shown[key] !== null && shown[key] !== false)).filter((keys) => keys.length > 0);
  return (
    <>
      {actions && <BarActions>{actions}</BarActions>}
      <div
        data-page={id}
        className="grid w-full shrink-0 items-start"
        style={{ gridTemplateColumns: `repeat(${Math.max(1, columns.length)}, minmax(0, ${frame.column}px))`, columnGap: frame.columnGap, rowGap: frame.sectionGap }}
      >
        {problem && <div className="col-span-full min-w-0">{problem}</div>}
        {columns.map((keys, at) => (
          <div key={keys[0]} data-settings-column={at + 1} className="flex min-w-0 flex-col" style={{ gap: frame.sectionGap }}>
            {keys.map((key) => (
              <Fragment key={key}>{shown[key]}</Fragment>
            ))}
          </div>
        ))}
      </div>
      {children}
    </>
  );
}

type ListPageProps = {
  id: ListPageId;
  actions?: ReactNode;
  /** The list, a panel that reaches the lower edge. */
  list: ReactNode;
  /** The editor of the chosen entry. */
  editor: ReactNode;
  /** What stands in a third column from L on, under the editor below it. */
  third?: ReactNode;
  children?: ReactNode;
  step?: Step;
};

/** A list with the editor of the chosen entry beside it (Kategorien, Partner). Each column scrolls by itself. */
export function ListPage({ id, actions, list, editor, third, children, step: given }: ListPageProps) {
  const measured = useViewStep();
  const step = given ?? measured;
  const frame = frameOf(step);
  const widths = listFrame(id, step);
  const apart = third !== undefined && third !== null && widths.third !== null;
  // The list gives way first where the page is narrow, down to 200 px, so the editor keeps its fields.
  const tracks = [`minmax(200px, min(${widths.list}px, 40%))`, `minmax(0, ${widths.editor}px)`, ...(apart ? [`minmax(0, ${widths.third}px)`] : [])];
  return (
    <>
      {actions && <BarActions>{actions}</BarActions>}
      <div data-page={id} className="grid min-h-0 w-full flex-1 grid-rows-[minmax(0,1fr)]" style={{ gridTemplateColumns: tracks.join(" "), columnGap: frame.columnGap, ["--row-height" as string]: `${widths.row}px` }}>
        <div data-settings-column={1} className="flex min-h-0 min-w-0 flex-col">
          {list}
        </div>
        <div data-settings-column={2} className="-m-px flex min-h-0 min-w-0 flex-col overflow-y-auto p-px" style={{ gap: frame.sectionGap }}>
          {editor}
          {!apart && third}
        </div>
        {apart && (
          <div data-settings-column={3} className="-m-px flex min-h-0 min-w-0 flex-col overflow-y-auto p-px" style={{ gap: frame.sectionGap }}>
            {third}
          </div>
        )}
      </div>
      {children}
    </>
  );
}

/** The panel of a list: its head, then its rows, which scroll inside it while the panel reaches the lower edge. */
export function ListPanel({ label, head, children }: { label: string; head?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={label} className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-panel bg-surface shadow-panel">
      {head && <div className="shrink-0 px-3 pt-3 pb-1.5">{head}</div>}
      <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
    </section>
  );
}

/** A panel of a page: rows of what is set up, with a hairline between them. */
export function Panel({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn("flex min-w-0 flex-col rounded-panel bg-surface px-4 shadow-panel", className)}>{children}</div>;
}

/** A part of a page under its name, the name on the edge of the text in the panel, the actions of the part at its right. */
export function Section({ title, actions, children }: { title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} data-section className="flex min-w-0 flex-col gap-2">
      <div className="flex min-h-6 flex-wrap items-center justify-between gap-x-3 gap-y-1 px-4">
        <h2 className="text-small font-medium text-fg-muted">{title}</h2>
        {actions && <span className="-mr-2 flex flex-wrap items-center gap-1">{actions}</span>}
      </div>
      {children}
    </section>
  );
}

const rowHeight = (dense: boolean) => (dense ? "calc(var(--settings-row, 46px) - 10px)" : "var(--settings-row, 46px)");

type RowProps = {
  /** The short name of the setting. */
  name: ReactNode;
  /** A small icon before the name, such as the folder of a watched folder. */
  icon?: IconName;
  /** A quiet mark after the name, such as "Eingang". */
  tag?: string;
  /** What a word alone does not say, behind an "i". */
  info?: string;
  /** A row of a long list of values, 10 px lower. */
  dense?: boolean;
  /** The control or the value. A text is gray and cut with its whole text on hover. */
  children: ReactNode;
};

/**
 * One setting: its name at the left, its control or value at the right edge. Where the page is too narrow for both,
 * the control stands under the name, so nothing runs out sideways.
 */
export function Row({ name, icon, tag, info, dense = false, children }: RowProps) {
  return (
    <div data-row className="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1 border-b border-line py-1.5 last:border-b-0" style={{ minHeight: rowHeight(dense) }}>
      <span className="flex min-w-0 flex-1 basis-32 items-center gap-2">
        {icon && <Icon name={icon} size={16} className="text-fg-muted" />}
        <span title={typeof name === "string" ? name : undefined} className="min-w-0 truncate">
          {name}
        </span>
        {tag && <Tag>{tag}</Tag>}
        {info && <Info text={info} />}
      </span>
      <span className="flex max-w-full min-w-0 items-center justify-end gap-2.5">
        {typeof children === "string" ? (
          <span title={children} className="min-w-0 truncate text-fg-muted">
            {children}
          </span>
        ) : (
          children
        )}
      </span>
    </div>
  );
}

/** A row of three texts on fixed edges, such as a key, what it does and where: the first 170 px wide, the last quiet. */
export function KeyRow({ lead, text, note }: { lead: ReactNode; text: string; note: string }) {
  return (
    <div data-row className="flex min-w-0 items-center gap-4 border-b border-line py-1.5 last:border-b-0" style={{ minHeight: rowHeight(true) }}>
      <span className="flex w-[170px] max-w-[40%] shrink-0 items-center">{lead}</span>
      <span title={text} className="min-w-0 flex-1 truncate">
        {text}
      </span>
      <span title={note} className="max-w-[40%] shrink-0 truncate text-small text-fg-muted">
        {note}
      </span>
    </div>
  );
}

/** A quiet mark beside a name. */
export function Tag({ children }: { children: ReactNode }) {
  return <span className="shrink-0 rounded-full px-2 text-small whitespace-nowrap text-fg-muted shadow-[inset_0_0_0_1px_var(--line-strong)]">{children}</span>;
}

/**
 * The "i" beside a name: what the word alone does not say, shown on hover and on keyboard focus. It stands only
 * where a word is not enough (rule 5), never as a sentence of help on the page.
 */
export function Info({ text }: { text: string }) {
  return (
    <span className="group/info relative inline-flex shrink-0">
      <span
        tabIndex={0}
        role="img"
        aria-label={text}
        className="flex size-3.5 cursor-default items-center justify-center rounded-full text-[10px] leading-none font-semibold text-fg-muted shadow-[inset_0_0_0_1px_var(--line-strong)] outline-offset-2 transition-quick select-none hover:text-fg"
      >
        i
      </span>
      {/* Not in the layout until it shows, so a tip at the last row adds no room to scroll. */}
      <span aria-hidden className="pointer-events-none absolute top-5 -left-2.5 z-20 hidden w-64 rounded-control bg-raised px-2.5 py-2 text-small font-normal whitespace-normal text-fg shadow-raised group-focus-within/info:block group-hover/info:block">
        {text}
      </span>
    </span>
  );
}

/** The state of a setting in its row: a gray word, and the danger dot before it where something is wrong. */
export function StateWord({ state }: { state: RowState }) {
  return (
    <span data-problem={state.problem ? "" : undefined} title={state.why} className="inline-flex min-w-0 shrink-0 items-center gap-1.5 text-small whitespace-nowrap text-fg-muted">
      {state.problem && <span aria-hidden className="size-[7px] shrink-0 rounded-full bg-danger" />}
      <span className="truncate">{state.word}</span>
    </span>
  );
}

/** The one line at the top of a page with a problem: what is wrong, neutral, and the button that fixes it. */
export function ProblemLine({ text, action }: { text: string; action?: ReactNode }) {
  return (
    <div role="status" data-problem-line className="flex min-h-13 min-w-0 flex-wrap items-center gap-x-3 gap-y-1 rounded-panel bg-surface py-2 pr-3 pl-4 text-fg-muted shadow-panel">
      {/* The reason of the core may name a way through the settings of the system, so it wraps and is never cut. */}
      <span className="min-w-0 flex-1 basis-40">{text}</span>
      {action}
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
      <LoadingRows loading rows={rows} density="dense" />
    </Panel>
  );
}

/** What could not be loaded, where it would stand, with the way to try again (rule 16). */
export function LoadFailure({ text, onRetry }: { text: string; onRetry: () => void }) {
  return (
    <Panel>
      <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 py-2" style={{ minHeight: rowHeight(false) }}>
        <Failure text={text} />
        <Button size="small" onClick={onRetry}>
          Erneut versuchen
        </Button>
      </div>
    </Panel>
  );
}

/** A list of a page that has nothing yet: its icon, its title and the button that does the first step, no sentence (#164). */
export function EmptyPanel({ icon, title, actions }: { icon: IconName; title: string; actions?: ReactNode }) {
  return (
    <Panel>
      <EmptyState icon={icon} title={title} actions={actions} className="py-9" />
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
