// What the larger steps of Dokumente show beside the document: the documents per month by kind, what belongs together,
// the sender with its other documents, and the text of the page with the lines that carry a value. Every figure comes
// from the core (`documents_by_month`, `sender_documents`, `page_text`), every row leads on.
import { type ReactNode, useEffect, useState } from "react";
import { type DocumentRow_Serialize as DocumentRow, type MonthIn, type SenderRow, type TextLine, commands } from "../bindings";
import { Together } from "../joined/Together";
import { Failure, StackedBars, atLeast, cn, type Step } from "../ui";
import { formatDay, kindLabel } from "./describe";

const MONTHS = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
/** The kinds the core counts per month, stacked in this order. */
const KINDS = ["invoice", "receipt", "statement", "payslip", "other"];
const MONTHS_SHOWN = 24;
const MONTH_LABELS_MOST = 12;
const STRIP_HEIGHT_PX = 112;
const COURSE_HEIGHT_PX = 140;
const AMOUNTS_SHOWN = 12;
const INVOICES_SHOWN = 10;

/** The blocks beside the document from M on: what belongs together, the sender, and from L on the text of the page. */
export function BesideBlocks({ row, step, page, onChanged, onOpen, onValue }: { row: DocumentRow; step: Step; page: number; onChanged: () => void; onOpen: (document: number) => void; onValue: (field: string) => void }) {
  return (
    <>
      <BesidePanel name="together" title="Gehört zusammen" area="together">
        <Together of={{ document: row.id }} shape={atLeast(step, "L") ? "chain" : "list"} onChanged={onChanged} />
      </BesidePanel>
      <BesidePanel name="sender" title={row.kind === "statement" ? "Konto" : "Vom selben Absender"} area="sender">
        <SenderBlock document={row.id} step={step} onOpen={onOpen} />
      </BesidePanel>
      {atLeast(step, "L") && row.fileType !== "mail" && (
        <BesidePanel name="text" title={`Text der Seite ${page}`} area="text">
          <TextBlock document={row.id} page={page} onValue={onValue} />
        </BesidePanel>
      )}
    </>
  );
}

/** A block beside the document: its title and what it shows, scrolling by itself. */
function BesidePanel({ name, title, area, children }: { name: string; title: string; area: string; children: ReactNode }) {
  return (
    <section data-block={name} aria-label={title} style={{ gridArea: area }} className="flex min-h-0 min-w-0 flex-col gap-2 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel">
      <h2 className="text-heading font-semibold">{title}</h2>
      {children}
    </section>
  );
}

/** The strip above the list at L: the month of the chosen document marked; a bar sets "Zeitraum" to its month. */
export function MonthStrip({ chosen, onMonth }: { chosen: string | null; onMonth: (month: string) => void }) {
  const [months, setMonths] = useState<MonthIn[] | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    void commands.documentsByMonth().then((result) => {
      if (result.status === "ok") setMonths(result.data.slice(-MONTHS_SHOWN));
      else setFailure(result.error.message);
    });
  }, []);
  if (failure) return <Failure text={failure} />;
  if (!months || months.length === 0) return null;
  return (
    <StackedBars
      title="Dokumente je Monat, nach Art"
      unit="count"
      height={STRIP_HEIGHT_PX}
      every={Math.max(1, Math.ceil(months.length / MONTH_LABELS_MOST))}
      categories={KINDS.map(kindLabel)}
      chosen={columnOf(months, chosen)}
      columns={months.map((month) => ({ label: `${MONTHS[Number(month.month.slice(5, 7)) - 1] ?? ""} ${month.month.slice(2, 4)}`, parts: KINDS.map((kind) => month.kinds.find((one) => one.kind === kind)?.count ?? 0) }))}
      onChoose={(column) => {
        const month = months[column];
        if (month) onMonth(month.month);
      }}
    />
  );
}

/** The column of the chosen month, null when no month is chosen or the strip does not show it. */
function columnOf(months: MonthIn[], chosen: string | null): number | null {
  const index = months.findIndex((month) => month.month === chosen);
  return chosen && index >= 0 ? index : null;
}

/**
 * The answer of the core for one document, loaded again when its keys change. What was loaded for a document chosen
 * before never stands under the one chosen now.
 */
