import { useCallback, useEffect, useState } from "react";
import { type DocumentDetail_Serialize as DocumentDetail, type TaxBesideRow_Serialize as TaxBesideRow, type TaxEntryRow_Serialize as TaxEntryRow, type TaxSectionRow_Serialize as TaxSectionRow, type TaxYearRow_Serialize as TaxYearRow, commands } from "../bindings";

const YEARS_OFFERED = 5;

/** The year the address names in the dev build, so the check of the views opens another year, else the running one. */
export function initialYear(): number {
  return import.meta.env.DEV && new URLSearchParams(window.location.search).has("year") ? Number(new URLSearchParams(window.location.search).get("year")) : new Date().getFullYear();
}

/** The years offered, the chosen year with its sections, the year beside the next one from L on, and what failed. */
export function useTaxYear(year: number, large: boolean) {
  const [years, setYears] = useState<number[] | null>(null);
  const [row, setRow] = useState<TaxYearRow | null>(null);
  const [beside, setBeside] = useState<TaxBesideRow | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const load = useCallback(async (which: number) => {
    const result = await commands.taxYear(which);
    if (result.status === "ok") setRow(result.data);
    setFailure(result.status === "error" ? result.error.message : null);
  }, []);
  useEffect(() => {
    void commands.taxYears().then((result) => {
      // A failure leaves the running year and the one before, the year itself says what failed.
      if (result.status === "error") setFailure(result.error.message);
      const listed = result.status === "ok" ? result.data : [];
      const now = new Date().getFullYear();
      setYears([...new Set([now, now - 1, ...listed, year])].sort((a, b) => b - a).slice(0, YEARS_OFFERED));
    });
  }, [year]);
  useEffect(() => {
    setRow(null);
    void load(year);
  }, [year, load]);
  useEffect(() => {
    if (!large) return;
    // failure: the year beside the next one says it could not be shown, the rest of the view stands.
    void commands.taxBeside(year).then((result) => setBeside(result.status === "ok" ? result.data : null));
  }, [year, large, row]);
  return { years, row, beside, failure, reload: () => void load(year) };
}

/**
 * The section and the entry chosen by their keys, and a month of "Wann bezahlt wurde": its entries are marked in the
 * year and stand alone in the table by day. A new year forgets all three.
 */
export function useTaxChoice(year: number) {
  const [chosenSection, setChosenSection] = useState<string | null>(null);
  const [chosenEntry, setChosenEntry] = useState<string | null>(null);
  const [paidMonth, setPaidMonth] = useState<number | null>(null);
  useEffect(() => {
    setChosenSection(null);
    setChosenEntry(null);
    setPaidMonth(null);
  }, [year]);
  const choose = (entry: TaxEntryRow) => {
    setChosenEntry(entryKey(entry));
    setChosenSection(entry.category);
  };
  const chooseSection = (section: TaxSectionRow) => {
    setChosenSection(section.category.key);
    setChosenEntry(section.entries[0] ? entryKey(section.entries[0]) : null);
  };
  return { chosenSection, chosenEntry, paidMonth, setPaidMonth, choose, chooseSection };
}

/** The detail of the chosen document from M on: `undefined` while it loads, `null` when there is none. */
export function useEntryDetail(wide: boolean, document: number | null | undefined): DocumentDetail | null | undefined {
  const [detail, setDetail] = useState<DocumentDetail | null | undefined>(null);
  useEffect(() => {
    if (!wide || document == null) {
      setDetail(null);
      return;
    }
    let current = true;
    setDetail(undefined);
    // failure: the page and "Bezahlt mit" stay away, what counts stands from the year itself.
    void commands.documentDetail(document).then((result) => current && setDetail(result.status === "ok" ? result.data : null));
    return () => {
      current = false;
    };
  }, [wide, document]);
  return detail;
}

/** The section shown, the first while none is chosen, and the entry shown with the section it counts in. */
export function chosenOfYear(row: TaxYearRow | null, chosenSection: string | null, chosenEntry: string | null) {
  const sections = row?.sections ?? [];
  const section = sections.find((one) => one.category.key === chosenSection) ?? sections[0];
  const entries = sections.flatMap((one) => one.entries);
  const entry = section?.entries.find((one) => entryKey(one) === chosenEntry) ?? entries.find((one) => entryKey(one) === chosenEntry) ?? section?.entries[0];
  const entrySection = sections.find((one) => one.entries.some((other) => entry && entryKey(other) === entryKey(entry)));
  return { sections, section, entries, entry, entrySection };
}

export const entryKey = (entry: TaxEntryRow) => `${entry.document ?? ""}-${entry.booking ?? ""}`;
export const isWorkSection = (section: TaxSectionRow | undefined) => section?.category.group === "Werbungskosten";
export const documentsWord = (count: number) => `${count} ${count === 1 ? "Beleg" : "Belege"}`;
