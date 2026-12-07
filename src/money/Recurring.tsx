import { useCallback, useEffect, useState } from "react";
import { type RecurringRow_Serialize as RecurringRow, commands } from "../bindings";
import { Button, EdgeHill, EmptyState, Failure, List, ListRow, LoadingRows, cn, columnStyle, readFlag, useColumn, writeLayout } from "../ui";
import { amountText, formatIsoDay } from "./describe";
import { recurringState, recurringSums } from "./recurrence";

// "Konten › Wiederkehrend": the sum of the running payments in the month and in the year, every payment with its rhythm,
// next day, amount and state, and beside the list the chosen one with its last payments, its category, "Buchungen
// zeigen" and "Ist keine wiederkehrende Zahlung" (knowledge/decision-recurring.md).
export function RecurringPage({ onBookings, onBooking }: { onBookings: (text: string) => void; onBooking: (booking: number) => void }) {
  const { rows, doubled, failure, setFailure, reload } = useRecurring();
  const [chosen, setChosen] = useState<string | null>(null);
  const [width, divider] = useColumn({ key: "recurring.detail", initial: 340, least: 280, most: 520, side: "right", label: "Breite der Zahlung" });
  const [detailShown, setDetailShown] = useState(() => readFlag("recurring.detail.shown", true));
  const selected = rows?.find((row) => paymentKey(row) === chosen) ?? null;
  if (rows !== null && rows.length === 0) {
    return (
      <div className="flex flex-1 items-center justify-center">
        <EmptyState icon="card" title="Keine wiederkehrende Zahlung" hint="Sie zeigt sich nach drei Zahlungen im gleichen Abstand." />
      </div>
    );
  }
  const notRecurring = (payment: RecurringRow) => {
    void commands.notRecurring(payment.party, payment.incoming, payment.rhythm, payment.since).then((result) => {
      if (result.status === "error") {
        setFailure(result.error.message);
        return;
      }
      setChosen(null);
      void reload();
    });
  };
  const toggleDetail = () => {
    setDetailShown(!detailShown);
    writeLayout("recurring.detail.shown", detailShown ? false : null);
  };
  // The list grows to the greatest width of a row, the payment takes what is left up to 640 px: its history of twelve
  // bars and its lines read no better wider, and what is left beyond stays empty at the right.
  return (
    <div style={columnStyle("--detail", width)} className={cn("relative grid min-h-0 flex-1 gap-4 px-6 pt-4 pb-6", detailShown ? "grid-cols-[minmax(0,var(--row-most))_minmax(var(--detail),1fr)]" : "grid-cols-[minmax(0,var(--row-most))]")}>
      <PaymentList rows={rows} doubled={doubled} failure={failure} chosen={chosen} onChoose={setChosen} onRetry={() => void reload()} />
      <section aria-label="Zahlung" className={cn(detailShown ? "flex" : "hidden", "peer/detail relative min-h-0 max-w-160 flex-col gap-4 overflow-y-auto rounded-panel bg-surface p-4 shadow-panel")}>
        {divider}
        {selected ? <Payment payment={selected} onBooking={onBooking} onBookings={onBookings} onNotRecurring={() => notRecurring(selected)} /> : <p className="text-fg-muted">Keine Zahlung gewählt</p>}
      </section>
      {/* The payment folds away by a hill on its edge and comes back by one on the list's (rule 25 of knowledge/decision-views.md). */}
      <EdgeHill
        grows={detailShown ? "left" : "right"}
        points={detailShown ? "right" : "left"}
        fill="var(--surface)"
        label={detailShown ? "Zahlung ausblenden" : "Zahlung einblenden"}
        title={detailShown ? "Zahlung ausblenden" : "Zahlung einblenden"}
        onClick={toggleDetail}
        className={detailShown ? "right-full col-start-2 col-end-3 row-start-1 row-end-2 peer-hover/detail:opacity-100" : "left-full col-start-1 col-end-2 row-start-1 row-end-2 peer-hover/list:opacity-100"}
      />
    </div>
  );
}

/** A payment is named by its party, its direction, its rhythm and the first day of its run. */
const paymentKey = (row: RecurringRow) => `${row.party}-${row.incoming}-${row.rhythm}-${row.since}`;

