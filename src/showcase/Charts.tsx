// The chart pieces, each at a narrow and a wide size, in the scheme the foot of the sidebar sets. The narrow one is the
// column of a MacBook Air 13, the wide one what is left of the window.
import { useRef, useState, type ReactNode, type RefObject } from "react";
import { AreaLine, Bridge, CategoryGrid, DayStrip, FigureBand, MonthDots, MonthDotsLegend, PairedBars, StackedBars, euros, useStep, type KeyFigure, type MonthState, type Step } from "../ui";

const MONTHS = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt"];
const CATEGORIES = ["Wohnen", "Lebensmittel", "Auto", "Versicherungen", "Freizeit", "Übrige"];
const SPENDING = [
  [78000, 34122, 18204, 12188, 9876, 6120],
  [78000, 29810, 9420, 0, 12040, 4810],
  [78000, 31400, 21980, 0, 15500, 8890],
  [78000, 33015, 11870, 0, 10220, 5040],
  [78000, 36720, 27450, 0, 23100, 4300],
  [78000, 28160, 9870, 0, 8960, 3990],
  [78000, 35540, 52300, 0, 41200, 9480],
  [78000, 30110, 12400, 0, 14980, 7270],
  [78000, 32760, 14100, 12188, 11720, 5840],
  [78000, 31990, 10880, 0, 13460, 6110],
];
const SPENT_BY_CATEGORY = CATEGORIES.map((_, at) => SPENDING.reduce((sum, parts) => sum + (parts[at] ?? 0), 0));
const INCOME = [259440, 259440, 259440, 259440, 278900, 259440, 259440, 259440, 259440, 259440];
const BALANCE = [412300, 489400, 580000, 687400, 765000, 884600, 910900, 1022700, 1123900, 1231300];
const MUSIC: MonthState[] = ["paid", "paid", "paid", "paid", "paid", "paid", "changed", "paid", "paid", "paid", "open", "open"];
const POWER: MonthState[] = ["paid", "paid", "paid", "paid", "paid", "paid", "changed", "paid", "paid", "overdue", "open", "open"];
const YEAR = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
const DAYS = Array.from({ length: 31 }, (_, at) => ({
  label: `${at + 1}.`,
  full: `${at + 1}. Oktober`,
  out: at === 2 ? 78000 : at % 7 === 5 ? 0 : 1200 + ((at * 3_917) % 6_400),
  income: at === 27 ? 259440 : 0,
}));

