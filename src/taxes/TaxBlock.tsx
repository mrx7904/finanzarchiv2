import type { ReactNode } from "react";
import type { DocumentDetail_Serialize as DocumentDetail, TaxBesideRow_Serialize as TaxBesideRow, TaxEntryRow_Serialize as TaxEntryRow, TaxSectionRow_Serialize as TaxSectionRow, TaxYearRow_Serialize as TaxYearRow } from "../bindings";
import { Button } from "../ui";

/** What every block of Steuern reads: the year, the choice and what the owner can do from a block. */
export type TaxView = {
  year: number;
  row: TaxYearRow | null;
  beside: TaxBesideRow | null;
  failure: string | null;
  /** From the step M on, and from L on. */
  wide: boolean;
  large: boolean;
  sections: TaxSectionRow[];
  section: TaxSectionRow | undefined;
  entries: TaxEntryRow[];
  entry: TaxEntryRow | undefined;
  entrySection: TaxSectionRow | undefined;
  detail: DocumentDetail | null | undefined;
  /** The month 1 to 12 chosen in "Wann bezahlt wurde", `null` for all. */
  paidMonth: number | null;
  choose: (entry: TaxEntryRow) => void;
  chooseSection: (section: TaxSectionRow) => void;
  onMonth: (month: number) => void;
  allMonths: () => void;
  openProfile: () => void;
  pick: () => void;
  change: (entry: TaxEntryRow) => void;
  reload: () => void;
  onOpenDocument: (document: number) => void;
  onOpenBooking: (booking: number) => void;
};

export function Block({ name, label, children }: { name: string; label: string; children: ReactNode }) {
  return (
    <section data-block={name} aria-label={label} className="flex min-h-0 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel">
      {children}
    </section>
  );
}

export function Heading({ title, hint }: { title: string; hint?: string }) {
  return (
    <div className="flex flex-col">
      <span className="font-semibold">{title}</span>
      {hint && <span className="text-small text-fg-muted">{hint}</span>}
    </div>
  );
}

export function assignButton(view: TaxView) {
  return (
    <Button size="small" className="self-start" onClick={view.pick}>
      Beleg zuordnen …
    </Button>
  );
}

/** Opens the document of an entry, else its booking. */
export function openEntry(view: TaxView, entry: TaxEntryRow) {
  if (entry.document !== null) view.onOpenDocument(entry.document);
  else if (entry.booking !== null) view.onOpenBooking(entry.booking);
}
