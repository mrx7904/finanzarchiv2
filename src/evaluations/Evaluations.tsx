import { useEffect, useState } from "react";
import { type BalanceDaysRow, type HintRow, commands } from "../bindings";
import type { BookingJump, EvaluationsPage } from "../navigation";
import { firstFailure } from "../answers";
import { BarActions, Button, EmptyState, Failure, LoadingRows, Segmented, atLeast, useViewStep } from "../ui";
import { Overview, type OverviewData } from "./Overview";
import { HintsPage, SalaryPage } from "./Pages";

// "Auswertungen" (#38): the year the owner picks, drawn in the step its room gives (#86, Overview.tsx), and the pages
// "Gehalt" and "Spartipps" (#65). This loads what the steps show, the Overview draws it.

/** `failure`: what of the parts beside the year did not load, so a missing figure is not read as a zero (#59). */
type Loaded = Omit<OverviewData, "year" | "history"> & { failure: string | null };

export function Evaluations({
  year: wanted,
  page,
  onPage,
  onOpenDocument,
  onYear,
  onBookings,
  onRecurring,
  onBooking,
}: {
  year: number | null;
  page?: EvaluationsPage;
  onPage: (page: EvaluationsPage) => void;
  onOpenDocument: (document: number) => void;
  onYear: (year: number) => void;
  onBookings: (filter: BookingJump) => void;
  onRecurring: () => void;
  onBooking: (booking: number) => void;
}) {
  const [years, setYears] = useState<number[] | null>(null);
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    void commands.evaluationYears().then((result) => {
      if (result.status === "ok") setYears(result.data);
      else setFailed(result.error.message);
    });
  }, []);
  const year = wanted ?? years?.[0] ?? null;
  useEffect(() => {
    if (year === null || page) return;
    setLoaded(null);
    let current = true;
    // failure: the steps of the year fail the page, a part beside them shows its message over the figures (`firstFailure`).
    void Promise.all([commands.evaluationSteps(year), commands.evaluationYear(year), commands.salaryYears(), commands.listRecurring(), commands.listHints(), commands.balanceDays(`${year}-01-01`, `${year}-12-31`)]).then(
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
          salary: salary.status === "ok" ? (salary.data.find((one) => one.year === year) ?? null) : null,
          recurring: recurring.status === "ok" ? recurring.data : [],
          hints: hints.status === "ok" ? hints.data : [],
          days: days.status === "ok" ? days.data : null,
          failure: firstFailure(salary, recurring, hints, days),
        });
      },
    );
    return () => {
      current = false;
    };
  }, [year, page]);
  // The balance over five years stands only at XL, so it is asked only there.
  const step = useViewStep();
  const oldest = loaded?.steps.years.at(-1)?.year ?? null;
  const [history, setHistory] = useState<BalanceDaysRow | null>(null);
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

  const bar = years && years.length > 1 && (
    <BarActions>
      <Segmented label="Jahr" value={String(year)} onChange={(value) => onYear(Number(value))} options={years.slice(0, 5).map((one) => ({ value: String(one), label: String(one) }))} />
    </BarActions>
  );
  if (failed) {
    return (
      <div className="flex flex-col items-start gap-3 px-6 pt-6">
        <p className="text-danger">{failed}</p>
        <Button onClick={() => window.location.reload()}>Erneut versuchen</Button>
      </div>
    );
  }
  if (years !== null && years.length === 0) {
    return (
      <div className="flex flex-1 items-center justify-center">
        <EmptyState icon="scale" title="Noch keine Buchungen" hint="Die Auswertungen entstehen aus den Kontoauszügen." />
      </div>
    );
  }
  const hintBookings = (hint: HintRow) => onBookings({ bookings: hint.bookings, label: hint.subject });
  if (page === "spartipps") return <HintsPage onBookings={hintBookings} />;
  if (page === "gehalt" && year !== null)
    return (
      <>
        {bar}
        <SalaryPage year={year} onOpenDocument={onOpenDocument} onBooking={onBooking} />
      </>
    );
  if (!loaded || year === null) {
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
      <Overview
        step={step}
        data={{ ...loaded, year, history }}
        onBookings={onBookings}
        onBooking={onBooking}
        onRecurring={onRecurring}
        onSalary={() => onPage("gehalt")}
        onHints={() => onPage("spartipps")}
        onHint={hintBookings}
      />
    </>
  );
}