/** The payments and the bookings a savings hint names twice. */
function useRecurring() {
  const [rows, setRows] = useState<RecurringRow[] | null>(null);
  const [doubled, setDoubled] = useState<Set<number>>(new Set());
  const [failure, setFailure] = useState<string | null>(null);
  const reload = useCallback(async () => {
    const [listed, hints] = await Promise.all([commands.listRecurring(), commands.listHints()]);
    if (listed.status === "ok") setRows(listed.data);
    if (hints.status === "ok") setDoubled(new Set(hints.data.filter((hint) => hint.kind === "twice").flatMap((hint) => hint.bookings)));
    setFailure(listed.status === "error" ? listed.error.message : hints.status === "error" ? hints.error.message : null);
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);
  return { rows, doubled, failure, setFailure, reload };
}

type ListProps = { rows: RecurringRow[] | null; doubled: Set<number>; failure: string | null; chosen: string | null; onChoose: (key: string) => void; onRetry: () => void };

function PaymentList({ rows, doubled, failure, chosen, onChoose, onRetry }: ListProps) {
  const sums = recurringSums(rows ?? []);
  return (
    <section aria-label="Wiederkehrend" className="peer/list flex min-h-0 flex-col rounded-panel bg-surface shadow-panel">
      {/* The sum never breaks before its "€"; the words beside it wrap under it on a narrow list. Nothing is summed
          before the payments came. */}
      <div className={cn("flex flex-wrap items-baseline gap-x-4 gap-y-1 border-b border-line px-3.5 py-4", rows === null && "invisible")}>
        <span className="text-[26px] leading-tight font-semibold whitespace-nowrap tabular-nums">{amountText(sums.month, false)}</span>
        <span className="text-small text-fg-muted tabular-nums">
          im Monat · {amountText(sums.year, false)} im Jahr · {sums.running} laufend
        </span>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {failure && (
          <div className="flex items-center gap-3 px-3.5 py-3">
            <Failure text={failure} />
            <Button size="small" onClick={onRetry}>
              Erneut versuchen
            </Button>
          </div>
        )}
        {rows === null ? (
          <LoadingRows loading={failure === null} />
        ) : (
          <List label="Wiederkehrende Zahlungen">
            {rows.map((row) => (
              <ListRow
                key={paymentKey(row)}
                title={row.name}
                detail={`${row.rhythm}${row.next ? ` · nächste ${formatIsoDay(row.next)}` : ""}`}
                figure={`${row.incoming ? "+" : ""}${row.text}`}
                state={recurringState(row, doubled)}
                selected={paymentKey(row) === chosen}
                onSelect={() => onChoose(paymentKey(row))}
              />
            ))}
          </List>
        )}
      </div>
    </section>
  );
}

type PaymentProps = { payment: RecurringRow; onBooking: (booking: number) => void; onBookings: (text: string) => void; onNotRecurring: () => void };

function Payment({ payment, onBooking, onBookings, onNotRecurring }: PaymentProps) {
  return (
    <>
      <div className="flex flex-col gap-0.5">
        <span className="font-medium">{payment.name}</span>
        <span className="text-small text-fg-muted">
          {payment.rhythm}
          {payment.category ? ` · ${payment.category}` : ""}
        </span>
      </div>
      <History points={payment.history} onBooking={onBooking} />
      <div className="flex flex-col">
        <Line name="Nächste">{payment.next ? formatIsoDay(payment.next) : "beendet"}</Line>
        <Line name="Im Jahr">{payment.perYearText.replace("-", "")}</Line>
        {payment.change && <Line name="Betrag">{payment.change}</Line>}
        <Line name="Seit">{formatIsoDay(payment.since)}</Line>
      </div>
      <div className="mt-auto flex flex-wrap justify-end gap-2">
        <Button kind="plain" onClick={onNotRecurring}>
          Ist keine wiederkehrende Zahlung
        </Button>
        <Button onClick={() => onBookings(payment.name)}>Buchungen zeigen</Button>
      </div>
    </>
  );
}

function Line({ name, children }: { name: string; children: React.ReactNode }) {
  return (
    <div className="flex min-h-9 items-center gap-3 border-b border-line py-1.5 last:border-b-0">
      <span className="w-24 shrink-0 text-small text-fg-muted">{name}</span>
      <span className="min-w-0 flex-1 truncate tabular-nums">{children}</span>
    </div>
  );
}

/** Gray bars, the last one in the accent (rule 12 of knowledge/decision-views.md), one scale for all. */
function History({ points, onBooking }: { points: { booking: number; day: string; cents: number; text: string }[]; onBooking: (booking: number) => void }) {
  const top = Math.max(1, ...points.map((point) => Math.abs(point.cents)));
  return (
    <div aria-label="Die letzten Zahlungen" className="flex h-24 items-end gap-1">
      {points.map((point, at) => (
        <button
          type="button"
          key={point.booking}
          aria-label={`${formatIsoDay(point.day)} · ${point.text}`}
          title={`${formatIsoDay(point.day)} · ${point.text}`}
          onClick={() => onBooking(point.booking)}
          className={cn("flex-1 rounded-t-[3px] transition-quick hover:opacity-80", at === points.length - 1 ? "bg-accent" : "bg-line-strong")}
          style={{ height: `${Math.max(4, (Math.abs(point.cents) / top) * 100)}%` }}
        />
      ))}
    </div>
  );
}
