import { useEffect, useState } from "react";
import { type BalanceDaysRow, type HintRow, commands } from "../bindings";
import type { BookingJump, EvaluationsPage } from "../navigation";
import { firstFailure } from "../answers";
import { BarActions, Button, ChooseField, EmptyState, Failure, LoadingRows, Switch, atLeast, readChoice, readFlag, useViewStep, writeLayout, type Step } from "../ui";
import { localDay } from "../ui/day";
import { Overview, type OverviewData } from "./Overview";
import { HintsPage, SalaryPage } from "./Pages";
import { type Months, keptMonths, lastDay, monthName, monthOptions, withFrom, withTo, yearMonths } from "./period";

// "Auswertungen": the year the owner picks, or with the switch "Zeitraum" the months from one to another, drawn in the
// step its room gives (Overview.tsx), and the pages "Gehalt" and "Spartipps". This loads what the steps show, the
// Overview draws it.

/** `failure`: what of the parts beside the period did not load, so a missing figure is not read as a zero. */
type Loaded = Omit<OverviewData, "months" | "history"> & { failure: string | null };

type EvaluationsProps = {
  year: number | null;
  page?: EvaluationsPage;
  onPage: (page: EvaluationsPage) => void;
  onOpenDocument: (document: number) => void;
  onYear: (year: number) => void;
  onBookings: (filter: BookingJump) => void;
  onRecurring: () => void;
  onBooking: (booking: number) => void;
};

export function Evaluations({ year: wanted, page, onPage, onOpenDocument, onYear, onBookings, onRecurring, onBooking }: EvaluationsProps) {
  const [failed, setFailed] = useState<string | null>(null);
  /** "Erneut versuchen" asks for the years and the period again, and its failure clears. */
  const [attempt, setAttempt] = useState(0);
  const years = useYears(attempt, setFailed);
  const choice = useSpan(years);
  const year = wanted ?? years?.[0] ?? null;
  const months: Months | null = choice.spanOn ? choice.span : year === null ? null : yearMonths(year);
  const step = useViewStep();
  const { loaded, history } = useOverviewData({ months, page, attempt, step }, setFailed);

  const bar = years && years.length > 0 && year !== null && <PeriodBar choice={choice} years={years} year={year} onYear={onYear} />;
  if (failed) return retryScreen(failed, () => {
    setFailed(null);
    setAttempt((before) => before + 1);
  });
  if (years !== null && years.length === 0) {
    return (
      <div className="flex flex-1 items-center justify-center">
        <EmptyState icon="scale" title="Noch keine Buchungen" hint="Die Auswertungen entstehen aus den Kontoauszügen." />
      </div>
    );
  }
  const openHint = (hint: HintRow) => onBookings({ bookings: hint.bookings, label: hint.subject });
  if (page === "spartipps") return <HintsPage onBookings={openHint} />;
  if (page === "gehalt" && months !== null)
    return (
      <>
        {bar}
        <SalaryPage months={months} onOpenDocument={onOpenDocument} onBooking={onBooking} />
      </>
    );
  if (!loaded || months === null) {
    return (
      <>
        {bar}
        <div className="w-full max-w-(--row-most) px-6 pt-6">
          <LoadingRows loading rows={6} />
        </div>
      </>
    );
  }
  return (
    <>
      {bar}
      <Failure text={loaded.failure} />
      <Overview step={step} data={{ ...loaded, months, history }} onBookings={onBookings} onBooking={onBooking} onRecurring={onRecurring} onSalary={() => onPage("gehalt")} onHints={() => onPage("spartipps")} onHint={openHint} />
    </>
  );
}

function useYears(attempt: number, setFailed: (failure: string) => void) {
  const [years, setYears] = useState<number[] | null>(null);
  useEffect(() => {
    void commands.evaluationYears().then((result) => {
      if (result.status === "ok") setYears(result.data);
      else setFailed(result.error.message);
    });
  }, [attempt]);
  return years;
}

/**
 * The switch and the months stay on the computer, the year only while the app runs, so a restart opens the newest year
 * (knowledge/decision-evaluations.md, "Years and periods").
 */
