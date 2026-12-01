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
  const label = (
    <>
      <span className="w-24 shrink-0 text-small text-fg-muted">{name}</span>
      <span className={cn("min-w-0 flex-1 truncate text-fg", amount && "text-right font-medium tabular-nums")}>{value}</span>
    </>
  );
  return (
    <div className="flex min-h-9 items-center gap-3 border-b border-line py-1.5 last:border-b-0">
      {onSelect ? (
        <button type="button" onClick={onSelect} title="Auf der Seite zeigen" className="-mx-1 flex min-w-0 flex-1 items-center gap-3 rounded-row px-1 text-left transition-quick hover:bg-hover">
          {label}
        </button>
      ) : (
        label
      )}
      {shown && (
        <span className={cn("inline-flex shrink-0 items-center gap-1.5 text-small whitespace-nowrap text-fg-muted", !by && "w-24")}>
          <span aria-hidden className={cn("size-2 shrink-0 rounded-full", shown.dot)} />
          {shown.word}
          {by && <span>· {by}</span>}
        </span>
      )}
      {actions && <span className="flex shrink-0 gap-1">{actions}</span>}
    </div>
  );
}
