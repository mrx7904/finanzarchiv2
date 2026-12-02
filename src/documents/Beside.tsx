// What the larger steps of Dokumente show beside the document (#88, docs/entwurf-layout/Dok*.dc.html): the documents per
// month by kind, the sender with its other documents, and the text of the page with the lines that carry a
// value. Every figure comes from the core (`documents_by_month`, `sender_documents`, `page_text`), every row leads on.
import { useEffect, useState } from "react";
import { type MonthIn, type SenderRow, type TextLine, commands } from "../bindings";
import { Failure, StackedBars, atLeast, cn, type Step } from "../ui";
import { formatDay, kindLabel } from "./describe";

const MONTHS = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
const KINDS = ["invoice", "receipt", "statement", "payslip", "other"];

/** The strip above the list at L: the documents per month by kind, the month of the chosen one marked; a bar sets "Zeitraum" to its month. */
export function MonthStrip({ chosen, onMonth }: { chosen: string | null; onMonth: (month: string) => void }) {
  const [months, setMonths] = useState<MonthIn[] | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    void commands.documentsByMonth().then((result) => {
      if (result.status === "ok") setMonths(result.data.slice(-24));
      else setFailure(result.error.message);
    });
  }, []);
  if (failure) return <Failure text={failure} />;
  if (!months || months.length === 0) return null;
  const at = chosen ? months.findIndex((month) => month.month === chosen) : -1;
  return (
    <StackedBars
      title="Dokumente je Monat, nach Art"
      unit="count"
      height={112}
      every={Math.max(1, Math.ceil(months.length / 12))}
      categories={KINDS.map(kindLabel)}
      chosen={at >= 0 ? at : null}
      columns={months.map((month) => ({ label: `${MONTHS[Number(month.month.slice(5, 7)) - 1] ?? ""} ${month.month.slice(2, 4)}`, parts: KINDS.map((kind) => month.kinds.find((one) => one.kind === kind)?.count ?? 0) }))}
      onChoose={(column) => {
        const month = months[column];
        if (month) onMonth(month.month);
      }}
    />
  );
}

/** The sender of the document: at S one row, from M on the amounts of its last twelve documents, from L on its last ten invoices as a table. */
export function SenderBlock({ document, step, onOpen }: { document: number; step: Step; onOpen: (document: number) => void }) {
  const [row, setRow] = useState<SenderRow | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    // The sender of a document chosen before never stands under the one chosen now (#59).
    let current = true;
    setRow(null);
    setFailure(null);
    void commands.senderDocuments(document).then((result) => {
      if (!current) return;
      if (result.status === "ok") setRow(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [document]);
  if (failure) return <Failure text={failure} />;
  if (!row) return <span className="h-4 w-40 rounded-[4px] bg-field" aria-busy="true" />;
  if (row.statement) {
    // A statement has no sender: its account, its period and whether its bookings reach the balance of the bank.
    const of = row.statement;
    return (
      <div className="flex flex-col gap-1 text-small">
        <span className="font-medium">{of.accountName}</span>
        <span className="text-fg-muted tabular-nums">
          {formatDay(of.from)} bis {formatDay(of.to)}
        </span>
        <span className="tabular-nums">
          {of.opening} → {of.closing}
        </span>
        <span className={cn("flex items-center gap-1.5", of.matches ? "text-fg-muted" : "text-danger")}>
          <span aria-hidden className={cn("size-2 rounded-full", of.matches ? "bg-ok" : "bg-danger")} />
          {of.matches ? "Die Buchungen ergeben den Endstand der Bank" : "Die Buchungen ergeben den Endstand der Bank nicht"}
        </span>
      </div>
    );
  }
  const others = row.documents.filter((one) => one.id !== document);
  if (!row.name) return <p className="text-small text-fg-muted">Kein Absender bekannt</p>;
  if (!atLeast(step, "M")) {
    return (
      <p className="text-small text-fg-muted">
        {others.length === 0 ? `Sonst nichts von ${row.name}` : `${others.length} ${others.length === 1 ? "weiteres Dokument" : "weitere Dokumente"} von ${row.name}`}
      </p>
    );
  }
  const course = row.documents.filter((one) => one.cents !== null).slice(0, 12).reverse();
  const invoices = row.documents.filter((one) => one.kind === "invoice").slice(0, 10);
  return (
    <div className="flex min-h-0 flex-col gap-3">
      <span className="text-small text-fg-muted">
        {row.name} · {row.documents.length} {row.documents.length === 1 ? "Dokument" : "Dokumente"}
      </span>
      {course.length > 1 && (
        <StackedBars
          title={`Beträge von ${row.name}`}
          legend={false}
          height={140}
          categories={["Betrag"]}
          chosen={course.some((one) => one.id === document) ? course.findIndex((one) => one.id === document) : null}
          columns={course.map((one) => ({ label: formatDay(one.day).slice(0, 6), full: formatDay(one.day), parts: [one.cents ?? 0] }))}
          onChoose={(at) => {
            const one = course[at];
            if (one) onOpen(one.id);
          }}
        />
      )}
      {atLeast(step, "L") && invoices.length > 0 && (
        <div className="flex flex-col">
          <div className="flex gap-3 pb-1 text-small text-fg-muted">
            <span className="w-20">Datum</span>
            <span className="min-w-0 flex-1">Nummer</span>
            <span className="w-24 text-right">Betrag</span>
            <span className="w-20 text-right">Bezahlt</span>
          </div>
          {invoices.map((one) => (
            <button
              key={one.id}
              type="button"
              onClick={() => onOpen(one.id)}
              className={cn("flex h-8 items-center gap-3 border-t border-line text-left text-small transition-quick hover:bg-hover", one.id === document && "bg-selected")}
            >
              <span className="w-20 tabular-nums">{formatDay(one.day)}</span>
              <span className="min-w-0 flex-1 truncate">{one.number ?? one.name}</span>
              <span className="w-24 text-right tabular-nums">{one.amount ?? ""}</span>
              <span className="w-20 text-right text-fg-muted tabular-nums">{one.paid ? formatDay(one.paid) : "offen"}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** The text of the page as the archive read it, the lines that carry a value marked; a line leads to its place on the page. */
export function TextBlock({ document, page, onValue }: { document: number; page: number; onValue: (field: string) => void }) {
  const [lines, setLines] = useState<TextLine[] | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setLines(null);
    setFailure(null);
    void commands.pageText(document, page).then((result) => {
      if (!current) return;
      if (result.status === "ok") setLines(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [document, page]);
  if (failure) return <Failure text={failure} />;
  if (!lines) return <span className="h-4 w-40 rounded-[4px] bg-field" aria-busy="true" />;
  if (lines.length === 0) return <p className="text-small text-fg-muted">Auf Seite {page} steht kein gelesener Text</p>;
  return (
    <ol aria-label={`Text der Seite ${page}`} className="flex min-h-0 flex-col overflow-y-auto font-mono text-[12px] leading-[18px]">
      {lines.map((line) =>
        line.value ? (
          <li key={line.line}>
            <button type="button" onClick={() => onValue(line.field ?? "")} title={`${line.value}: auf der Seite zeigen`} className="w-full rounded-[3px] bg-warn/15 px-1 text-left shadow-[inset_2px_0_0_var(--warn)] hover:bg-warn/25">
              {line.text}
            </button>
          </li>
        ) : (
          <li key={line.line} className="px-1 whitespace-pre-wrap text-fg-muted">
            {line.text}
          </li>
        ),
      )}
    </ol>
  );
}
