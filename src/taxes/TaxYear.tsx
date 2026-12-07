import type { TaxAmount, TaxYearRow_Serialize as TaxYearRow } from "../bindings";
import { MONTH_NAMES, formatIsoDay } from "../money/describe";
import { Button, cn, rampColor } from "../ui";
import { commuteLine, homeofficeLine, reckoningLine, monthOf } from "./steuern";
import { Block, Heading, type TaxView, assignButton } from "./TaxBlock";
import { entryLine, sectionLabel, sectionsOfGroup } from "./TaxSections";
import { documentsWord, entryKey, isWorkSection } from "./useTaxes";

type Group = TaxYearRow["groups"][number];

/** Below so many entries the year offers "Beleg zuordnen …" below its sections. */
const FEW_ENTRIES = 4;

/** "Das ganze Jahr", from M on: every group with its lump sums, its sections entry by entry and its reductions. */
export function yearBlock(view: TaxView, row: TaxYearRow) {
  const { year, large, entries } = view;
  return (
    <Block name="year" label={`Das ganze Jahr ${year}`}>
      <Heading title={`Das ganze Jahr ${year}, Abschnitt für Abschnitt so, wie es in die Erklärung übertragen wird`} />
      <PauschBar row={row} year={year} />
      <div className={cn("min-h-0 flex-1 overflow-y-auto", large && "columns-2 gap-6")}>
        {row.groups.map((group) => groupOfYear(view, row, group))}
        {entries.length < FEW_ENTRIES && (
          <div className="flex flex-col gap-2 py-2 break-inside-avoid">
            <p className="text-small text-fg-muted">{entries.length === 0 ? `Für ${year} ist nichts zugeordnet.` : `Für ${year} ist sonst nichts zugeordnet.`}</p>
            {assignButton(view)}
          </div>
        )}
      </div>
    </Block>
  );
}

function groupOfYear(view: TaxView, row: TaxYearRow, group: Group) {
  return (
    <div key={group.group} className="mb-3 break-inside-avoid">
      <div className="flex h-9 items-center justify-between border-b border-line-strong font-semibold">
        <span>{group.heading}</span>
        <span className="tabular-nums">{group.counted.text}</span>
      </div>
      {group.group === "Werbungskosten" && row.commute && row.commute.result.cents > 0 && <LumpLine title="Entfernungspauschale" heading="Anlage N · Werbungskosten · Entfernungspauschale" amount={row.commute.result.text} line={commuteLine(row.commute)} onOpen={view.openProfile} />}
      {group.group === "Werbungskosten" && row.homeofficeParts && row.homeofficeParts.result.cents > 0 && <LumpLine title="Homeoffice-Pauschale" heading="Anlage N · Werbungskosten · Homeoffice-Pauschale" amount={row.homeofficeParts.result.text} line={homeofficeLine(row.homeofficeParts)} onOpen={view.openProfile} />}
      {sectionsOfGroup(view.sections, group).map((one) => (
        <div key={one.category.key} role="group" aria-label={sectionLabel(one)} className="flex flex-col border-b border-line py-1">
          <div className="flex items-baseline justify-between gap-3 px-2">
            <span className="flex min-w-0 flex-col">
              <span className="truncate font-medium">{one.category.label}</span>
              <span className="truncate text-small text-fg-muted">{one.category.elster}</span>
            </span>
            <span className="font-medium tabular-nums">{one.counted.text}</span>
          </div>
          {one.entries.map((other) => entryLine(view, other, one))}
        </div>
      ))}
      {group.group.startsWith("Haushaltsnahe") && reductionLine(row.haushaltReduction)}
      {group.group.startsWith("Handwerker") && reductionLine(row.handwerkerReduction)}
    </div>
  );
}

function reductionLine(reduction: TaxAmount | null) {
  return reduction && reduction.cents > 0 && <p className="px-2 pt-1 text-small text-fg-muted">Ermäßigung nach § 35a: {reduction.text}</p>;
}

