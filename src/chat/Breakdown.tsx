// The "Aufstellung" of an answer: what a lookup over bookings worked out, made by the core from the bookings each time it
// is opened (`chat_breakdown`), never by the model. And "Quellen": the sources of the chosen answer as cards with the
// amounts they prove.
import { useEffect, useState } from "react";
import { type Breakdown, type BookingFilter_Deserialize as BookingFilter, type BookingRow, type ChatMessageRow, type DocumentDetail_Serialize, commands } from "../bindings";
import type { BookingJump } from "../navigation";
import { PageImage } from "../documents/PageImage";
import { PageOrMail } from "../documents/MailText";
import { shortMonth } from "../evaluations/period";
import { useExport } from "../export/useExport";
import { formatIsoDay, signedAmount } from "../money/describe";
import { Button, Failure, Icon, Segmented, StackedBars, cn } from "../ui";
import type { BreakdownShape } from "./panes";
import { useCopy } from "./useChat";

/** The most bookings a list or an export of an "Aufstellung" takes. */
const BREAKDOWN_LIMIT = 500;
/** The share of a month comes in tenths of a percent. */
const TENTHS = 10;
/** The length of "dd.mm." */
const DAY_AND_MONTH = 6;

/** Loads the "Aufstellung" `index` of an answer, anew each time. */
export function useBreakdown(messageId: number | null, index: number): { made: Breakdown | null; failure: string | null } {
  const [made, setMade] = useState<Breakdown | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    if (messageId === null) return;
    let current = true;
    setMade(null);
    setFailure(null);
    void commands.chatBreakdown(messageId, index).then((result) => {
      if (!current) return;
      if (result.status === "ok") setMade(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [messageId, index]);
  return { made, failure };
}

/** Opens a source: its document, else its booking. */
export function openSource(source: { document?: number | null; booking?: number | null }, jumps: { onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void }) {
  if (typeof source.document === "number") jumps.onOpenDocument(source.document);
  else if (typeof source.booking === "number") jumps.onOpenBooking(source.booking);
}

export function BreakdownCard({ made, onOpen }: { made: Breakdown; onOpen: () => void }) {
  return (
    <button type="button" onClick={onOpen} className="flex w-full flex-col gap-1 rounded-panel bg-surface p-3 text-left shadow-panel transition-quick hover:bg-hover">
      <span className="text-small text-fg-muted">Aufstellung</span>
      <span className="font-medium">{made.title}</span>
      <span className="text-small text-fg-muted tabular-nums">
        {made.sumText} in {made.count} Buchungen · {made.period}
      </span>
    </button>
  );
}

type WindowProps = { made: Breakdown | null; failure: string | null; shape: BreakdownShape; pinned?: boolean; onPin?: () => void; onClose: () => void; onBookings: (jump: BookingJump) => void; onBooking: (booking: number) => void };

export function BreakdownWindow({ made, failure, shape, pinned, onPin, onClose, onBookings, onBooking }: WindowProps) {
  const [tab, setTab] = useState<"overview" | "bookings">("overview");
  const rows = useBookingRows(shape === "both" || tab === "bookings", made);
  const { copied, copy } = useCopy();
  const exporting = useExport();
  if (failure) return <Failure text={failure} />;
  if (!made) return <span className="h-4 w-40 rounded-[4px] bg-field" aria-busy="true" />;
  return (
    <section data-block="breakdown" aria-label={`Aufstellung ${made.title}`} className="peer/beside flex min-h-0 min-w-0 flex-col gap-3 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel">
      {windowHead(made, pinned, onPin, onClose)}
      {made.changed && <p className="text-small text-warn">{made.changed}</p>}
      {shape === "tabs" && (
        <Segmented
          label="Ansicht"
          value={tab}
          onChange={setTab}
          options={[
            { value: "overview", label: "Übersicht" },
            { value: "bookings", label: "Buchungen" },
          ]}
        />
      )}
      {shape === "both" ? (
        <>
          {overview(made)}
          <span className="text-small font-medium text-fg-muted">Buchungen</span>
          {bookingList(rows, onBooking)}
        </>
      ) : tab === "overview" || shape === "card" ? (
        overview(made)
      ) : (
        bookingList(rows, onBooking)
      )}
      <div className="flex flex-wrap gap-2 border-t border-line pt-3">
        <Button size="small" onClick={() => copy(asText(made))}>
          {copied ? "Kopiert" : "Kopieren"}
        </Button>
        <Button size="small" onClick={() => void exporting.run(() => commands.exportBookings(bookingFilter({ from: made.jump.from, to: made.jump.to, category: made.jump.category ?? null, text: made.jump.text ?? null, direction: made.jump.direction, party: made.jump.party != null ? { of: made.jump.party } : null })))}>
          Als Tabelle sichern …
        </Button>
        <Button size="small" onClick={() => onBookings(jumpOf(made))}>
          In „Umsätze“ öffnen
          <Icon name="chevronRight" size={14} />
        </Button>
      </div>
      {exporting.element}
    </section>
  );
}

/** The bookings of the "Aufstellung", loaded once they are shown. */
function useBookingRows(wanted: boolean, made: Breakdown | null): BookingRow[] | null {
  const [rows, setRows] = useState<BookingRow[] | null>(null);
  const ids = made?.months.flatMap((month) => month.bookings) ?? [];
  useEffect(() => {
    if (!wanted || ids.length === 0) return;
    let current = true;
    // failure: the list of bookings stays empty, the overview above it stands.
    void commands.listBookings(bookingFilter({ bookings: ids })).then((result) => {
      if (current) setRows(result.status === "ok" ? result.data.rows : []);
    });
    return () => {
      current = false;
    };
  }, [wanted, ids.join(",")]);
  return rows;
}

function bookingFilter(given: Partial<BookingFilter>): BookingFilter {
  return { account: null, from: null, to: null, category: null, text: null, offset: 0, limit: BREAKDOWN_LIMIT, around: null, direction: null, withoutCategory: null, party: null, bookings: null, document: null, exceptCategories: null, ...given };
}

function jumpOf(made: Breakdown): BookingJump {
  return { from: made.jump.from, to: made.jump.to, direction: made.jump.direction === "in" ? "in" : "out", label: made.title, ...(made.jump.category != null ? { category: made.jump.category } : {}), ...(made.jump.party != null ? { party: { of: made.jump.party } } : {}) };
}

const monthLabel = (month: Breakdown["months"][number]) => `${shortMonth(month.month)} ${month.month.slice(0, 4)}`;
const shareText = (month: Breakdown["months"][number]) => `${(month.share / TENTHS).toLocaleString("de-DE")} %`;

/** The table of an "Aufstellung" as text, for "Kopieren". */
function asText(made: Breakdown): string {
  return [`${made.title} · ${made.period}`, `Summe ${made.sumText} in ${made.count} Buchungen, im Schnitt ${made.meanText} im Monat`, ...made.months.map((month) => `${monthLabel(month)}\t${month.count}\t${shareText(month)}\t${month.text}`)].join("\n");
}

function windowHead(made: Breakdown, pinned: boolean | undefined, onPin: (() => void) | undefined, onClose: () => void) {
  return (
    <div className="flex items-start gap-2">
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="font-semibold">{made.title}</span>
        <span className="text-small text-fg-muted">{made.period}</span>
      </div>
      {onPin && (
        <Button size="small" kind="plain" aria-pressed={pinned} onClick={onPin}>
          {pinned ? "Angeheftet" : "Anheften"}
        </Button>
      )}
      <Button size="small" kind="plain" icon="close" label="Aufstellung schließen" onClick={onClose} />
    </div>
  );
}

function overview(made: Breakdown) {
  return (
    <div className="flex flex-col gap-3">
      <div className="grid grid-cols-3 gap-3">
        <Figure label="Summe" value={made.sumText} />
        <Figure label="Buchungen" value={String(made.count)} />
        <Figure label="Im Schnitt je Monat" value={made.meanText} />
      </div>
      {made.highest && <p className="text-small text-fg-muted">Am höchsten {made.highest}{made.lowest ? `, am niedrigsten ${made.lowest}` : ""}</p>}
      <StackedBars title={made.title} legend={false} height={150} categories={[made.direction === "in" ? "Einnahmen" : "Ausgaben"]} columns={made.months.map((month) => ({ label: shortMonth(month.month), parts: [month.cents] }))} />
      <div className="flex flex-col">
        <div className="flex gap-3 pb-1 text-small text-fg-muted">
          <span className="flex-1">Monat</span>
          <span className="w-12 text-right">Anzahl</span>
          <span className="w-14 text-right">Anteil</span>
          <span className="w-24 text-right">Betrag</span>
        </div>
        {made.months.map((month) => (
          <div key={month.month} className="flex h-8 items-center gap-3 border-t border-line text-small tabular-nums">
            <span className="flex-1">{monthLabel(month)}</span>
            <span className="w-12 text-right text-fg-muted">{month.count}</span>
            <span className="w-14 text-right text-fg-muted">{shareText(month)}</span>
            <span className="w-24 text-right font-medium">{month.text}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function bookingList(rows: BookingRow[] | null, onBooking: (booking: number) => void) {
  return (
    <div className="flex flex-col">
      {(rows ?? []).map((row) => (
        <button key={row.id} type="button" onClick={() => onBooking(row.id)} className="flex h-8 items-center gap-3 border-t border-line text-left text-small transition-quick hover:bg-hover">
          <span className="w-12 shrink-0 text-fg-muted tabular-nums">{formatIsoDay(row.day).slice(0, DAY_AND_MONTH)}</span>
          <span className="min-w-0 flex-1 truncate">{row.party ?? row.otherSide ?? row.kind}</span>
          <span className="w-24 shrink-0 text-right font-medium tabular-nums">{signedAmount(row)}</span>
        </button>
      ))}
    </div>
  );
}

function Figure({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col">
      <span className="text-small text-fg-muted">{label}</span>
      <span className="text-[18px] leading-tight font-semibold tabular-nums">{value}</span>
    </div>
  );
}

/** "Quellen" of the chosen answer: each source as a card that leads to it, the amounts each proves below. */
export function SourcesWindow({ message, onOpenDocument, onOpenBooking }: { message: ChatMessageRow | null; onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void }) {
  // It folds away by a hill on its edge and comes back by one on the "Aufstellung" beside it, so it has no "×".
  return (
    <section data-block="sources" aria-label="Quellen" className="peer/sources flex min-h-0 min-w-0 flex-col gap-3 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel">
      <span className="font-semibold">Quellen</span>
      {!message || message.sources.length === 0 ? (
        <p className="text-small text-fg-muted">Die gewählte Antwort hat keine Quellen.</p>
      ) : (
        <>
          {message.sources.map((source, at) => (
            <button
              key={`${source.document ?? ""}-${source.booking ?? ""}-${at}`}
              type="button"
              onClick={() => openSource(source, { onOpenDocument, onOpenBooking })}
              className={cn("flex items-start gap-3 rounded-control p-2 text-left shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:bg-hover")}
            >
              {typeof source.document === "number" ? <SourcePage document={source.document} label={source.label} amounts={message.proofs.filter((proof) => proof.sources.includes(at)).map((proof) => proof.amount)} /> : <Icon name="card" size={16} className="mt-0.5 text-fg-muted" />}
              <span className="flex min-w-0 flex-col">
                <span className="text-small text-fg-muted">{typeof source.document === "number" ? "Dokument" : "Buchung"}</span>
                <span className="truncate text-small font-medium">{source.label}</span>
              </span>
            </button>
          ))}
          {message.proofs.length > 0 && (
            <div className="flex flex-col border-t border-line pt-2 text-small">
              <span className="pb-1 font-medium text-fg-muted">Geprüfte Beträge</span>
              {message.proofs.map((proof) => (
                <span key={proof.amount} className="flex justify-between gap-3 py-0.5 tabular-nums">
                  <span>{proof.amount.replace("€", " €")}</span>
                  <span className="text-fg-muted">{proof.step == null ? "frühere Frage" : (message.steps[proof.step]?.tool ?? "")}</span>
                </span>
              ))}
            </div>
          )}
        </>
      )}
    </section>
  );
}

/** The page of a source document with the amount the answer took from it marked where the archive stored its place: the
 *  value whose amount the answer names, else the gross. */
function SourcePage({ document, label, amounts }: { document: number; label: string; amounts: string[] }) {
  // undefined while it loads: a mail is known only by its detail, and its page is never asked for.
  const [detail, setDetail] = useState<DocumentDetail_Serialize | null | undefined>(undefined);
  useEffect(() => {
    let current = true;
    setDetail(undefined);
    // failure: the first page stands without a mark, the card still leads to the document.
    void commands.documentDetail(document).then((result) => current && setDetail(result.status === "ok" ? result.data : null));
    return () => {
      current = false;
    };
  }, [document]);
  const plain = (text: string) => text.replace(/\s/g, "");
  const placed = detail?.values.filter((value) => value.page != null && value.mark) ?? [];
  const value = placed.find((one) => amounts.some((amount) => plain(amount) === plain(one.value))) ?? placed.find((one) => one.field === "gross");
  const page = value?.page ?? 1;
  const mark = value?.mark;
  return (
    <span className="relative block h-28 w-20 shrink-0 overflow-hidden rounded-[3px] bg-hover">
      <PageOrMail document={document} fileType={detail === undefined ? undefined : (detail?.fileType ?? null)} large={false} className="h-full w-full">
        <PageImage
          document={document}
          page={page}
          fit
          label={`Seite ${page} von ${label}`}
          className="h-full"
          overlay={mark ? <span aria-hidden data-mark data-theme="light" className="absolute rounded-[2px] bg-accent/20 shadow-[0_0_0_2px_var(--accent)]" style={{ left: `${(mark[0] ?? 0) * 100}%`, top: `${(mark[1] ?? 0) * 100}%`, width: `${(mark[2] ?? 0) * 100}%`, height: `${(mark[3] ?? 0) * 100}%` }} /> : undefined}
        />
      </PageOrMail>
    </span>
  );
}

