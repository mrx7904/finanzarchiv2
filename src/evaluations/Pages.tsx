import { type CSSProperties, useEffect, useState } from "react";
import { type HintRow, type SalaryPeriodRow_Serialize as SalaryPeriodRow, commands } from "../bindings";
import { Button, Capsule, EmptyState, Failure, LoadingRows } from "../ui";
import { missingMonths, salaryMonthLabel } from "./derive";
import { type Months, periodWords } from "./period";

// The pages under "Auswertungen": "Gehalt" with every amount of the payslips per month of the chosen year or months, and
// "Spartipps" with every hint, which hangs on no period. Both say what the core found, the window derives only the
// columns and the labels.

/** Stands wherever hints are shown (FA-42, knowledge/decision-hints.md). */
export const NO_ADVICE = "Keine Finanz- oder Anlageberatung";

export function SalaryPage({ months, onOpenDocument, onBooking }: { months: Months; onOpenDocument: (document: number) => void; onBooking: (booking: number) => void }) {
  const { row, failed } = useSalary(months);
  const words = periodWords(months);
  if (failed) return <Page><Failure text={failed} /></Page>;
  if (row === undefined) return <Page><LoadingRows loading rows={6} /></Page>;
  if (row === null)
    return (
      <div className="flex flex-1 items-center justify-center">
        <EmptyState icon="document" title={`Keine Lohnabrechnung ${words.within}`} hint="Das Gehalt entsteht aus den Lohnabrechnungen." />
      </div>
    );
  // The amounts the payslips of the period print, in the core's order: a field none prints has no column.
  const columns = row.totals;
  const grid = { gridTemplateColumns: `7rem repeat(${columns.length}, minmax(6.5rem, 1fr)) minmax(9rem, 1.2fr)` };
  return (
    <Page>
      <section aria-label={`Gehalt ${words.title}`} className="overflow-x-auto rounded-panel bg-surface shadow-panel">
        {/* As wide as the panel, wider only where the least widths of the columns need it, and then the panel scrolls. At its
            widest content the table would take every column as wide as the widest "Überwiesen" asks. */}
        <div className="min-w-fit">
          <div role="row" style={grid} className="grid items-center gap-3 border-b border-line px-4 py-2 text-small font-medium text-fg-muted">
            <span>Monat</span>
            {columns.map((column) => (
              <span key={column.field} className="text-right">
                {column.label}
              </span>
            ))}
            <span className="text-right">Überwiesen</span>
          </div>
          {row.months.map((month) => (
            <SalaryMonth key={month.month} month={month} columns={columns} grid={grid} onOpenDocument={onOpenDocument} onBooking={onBooking} />
          ))}
          <div role="row" style={grid} className="grid min-h-10 items-center gap-3 border-t border-line-strong px-4 py-1 font-semibold tabular-nums">
            <span className="truncate" title={words.title}>{words.now}</span>
            {columns.map((column) => (
              <span key={column.field} className="text-right">
                {column.text}
              </span>
            ))}
            <span className="text-right text-small font-normal text-fg-muted">{row.missing > 0 ? missingMonths(row.missing) : ""}</span>
          </div>
        </div>
      </section>
      {row.withoutMonth.length > 0 && <WithoutMonth payslips={row.withoutMonth} onOpenDocument={onOpenDocument} />}
    </Page>
  );
}

/** The payslips whose month cannot be read: they count in no month, so the page names them. */
function WithoutMonth({ payslips, onOpenDocument }: { payslips: number[]; onOpenDocument: (document: number) => void }) {
  return (
    <p className="flex flex-wrap items-center gap-2 text-small text-fg-muted">
      {payslips.length === 1 ? "Eine Lohnabrechnung zählt in keinem Monat, ihr Monat ließ sich nicht lesen:" : `${payslips.length} Lohnabrechnungen zählen in keinem Monat, ihr Monat ließ sich nicht lesen:`}
      {payslips.map((payslip, at) => (
        <Button key={payslip} size="small" kind="plain" label={`Lohnabrechnung ${at + 1} öffnen`} onClick={() => onOpenDocument(payslip)}>
          Öffnen
        </Button>
      ))}
    </p>
  );
}

