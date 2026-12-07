import type { TaxBesideRow_Serialize as TaxBesideRow, TaxEntryRow_Serialize as TaxEntryRow, TaxYearRow_Serialize as TaxYearRow } from "../bindings";
import { MONTH_NAMES, formatIsoDay } from "../money/describe";
import { Axis, axisTicks, cn, rampColor, share } from "../ui";
import { MONTH_LETTERS, aloneSentence, monthsAxis } from "./steuern";
import { Block, Heading, type TaxView } from "./TaxBlock";
import { documentsWord, entryKey } from "./useTaxes";

/** "Wann bezahlt wurde", from M on: the year of payment decides, not the one of the invoice. */
export function monthsBlock(view: TaxView, row: TaxYearRow) {
  return (
    <Block name="months" label="Wann bezahlt wurde">
      <Heading title="Wann bezahlt wurde" hint="Das Jahr der Zahlung entscheidet, nicht das der Rechnung" />
      <PaidMonths row={row} chosen={view.paidMonth} onMonth={view.onMonth} />
    </Block>
  );
}

const AXIS_TICKS = 3;
/** A lump sum of a year the app has no values for, and the sum of its group. */
const NO_VALUES = "keine Werte";
/** The length of "dd.mm." */
const DAY_AND_MONTH = 6;