function useLoaded<T>(load: () => Promise<{ status: "ok"; data: T } | { status: "error"; error: { message: string } }>, keys: unknown[]) {
  const [loaded, setLoaded] = useState<T | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setLoaded(null);
    setFailure(null);
    void load().then((result) => {
      if (!current) return;
      if (result.status === "ok") setLoaded(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, keys);
  return { loaded, failure };
}

const Waiting = () => <span className="h-4 w-40 rounded-[4px] bg-field" aria-busy="true" />;

/** The sender of the document: at S one row, from M on the amounts of its last documents, from L on its last invoices. */
export function SenderBlock({ document, step, onOpen }: { document: number; step: Step; onOpen: (document: number) => void }) {
  // failure: it stands in place of the block.
  const { loaded: row, failure } = useLoaded<SenderRow>(() => commands.senderDocuments(document), [document]);
  if (failure) return <Failure text={failure} />;
  if (!row) return <Waiting />;
  if (row.statement) return <StatementOf statement={row.statement} />;
  if (!row.name) return <p className="text-small text-fg-muted">Kein Absender bekannt</p>;
  if (!atLeast(step, "M")) return <OthersLine name={row.name} others={row.documents.filter((one) => one.id !== document).length} />;
  return (
    <div className="flex min-h-0 flex-col gap-3">
      <span className="text-small text-fg-muted">
        {row.name} · {row.documents.length} {row.documents.length === 1 ? "Dokument" : "Dokumente"}
      </span>
      <AmountCourse name={row.name} documents={row.documents} document={document} onOpen={onOpen} />
      {atLeast(step, "L") && <InvoiceTable documents={row.documents} document={document} onOpen={onOpen} />}
    </div>
  );
}

type SenderDocument = SenderRow["documents"][number];

/** A statement has no sender: its account, its period and whether its bookings reach the balance of the bank. */
function StatementOf({ statement }: { statement: NonNullable<SenderRow["statement"]> }) {
  return (
    <div className="flex flex-col gap-1 text-small">
      <span className="font-medium">{statement.accountName}</span>
      <span className="text-fg-muted tabular-nums">
        {formatDay(statement.from)} bis {formatDay(statement.to)}
      </span>
      <span className="tabular-nums">
        {statement.opening} → {statement.closing}
      </span>
      <span className={cn("flex items-center gap-1.5", statement.matches ? "text-fg-muted" : "text-danger")}>
        <span aria-hidden className={cn("size-2 rounded-full", statement.matches ? "bg-ok" : "bg-danger")} />
        {statement.matches ? "Die Buchungen ergeben den Endstand der Bank" : "Die Buchungen ergeben den Endstand der Bank nicht"}
      </span>
    </div>
  );
}

function OthersLine({ name, others }: { name: string; others: number }) {
  return <p className="text-small text-fg-muted">{others === 0 ? `Sonst nichts von ${name}` : `${others} ${others === 1 ? "weiteres Dokument" : "weitere Dokumente"} von ${name}`}</p>;
}

function AmountCourse({ name, documents, document, onOpen }: { name: string; documents: SenderDocument[]; document: number; onOpen: (document: number) => void }) {
  const course = documents.filter((one) => one.cents !== null).slice(0, AMOUNTS_SHOWN).reverse();
  if (course.length <= 1) return null;
  return (
    <StackedBars
      title={`Beträge von ${name}`}
      legend={false}
      height={COURSE_HEIGHT_PX}
      categories={["Betrag"]}
      chosen={course.some((one) => one.id === document) ? course.findIndex((one) => one.id === document) : null}
      columns={course.map((one) => ({ label: formatDay(one.day).slice(0, 6), full: formatDay(one.day), parts: [one.cents ?? 0] }))}
      onChoose={(at) => {
        const one = course[at];
        if (one) onOpen(one.id);
      }}
    />
  );
}

function InvoiceTable({ documents, document, onOpen }: { documents: SenderDocument[]; document: number; onOpen: (document: number) => void }) {
  const invoices = documents.filter((one) => one.kind === "invoice").slice(0, INVOICES_SHOWN);
  if (invoices.length === 0) return null;
  return (
    <div className="flex flex-col">
      <div className="flex gap-3 pb-1 text-small text-fg-muted">
        <span className="w-20">Datum</span>
        <span className="min-w-0 flex-1">Nummer</span>
        <span className="w-24 text-right">Betrag</span>
        <span className="w-20 text-right">Bezahlt</span>
      </div>
      {invoices.map((one) => (
        <button key={one.id} type="button" onClick={() => onOpen(one.id)} className={cn("flex h-8 items-center gap-3 border-t border-line text-left text-small transition-quick hover:bg-hover", one.id === document && "bg-selected")}>
          <span className="w-20 tabular-nums">{formatDay(one.day)}</span>
          <span className="min-w-0 flex-1 truncate">{one.number ?? one.name}</span>
          <span className="w-24 text-right tabular-nums">{one.amount ?? ""}</span>
          <span className="w-20 text-right text-fg-muted tabular-nums">{one.paid ? formatDay(one.paid) : "offen"}</span>
        </button>
      ))}
    </div>
  );
}

/** The text of the page as the archive read it, the lines that carry a value marked; a line leads to its place on the page. */
export function TextBlock({ document, page, onValue }: { document: number; page: number; onValue: (field: string) => void }) {
  // failure: it stands in place of the block.
  const { loaded: lines, failure } = useLoaded<TextLine[]>(() => commands.pageText(document, page), [document, page]);
  if (failure) return <Failure text={failure} />;
  if (!lines) return <Waiting />;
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