/** `undefined` while it loads, `null` where no payslip falls into the months. */
function useSalary({ from, to }: Months) {
  const [row, setRow] = useState<SalaryPeriodRow | null | undefined>(undefined);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setRow(undefined);
    void commands.salaryPeriod(from, to).then((result) => {
      if (!current) return;
      if (result.status === "ok") setRow(result.data);
      else setFailed(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [from, to]);
  return { row, failed };
}

type MonthProps = { month: SalaryPeriodRow["months"][number]; columns: SalaryPeriodRow["totals"]; grid: CSSProperties; onOpenDocument: (document: number) => void; onBooking: (booking: number) => void };

function SalaryMonth({ month, columns, grid, onOpenDocument, onBooking }: MonthProps) {
  const payslip = month.payslips[0];
  const booking = month.bookings.at(-1);
  return (
    <div role="row" style={grid} className="grid min-h-10 items-center gap-3 border-b border-line px-4 py-1 tabular-nums last:border-b-0">
      {payslip === undefined ? (
        <span>{salaryMonthLabel(month.month)}</span>
      ) : (
        <button type="button" onClick={() => onOpenDocument(payslip)} className="-mx-1 rounded-row px-1 py-0.5 text-left font-medium transition-quick hover:bg-hover">
          {salaryMonthLabel(month.month)}
        </button>
      )}
      {month.missing ? (
        <span style={{ gridColumn: `span ${columns.length}` }}>
          <Capsule tone="danger">fehlt</Capsule>
        </span>
      ) : (
        columns.map((column) => (
          <span key={column.field} className={column.field === "netto" ? "text-right font-medium" : "text-right"}>
            {month.amounts.find((amount) => amount.field === column.field)?.text ?? ""}
          </span>
        ))
      )}
      <span className="text-right">
        {month.paidText && booking !== undefined ? (
          <button type="button" onClick={() => onBooking(booking)} className="-mx-1 rounded-row px-1 py-0.5 text-right transition-quick hover:bg-hover">
            {/* Where the column is narrow the difference goes under the amount, and an amount never parts from its "€". */}
            <span className="whitespace-nowrap">{month.paidText}</span>
            {month.differenceText ? (
              <>
                {" "}
                <span className="whitespace-nowrap text-danger">({month.differenceText})</span>
              </>
            ) : null}
          </button>
        ) : null}
      </span>
    </div>
  );
}

export function HintsPage({ onBookings }: { onBookings: (hint: HintRow) => void }) {
  const [hints, setHints] = useState<HintRow[] | null>(null);
  const [loadFailure, setLoadFailure] = useState<string | null>(null);
  /** A hint just dismissed stays in its place with "Rückgängig" until the page is left. */
  const [hidden, setHidden] = useState<Set<string>>(new Set());
  const [dismissFailure, setDismissFailure] = useState<string | null>(null);
  useEffect(() => {
    void commands.listHints().then((result) => {
      if (result.status === "ok") setHints(result.data);
      else setLoadFailure(result.error.message);
    });
  }, []);
  const settle = (hint: HintRow, away: boolean, result: Awaited<ReturnType<typeof commands.dismissHint>>) => {
    if (result.status === "error") {
      setDismissFailure(result.error.message);
      return;
    }
    setDismissFailure(null);
    const next = new Set(hidden);
    if (away) next.add(hint.key);
    else next.delete(hint.key);
    setHidden(next);
  };
  const dismiss = async (hint: HintRow) => settle(hint, true, await commands.dismissHint(hint.key, hint.numbers));
  const undismiss = async (hint: HintRow) => settle(hint, false, await commands.undismissHint(hint.key));
  if (loadFailure) return <Page><Failure text={loadFailure} /></Page>;
  if (hints === null) return <Page><LoadingRows loading rows={4} /></Page>;
  if (hints.length === 0)
    return (
      <div className="flex flex-1 items-center justify-center">
        <EmptyState icon="scale" title="Keine Spartipps" hint={NO_ADVICE} />
      </div>
    );
  return (
    <Page>
      <p className="text-small text-fg-muted">{NO_ADVICE}</p>
      <Failure text={dismissFailure} />
      <ul aria-label="Spartipps" className="flex flex-col rounded-panel bg-surface shadow-panel">
        {hints.map((hint) => {
          const away = hidden.has(hint.key);
          return (
            <li key={hint.key} className="flex min-h-14 items-center gap-3 border-b border-line px-4 py-2.5 last:border-b-0">
              <button type="button" disabled={away || hint.bookings.length === 0} onClick={() => onBookings(hint)} className="-mx-2 flex min-w-0 flex-1 flex-col rounded-row px-2 py-1 text-left transition-quick enabled:hover:bg-hover disabled:opacity-50">
                <span className="font-medium">{hint.subject}</span>
                <span className="text-small text-fg-muted">{hint.line}</span>
              </button>
              <span className={`shrink-0 font-medium tabular-nums ${away ? "opacity-50" : ""}`}>{hint.text}</span>
              <Button size="small" kind="plain" onClick={() => void (away ? undismiss(hint) : dismiss(hint))}>
                {away ? "Rückgängig" : "Ausblenden"}
              </Button>
            </li>
          );
        })}
      </ul>
    </Page>
  );
}

function Page({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div className="mx-auto flex w-full max-w-[1120px] flex-col gap-4 px-6 pt-6 pb-10">{children}</div>
    </div>
  );
}
