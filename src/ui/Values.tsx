// A row of a read value beside the page of a document (#45): its name, the value, and where it stands as a dot and
// a word: read from the page, checked by the archive, or given by the sender in its e-invoice. Drawn for this app
// after the rows of `List`, the dot in the colors of the states (rule 11 of knowledge/decision-views.md).
import type { ReactNode } from "react";
import { cn } from "./motion";

export type ValueSource = "read" | "checked" | "sender" | "owner";

const sources: Record<ValueSource, { word: string; dot: string }> = {
  read: { word: "gelesen", dot: "bg-fg-muted" },
  checked: { word: "stimmt", dot: "bg-ok" },
  sender: { word: "vom Absender", dot: "bg-ok" },
  owner: { word: "von dir", dot: "bg-fg-muted" },
};

type ValueRowProps = {
  name: string;
  value: ReactNode;
  source?: ValueSource;
  /** Amounts stand right-aligned in tabular digits (rule 13). */
  amount?: boolean;
  /** What the owner can do with the value, such as "Ändern" (#61), at the end of the row. */
  actions?: ReactNode;
  /** Who read it and on which page, from M on beside the word (#88): "Code, S. 1". */
  by?: string;
  /** Turns the page to the value and marks its place (#88), where the archive stored one. */
  onSelect?: () => void;
};

export function ValueRow({ name, value, source, amount = false, actions, by, onSelect }: ValueRowProps) {
  const shown = source ? sources[source] : undefined;
  // The value has the whole width beside its name and wraps, never cut (#94): where it stands and what the owner can
  // do with it follow on a line of their own under the value.
  const label = (
    <>
      <span className="w-24 shrink-0 text-small text-fg-muted">{name}</span>
      <span data-read-value className={cn("min-w-0 flex-1 break-words text-fg", amount && "text-right font-medium tabular-nums")}>
        {value}
      </span>
    </>
  );
  return (
    <div className="flex flex-col gap-1 border-b border-line py-2 last:border-b-0">
      {onSelect ? (
        <button type="button" onClick={onSelect} title="Auf der Seite zeigen" className="-mx-1 flex min-w-0 items-baseline gap-3 rounded-row px-1 text-left transition-quick hover:bg-hover">
          {label}
        </button>
      ) : (
        <div className="flex min-w-0 items-baseline gap-3">{label}</div>
      )}
      {(shown || actions) && (
        <div className="flex min-h-7 flex-wrap items-center gap-x-3 gap-y-1 pl-27">
          {shown && (
            <span data-mark className="inline-flex flex-1 items-center gap-1.5 text-small whitespace-nowrap text-fg-muted">
              <span aria-hidden className={cn("size-2 shrink-0 rounded-full", shown.dot)} />
              {shown.word}
              {by && <span>· {by}</span>}
            </span>
          )}
          {actions && <span className="ml-auto flex shrink-0 gap-1">{actions}</span>}
        </div>
      )}
    </div>
  );
}
