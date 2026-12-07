import { monthName } from "./period";

/** "Januar 2026" of a month `YYYY-MM`, the month of a payslip. */
export function salaryMonthLabel(month: string): string {
  return monthName(month);
}

/** "1 Monat fehlt", "3 Monate fehlen": the payslips missing in a period. */
export function missingMonths(count: number): string {
  return `${count} ${count === 1 ? "Monat fehlt" : "Monate fehlen"}`;
}