function useSpan(years: number[] | null) {
  const [spanOn, setSpanOn] = useState(() => readFlag("evaluations.period", false));
  const [chosenMonths, setChosenMonths] = useState<Months | null>(null);
  const options = years ? monthOptions(years, localDay(new Date())) : [];
  const span = chosenMonths ?? keptMonths(options, readChoice("evaluations.from", options, ""), readChoice("evaluations.to", options, ""));
  const keepSpanOn = (on: boolean) => {
    setSpanOn(on);
    writeLayout("evaluations.period", on ? true : null);
  };
  const keepMonths = (next: Months) => {
    setChosenMonths(next);
    writeLayout("evaluations.from", next.from);
    writeLayout("evaluations.to", next.to);
  };
  return { spanOn, keepSpanOn, span, keepMonths, options };
}

/** The steps of the period with the parts beside them, and at XL the balance over five years, which only XL shows. */
function useOverviewData({ months, page, attempt, step }: { months: Months | null; page?: EvaluationsPage; attempt: number; step: Step }, setFailed: (failure: string | null) => void) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [history, setHistory] = useState<BalanceDaysRow | null>(null);
  const from = months?.from ?? null;
  const to = months?.to ?? null;
  useEffect(() => {
    if (from === null || to === null || page) return;
    setLoaded(null);
    setFailed(null);
    setHistory(null);
    let current = true;
    // failure: the steps of the period fail the page, a part beside them shows its message over the figures (`firstFailure`).
    void Promise.all([commands.evaluationSteps(from, to), commands.evaluationPeriod(from, to), commands.salaryPeriod(from, to), commands.listRecurring(), commands.listHints(), commands.balanceDays(`${from}-01`, lastDay(to))]).then(
      ([steps, row, salary, recurring, hints, days]) => {
        if (!current) return;
        if (steps.status !== "ok") {
          setFailed(steps.error.message);
          return;
        }
        if (row.status !== "ok") {
          setFailed(row.error.message);
          return;
        }
        setLoaded({
          steps: steps.data,
          row: row.data,
          salary: salary.status === "ok" ? salary.data : null,
          recurring: recurring.status === "ok" ? recurring.data.payments : [],
          hints: hints.status === "ok" ? hints.data : [],
          days: days.status === "ok" ? days.data : null,
          failure: firstFailure(salary, recurring, hints, days),
        });
      },
    );
    return () => {
      current = false;
    };
  }, [from, to, page, attempt]);
  const oldest = loaded?.steps.years.at(-1)?.year ?? null;
  useEffect(() => {
    if (!atLeast(step, "XL") || oldest === null || !loaded) return;
    let current = true;
    // failure: the block of five years shows an empty line, the figures beside it stay.
    void commands.balanceDays(`${oldest}-01-01`, loaded.steps.figures.to).then((result) => {
      if (current) setHistory(result.status === "ok" ? result.data : null);
    });
    return () => {
      current = false;
    };
  }, [step, oldest, loaded]);
  return { loaded, history };
}

type BarProps = { choice: ReturnType<typeof useSpan>; years: number[]; year: number; onYear: (year: number) => void };

/**
 * The fields first and the switch last, so the switch stays under the pointer while the fields beside it change, and
 * the bar ends with it where the panels end.
 */
function PeriodBar({ choice, years, year, onYear }: BarProps) {
  const { spanOn, span, options } = choice;
  const monthChoices = options.map((one) => ({ value: one, label: monthName(one) }));
  return (
    <BarActions>
      {spanOn && span ? (
        <>
          <ChooseField label="Von" hideLabel className="w-44" value={span.from} options={monthChoices} onChange={(value) => choice.keepMonths(withFrom(span, value))} />
          <span className="text-body text-fg-muted">bis</span>
          <ChooseField label="Bis" hideLabel className="w-44" value={span.to} options={monthChoices} onChange={(value) => choice.keepMonths(withTo(span, value))} />
        </>
      ) : (
        <ChooseField label="Jahr" hideLabel className="w-28" value={String(year)} options={years.map((one) => ({ value: String(one), label: String(one) }))} onChange={(value) => onYear(Number(value))} />
      )}
      <span className="ml-2 flex">
        <Switch label="Zeitraum" checked={spanOn} onChange={choice.keepSpanOn} />
      </span>
    </BarActions>
  );
}

/** Called as a function, so the element stays the one React keeps when the view comes back from a failure. */
function retryScreen(failed: string, onRetry: () => void) {
  return (
    <div className="flex flex-col items-start gap-3 px-6 pt-6">
      <p className="text-danger">{failed}</p>
      <Button onClick={onRetry}>Erneut versuchen</Button>
    </div>
  );
}
