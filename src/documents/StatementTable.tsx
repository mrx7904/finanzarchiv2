import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { type StatementTable as Table, commands } from "../bindings";
import { Button, Icon, LoadingRows, cn } from "../ui";
import { tableHead, tableRow } from "./csvTable";

// A statement exported as CSV in place of the page a PDF shows: the account, the period and the balance at its end as
// a head, then the bookings as the export lists them, newest first. The core reads the stored lines with the parser of
// the intake (`statement_table`), the window only sets them. The rows scroll inside the room the page had. Narrow, as
// in the detail of a booking, the day stands above the name and the balance under the amount.

/** From 28rem on the day stands in a column of its own, from 36rem on the balance too. */
const COLUMNS = "grid-cols-[minmax(0,1fr)_auto] @md:grid-cols-[5.5rem_minmax(0,1fr)_7.5rem] @xl:grid-cols-[5.5rem_minmax(0,1fr)_7.5rem_7.5rem]";

/** A row the archive read as a booking opens it; `marked` is the booking the detail shows, its row tinted and in view. */
export function StatementTable({ document, marked = null, onBooking, className }: { document: number; marked?: number | null; onBooking?: (booking: number) => void; className?: string }) {
  const [attempt, setAttempt] = useState(0);
  const { table, failure } = useTable(document, attempt);
  const rowsBox = useRef<HTMLDivElement>(null);
  // The booking of the detail stands in the middle of the rows, without moving the column around them.
  useLayoutEffect(() => {
    const box = rowsBox.current;
    const row = box?.querySelector<HTMLElement>("[data-marked]");
    if (!box || !row) return;
    box.scrollTop = row.offsetTop - box.clientHeight / 2 + row.offsetHeight / 2;
  }, [table, marked]);
  if (failure !== null)
    return (
      <div className="flex flex-col items-center gap-3 self-center px-2 py-8 text-center">
        <p className="text-small text-fg-muted">{failure}</p>
        <Button size="small" onClick={() => setAttempt((at) => at + 1)}>
          Erneut versuchen
        </Button>
      </div>
    );
  if (table === null)
    return (
      <div className={cn("w-full self-stretch", className)}>
        <LoadingRows loading rows={6} density="dense" label="Kontoauszug wird geladen" />
      </div>
    );
  const head = tableHead(table);
  return (
    <div data-statement-table className={cn("@container flex min-h-0 w-full max-w-(--row-most) flex-1 flex-col self-stretch", className)}>
      <TableTitle head={head} />
      <div ref={rowsBox} role="table" aria-label={`Buchungen von ${head.title}`} className="relative min-h-0 flex-1 overflow-y-auto p-1">
        <HeaderRow />
        {table.rows.map((row) => (
          <BookingRow key={row.line} row={row} marked={marked} onBooking={onBooking} />
        ))}
      </div>
    </div>
  );
}

function useTable(document: number, attempt: number) {
  const [table, setTable] = useState<Table | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setTable(null);
    setFailure(null);
    void commands.statementTable(document).then((result) => {
      if (!current) return;
      if (result.status === "ok") setTable(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [document, attempt]);
  return { table, failure };
}

function TableTitle({ head }: { head: ReturnType<typeof tableHead> }) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-x-6 gap-y-1 border-b border-line px-2.5 pb-3">
      <div className="flex min-w-0 items-start gap-2.5">
        <span className="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-control bg-canvas text-fg-muted">
          <Icon name="table" />
        </span>
        <div className="flex min-w-0 flex-col">
          <span className="truncate font-medium text-fg">{head.title}</span>
          <span className="text-small text-fg-muted tabular-nums">{head.account}</span>
        </div>
      </div>
      <div className="flex flex-col text-small text-fg-muted tabular-nums @md:items-end">
        <span>
          {head.period} · {head.count}
        </span>
        <span className="font-medium text-fg">{head.closing}</span>
      </div>
    </div>
  );
}

function HeaderRow() {
  return (
    <div role="row" className={`sticky top-0 z-10 grid gap-3 bg-surface/95 px-2.5 pt-1 pb-1.5 text-small text-fg-muted backdrop-blur-sm ${COLUMNS}`}>
      <span role="columnheader" className="hidden @md:block">
        Buchungstag
      </span>
      <span role="columnheader">Auftraggeber/Empfänger</span>
      <span role="columnheader" className="text-right">
        Betrag
      </span>
      <span role="columnheader" className="hidden text-right @xl:block">
        Saldo
      </span>
    </div>
  );
}

function BookingRow({ row, marked, onBooking }: { row: Table["rows"][number]; marked: number | null; onBooking?: (booking: number) => void }) {
  const text = tableRow(row);
  const booking = row.booking ?? null;
  const opens = booking !== null && onBooking !== undefined;
  const isMarked = booking !== null && booking === marked;
  return (
    <div
      role="row"
      data-marked={isMarked || undefined}
      tabIndex={opens ? 0 : undefined}
      title={opens ? "Buchung öffnen" : undefined}
      onClick={opens ? () => onBooking(booking) : undefined}
      onKeyDown={
        opens
          ? (event) => {
              if (event.key !== "Enter") return;
              event.preventDefault();
              onBooking(booking);
            }
          : undefined
      }
      className={cn(`relative grid gap-3 rounded-row px-2.5 py-2 outline-offset-[-2px] ${COLUMNS}`, isMarked ? "bg-selected" : opens && "cursor-default transition-quick hover:bg-hover")}
    >
      {isMarked && <span aria-hidden className="absolute top-1/2 left-0 h-4 w-[3px] -translate-y-1/2 rounded-full bg-mark" />}
      <span role="cell" className="hidden text-small text-fg-muted tabular-nums @md:block">
        {text.day}
      </span>
      <span role="cell" className="flex min-w-0 flex-col">
        <span className="text-small text-fg-muted tabular-nums @md:hidden">{text.day}</span>
        <span className="truncate font-medium text-fg">{text.who}</span>
        {text.what && <span className="text-small break-words text-fg-muted">{text.what}</span>}
      </span>
      <span role="cell" className="flex flex-col items-end tabular-nums">
        <span className="font-medium text-fg">{text.amount}</span>
        <span className="text-small text-fg-muted @xl:hidden">{text.balance}</span>
      </span>
      <span role="cell" className="hidden text-right text-fg-muted tabular-nums @xl:block">
        {text.balance}
      </span>
    </div>
  );
}

/** The mark of a CSV statement in a list, in place of a first page. */
export function TableMark({ className }: { className?: string }) {
  return (
    <span className={cn("flex items-center justify-center bg-field text-fg-muted", className)} aria-label="Tabelle">
      <Icon name="table" size={14} />
    </span>
  );
}