/** The months as a chart with its axis and as a table, a month far above the others cut and named. */
function PaidMonths({ row, chosen, onMonth }: { row: TaxYearRow; chosen: number | null; onMonth: (month: number) => void }) {
  const gross = row.months.map((month) => month.gross.cents);
  const { values, cut } = monthsAxis(gross);
  const axis = axisTicks(values, AXIS_TICKS);
  const sentence = `Bezahlte Belege ${row.year} nach Monat: ${row.months.filter((month) => month.count > 0).map((month) => `${MONTH_NAMES[month.month - 1]} ${month.gross.text}`).join(", ") || "keine"}.`;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      <figure data-chart="stacked" aria-label={sentence} className="m-0 flex flex-col gap-1">
        <div className="h-28 pt-2">
          <Axis axis={axis}>
            <div className="flex h-full">
              {row.months.map((month, at) => (
                <button key={month.month} type="button" disabled={month.count === 0} aria-pressed={chosen === month.month} aria-label={`${MONTH_NAMES[at]}: ${documentsWord(month.count)}, ${month.gross.text}`} title={`${MONTH_NAMES[at]}: ${month.gross.text}`} onClick={() => onMonth(month.month)} className={cn("relative block h-full min-w-0 flex-1 rounded-[4px] hover:bg-hover", chosen === month.month && "bg-selected")}>
                  <span className="absolute bottom-0 left-1/2 w-[55%] max-w-8 -translate-x-1/2 rounded-t-[3px]" style={{ height: `${Math.min(1, share(month.gross.cents, axis)) * 100}%`, background: rampColor(1) }} />
                  {at === cut && <span className="absolute top-0 left-1/2 h-1 w-[55%] max-w-8 -translate-x-1/2 bg-surface" style={{ boxShadow: "0 1px 0 var(--line-strong)" }} />}
                </button>
              ))}
            </div>
          </Axis>
        </div>
        <div aria-hidden className="flex pl-16 text-[11px] text-fg-muted">
          {MONTH_LETTERS.map((letter, at) => (
            <span key={`${letter}-${at}`} className="flex-1 text-center">
              {letter}
            </span>
          ))}
        </div>
      </figure>
      {cut !== null && <p className="text-small text-fg-muted">{MONTH_NAMES[cut]} ragt über die Achse: {row.months[cut]?.gross.text}.</p>}
      <div role="table" aria-label="Monate der Zahlung" className="min-h-0 flex-1 overflow-y-auto text-small tabular-nums">
        <div role="row" className="grid h-7 grid-cols-[minmax(0,1fr)_4rem_6.5rem] items-center gap-2 text-fg-muted">
          <span role="columnheader">Monat</span>
          <span role="columnheader" className="text-right">
            Belege
          </span>
          <span role="columnheader" className="text-right">
            Rechnungen
          </span>
        </div>
        {row.months.map((month, at) => (
          <div key={month.month} role="row" className="grid h-7 grid-cols-[minmax(0,1fr)_4rem_6.5rem] items-center gap-2 border-t border-line">
            <span role="cell">{MONTH_NAMES[at]}</span>
            <span role="cell" className="text-right">
              {month.count > 0 ? month.count : ""}
              {month.fromInvoice > 0 && <span className="text-fg-muted"> ({month.fromInvoice} nach Rechnung)</span>}
            </span>
            <span role="cell" className="text-right">
              {month.count > 0 ? month.gross.text : ""}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** What the owner should look at, never blocking, each leading to the entry it is about. */
export function Notes({ row, onChoose }: { row: TaxYearRow; onChoose: (entry: TaxEntryRow) => void }) {
  const noted = row.byDay.flatMap((entry) => entry.notes.map((note) => ({ entry, note })));
  const shares = row.byDay.filter((entry) => entry.reckoning.sharePercent < 100).map((entry) => ({ entry, note: `Anteil ${entry.reckoning.sharePercent} % von dir gesetzt, nicht aus dem Beleg` }));
  const refunds = row.byDay.filter((entry) => entry.reckoning.refunded.cents > 0).map((entry) => ({ entry, note: `${entry.reckoning.refunded.text} erstattet, es zählt der Rest` }));
  const all = [...noted, ...shares, ...refunds];
  return (
    <Block name="notes" label="Hinweise">
      <Heading title="Hinweise" hint="Sie halten nichts auf, sie sagen nur, wo du selbst hinsehen solltest." />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {all.map(({ entry, note }, at) => (
          <button key={`${entryKey(entry)}-${at}`} type="button" onClick={() => onChoose(entry)} className="flex min-h-9 w-full items-center justify-between gap-3 border-t border-line px-1 text-left text-small transition-quick hover:bg-hover">
            <span className="flex min-w-0 flex-col">
              <span className="truncate">{entry.label}</span>
              <span className="truncate text-fg-muted">{note}</span>
            </span>
            <span aria-hidden>›</span>
          </button>
        ))}
        {row.valuesSource?.startsWith("Werte wie") && <p className="border-t border-line py-2 text-small text-fg-muted">{row.year} rechnet mit den {row.valuesSource.replace("Werte wie", "Werten von")} und sagt es.</p>}
        {all.length === 0 && <p className="py-2 text-small text-fg-muted">Keine Hinweise für {row.year}.</p>}
      </div>
    </Block>
  );
}

/** The year beside the next one, section by section with the difference, a running year with what it holds so far. */
export function Beside({ beside }: { beside: TaxBesideRow | null }) {
  return (
    <Block name="beside" label={beside ? `${beside.earlier} neben ${beside.later}` : "Das Jahr neben dem nächsten"}>
      <Heading title={beside ? `${beside.earlier} neben ${beside.later}` : "Das Jahr neben dem nächsten"} hint={beside?.running ? `${beside.later} läuft noch, Stand ${formatIsoDay(beside.running).slice(0, DAY_AND_MONTH)}` : undefined} />
      {beside === null ? (
        <p className="text-small text-fg-muted">Der Vergleich ließ sich nicht zeigen.</p>
      ) : (
        <div role="table" aria-label={`${beside.earlier} neben ${beside.later}`} className="min-h-0 flex-1 overflow-y-auto text-small tabular-nums">
          <div role="row" className="grid h-7 grid-cols-[minmax(0,1.6fr)_repeat(3,minmax(0,1fr))] items-center gap-2 text-fg-muted">
            <span role="columnheader">Abschnitt</span>
            <span role="columnheader" className="text-right">
              {beside.earlier}
            </span>
            <span role="columnheader" className="text-right">
              {beside.later}
              {beside.running ? " bisher" : ""}
            </span>
            <span role="columnheader" className="text-right">
              Unterschied
            </span>
          </div>
          {beside.lines.map((line, at) => (
            <div key={`${line.label}-${at}`} role="row" className={cn("grid h-7 grid-cols-[minmax(0,1.6fr)_repeat(3,minmax(0,1fr))] items-center gap-2 border-t", line.kind === "group" ? "border-line-strong font-medium" : "border-line")}>
              <span role="cell" className={cn("truncate", line.kind === "section" && "pl-3")}>
                {line.label}
              </span>
              <span role="cell" className="text-right">
                {line.earlier?.text ?? NO_VALUES}
              </span>
              <span role="cell" className="text-right">
                {line.later?.text ?? NO_VALUES}
              </span>
              <span role="cell" className="text-right text-fg-muted">
                {line.difference?.text ?? (line.earlier && line.later ? "gleich" : "")}
              </span>
            </div>
          ))}
          {beside.alone.map((one) => (
            <p key={one.label} className="pt-2 text-fg-muted">
              {aloneSentence(one, beside.running !== null)}
            </p>
          ))}
        </div>
      )}
    </Block>
  );
}