export function ChartPieces() {
  const [month, setMonth] = useState<number | null>(9);
  const [cell, setCell] = useState<[number, number] | null>(null);
  const [day, setDay] = useState<number | null>(null);
  const wide = useRef<HTMLDivElement>(null);
  const step = useStep(wide);

  const pieces: Piece[] = [
    {
      name: "Kennzahlen",
      render: (narrow) => <KeyFigures step={narrow ? "S" : step} narrow={narrow} />,
    },
    {
      name: "Gestapelte Balken mit der Marke der Einnahmen",
      render: () => <StackedBars title="Ausgaben je Monat nach Kategorie" categories={CATEGORIES} columns={MONTHS.map((label, at) => ({ label, parts: SPENDING[at] ?? [], income: INCOME[at] }))} chosen={month} onChoose={setMonth} />,
    },
    {
      name: "Gepaarte Balken",
      render: () => <PairedBars title="Ausgaben je Kategorie zum Vorjahr" names={["2026", "2025"]} columns={CATEGORIES.map((label, at) => ({ label, a: SPENT_BY_CATEGORY[at] ?? 0, b: [742000, 301400, 228000, 23700, 121200, 70100][at] ?? 0 }))} />,
    },
    { name: "Linie mit Fläche", render: () => <AreaLine title="Kontostand Monat für Monat" points={MONTHS.map((label, at) => ({ label, cents: BALANCE[at] ?? 0 }))} /> },
    {
      name: "Kategorie mal Monat",
      render: (narrow) => (
        <CategoryGrid title="Ausgaben, Kategorie mal Monat" columns={narrow ? MONTHS.slice(-5) : MONTHS} rows={CATEGORIES.map((name, at) => ({ name, values: (narrow ? SPENDING.slice(-5) : SPENDING).map((parts) => parts[at] ?? null) }))} chosen={cell} onChoose={(row, column) => setCell([row, column])} figures={!narrow} />
      ),
    },
    {
      name: "Vom Kontostand zum Kontostand",
      render: () => (
        <Bridge
          title="Vom Kontostand zum Kontostand, Januar bis Oktober"
          start={{ label: "1. Januar", cents: 412300 }}
          steps={[{ name: "Einnahmen", cents: 2613860 }, ...CATEGORIES.map((name, at) => ({ name, cents: -(SPENT_BY_CATEGORY[at] ?? 0) }))]}
          end={{ label: "31. Oktober", cents: 1231300 }}
        />
      ),
    },
    {
      name: "Monate einer wiederkehrenden Zahlung",
      render: () => <RecurringRows />,
    },
    { name: "Leiste der Tage", render: () => <DayStrip title="Oktober" days={DAYS} chosen={day} onChoose={setDay} /> },
  ];

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-6 pt-4 pb-8">
      <p className="text-small text-fg-muted">
        Jeder Baustein schmal, in der Spalte eines MacBook Air 13, und breit, im Rest des Fensters. Stufe des breiten Felds: <span className="font-semibold text-fg">{step}</span>
      </p>
      {pieces.map((piece) => (
        <PieceRow key={piece.name} piece={piece} wide={piece.name === "Kennzahlen" ? wide : undefined} />
      ))}
    </div>
  );
}

type Piece = { name: string; render: (narrow: boolean) => ReactNode };

function PieceRow({ piece, wide }: { piece: Piece; wide?: RefObject<HTMLDivElement | null> }) {
  return (
    <section aria-label={piece.name} className="flex flex-col gap-2">
      <h2 className="text-heading font-semibold">{piece.name}</h2>
      <div className="flex min-w-0 items-start gap-5">
        <div className="w-[420px] flex-none rounded-panel bg-surface p-4 shadow-panel">{piece.render(true)}</div>
        <div ref={wide} className="min-w-0 flex-1 rounded-panel bg-surface p-5 shadow-panel">
          {piece.render(false)}
        </div>
      </div>
    </section>
  );
}

function KeyFigures({ step, narrow }: { step: Step; narrow: boolean }) {
  return (
    <FigureBand
      step={step}
      figures={([
        { label: "Einnahmen", value: euros(2613860, true), change: { text: "+8,1 %", tone: "better" }, note: "zu 2025", course: INCOME },
        { label: "Ausgaben", value: euros(1674640), change: { text: "+3,1 %", tone: "worse" }, note: "zu 2025", course: SPENDING.map((parts) => parts.reduce((a, b) => a + b, 0)) },
        { label: "Kontostand", value: euros(1231300), change: { text: "+8.190 €", tone: "better" }, note: "seit Januar", course: BALANCE },
      ] satisfies KeyFigure[]).slice(0, narrow ? 2 : 3)}
    />
  );
}

function RecurringRows() {
  return (
    <div className="flex flex-col gap-2">
      {[
        { name: "Musik", states: MUSIC, cents: 1199 },
        { name: "Strom", states: POWER, cents: 8500 },
      ].map((row) => (
        <div key={row.name} className="grid grid-cols-[7rem_minmax(0,1fr)_6rem] items-center gap-3">
          <span className="text-small">{row.name}</span>
          <MonthDots title={row.name} months={YEAR.map((label, at) => ({ label, state: row.states[at] ?? "none", cents: row.states[at] === "open" ? null : row.cents }))} />
          <span className="text-right text-small tabular-nums">{euros(row.cents)}</span>
        </div>
      ))}
      <MonthDotsLegend />
    </div>
  );
}