/** "Werbungskosten" against the "Arbeitnehmer-Pauschbetrag": one bar of its parts in the ramp, the lump sum a line. */
export function PauschBar({ row, year }: { row: TaxYearRow; year: number }) {
  const parts = [
    ...(row.entfernungspauschale && row.entfernungspauschale.cents > 0 ? [{ name: "Entfernung", cents: row.entfernungspauschale.cents }] : []),
    ...(row.homeoffice && row.homeoffice.cents > 0 ? [{ name: "Homeoffice", cents: row.homeoffice.cents }] : []),
    ...row.sections.filter((one) => one.category.group === "Werbungskosten" && one.counted.cents > 0).map((one) => ({ name: one.category.label, cents: one.counted.cents })),
  ];
  const most = Math.max(row.werbungskosten.cents, row.pauschbetrag?.cents ?? 0, 1);
  const words = pauschWords(row, year);
  const sentence = `Werbungskosten ${year}: ${row.werbungskosten.text}${row.pauschbetrag ? `, Arbeitnehmer-Pauschbetrag ${row.pauschbetrag.text}, ${words}` : `, ${words}`}.`;
  return (
    <figure data-chart="pausch" aria-label={sentence} className="m-0 flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <span>
          <span className="text-[22px] leading-tight font-semibold tabular-nums">{row.werbungskosten.text}</span> <span className="text-small text-fg-muted">Werbungskosten {year}</span>
        </span>
        <span className={cn("text-small", row.abovePauschbetrag && row.abovePauschbetrag.cents > 0 ? "font-medium" : "text-fg-muted")}>{words}</span>
      </div>
      <div aria-hidden className="relative flex h-3.5 gap-px">
        {parts.map((part, at) => (
          <span key={part.name} title={part.name} className={cn("h-full", at === 0 && "rounded-l-[3px]", at === parts.length - 1 && "rounded-r-[3px]")} style={{ width: `${(part.cents / most) * 100}%`, background: rampColor(at + 1) }} />
        ))}
        {row.pauschbetrag && <span className="absolute -inset-y-1 w-0.5 rounded-full" style={{ left: `${(row.pauschbetrag.cents / most) * 100}%`, background: "var(--cat-1)" }} />}
      </div>
      <span aria-hidden className="text-small text-fg-muted">
        {parts.map((part) => part.name).join(" · ")}
        {row.pauschbetrag && ` · Strich: Arbeitnehmer-Pauschbetrag ${row.pauschbetrag.text}. Erst darüber wirkt ein Beleg.`}
      </span>
    </figure>
  );
}

function pauschWords(row: TaxYearRow, year: number): string {
  if (!row.pauschbetrag) return `Für ${year} ist kein Pauschbetrag hinterlegt`;
  return row.abovePauschbetrag && row.abovePauschbetrag.cents > 0 ? `${row.abovePauschbetrag.text} über dem Pauschbetrag` : `noch ${row.belowPauschbetrag?.text ?? ""} bis zum Pauschbetrag`;
}

function LumpLine({ title, heading, amount, line, onOpen }: { title: string; heading: string; amount: string; line: string; onOpen: () => void }) {
  return (
    <button type="button" aria-label={`${heading}, ${amount}: ${line}`} onClick={onOpen} className="flex w-full flex-col gap-0.5 border-b border-line px-2 py-1.5 text-left transition-quick hover:bg-hover">
      <span className="flex items-baseline justify-between gap-3">
        <span className="font-medium">
          {title} <span className="text-small font-normal text-fg-muted">· Profil</span>
        </span>
        <span className="font-medium tabular-nums">{amount}</span>
      </span>
      <span className="text-small text-fg-muted">{line}</span>
    </button>
  );
}

const BY_DAY_COLUMNS = "grid-cols-[6rem_minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,1.6fr)_6.5rem]";

/** The same entries by the day they were paid, from L on, only those of the chosen month while one is chosen. */
export function byDayBlock(view: TaxView, row: TaxYearRow) {
  const { paidMonth } = view;
  return (
    <Block name="byday" label="Dieselben Belege nach dem Tag der Zahlung">
      <div className="flex items-start justify-between gap-3">
        <Heading title="Dieselben Belege, nach dem Tag der Zahlung" hint={paidMonth === null ? `${documentsWord(row.byDay.length)} · jeder zählt in genau einem Abschnitt` : `nur ${MONTH_NAMES[paidMonth - 1]}, bezahlt in diesem Monat`} />
        {paidMonth !== null && (
          <Button size="small" kind="plain" onClick={view.allMonths}>
            Alle Monate
          </Button>
        )}
      </div>
      <div role="table" aria-label="Belege nach dem Tag der Zahlung" className="min-h-0 flex-1 overflow-y-auto text-small">
        <div role="row" className={cn("grid h-8", BY_DAY_COLUMNS, "items-center gap-3 px-2 text-fg-muted")}>
          <span role="columnheader">Bezahlt</span>
          <span role="columnheader">Beleg</span>
          <span role="columnheader">Abschnitt</span>
          <span role="columnheader">Rechnung</span>
          <span role="columnheader" className="text-right">
            Zählt
          </span>
        </div>
        {row.byDay.filter((one) => paidMonth === null || monthOf(one.day) === paidMonth).map((one) => byDayRow(view, one))}
      </div>
    </Block>
  );
}

function byDayRow(view: TaxView, one: TaxYearRow["byDay"][number]) {
  const ownSection = view.sections.find((other) => other.category.key === one.category);
  const { entry } = view;
  return (
    <button key={entryKey(one)} type="button" role="row" onClick={() => view.choose(one)} className={cn("grid h-9 w-full", BY_DAY_COLUMNS, "items-center gap-3 border-t border-line px-2 text-left tabular-nums transition-quick hover:bg-hover", entry && entryKey(one) === entryKey(entry) && "bg-selected")}>
      <span role="cell">{formatIsoDay(one.day)}</span>
      <span role="cell" className="truncate">
        {one.label}
      </span>
      <span role="cell" className="truncate text-fg-muted">
        {ownSection?.category.label}
      </span>
      <span role="cell" className="truncate text-fg-muted">
        {reckoningLine(one.reckoning, isWorkSection(ownSection))}
      </span>
      <span role="cell" className="text-right font-medium">
        {one.counted.text}
      </span>
    </button>
  );
}
