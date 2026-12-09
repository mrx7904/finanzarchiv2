import { type Args, euroText } from "../mockArchive";

export const taxesAnswers: Record<string, (args: Args) => unknown> = {
  tax_years: () => [2026, 2025],
  tax_categories: () => [{ key: "arbeitsmittel", label: "Arbeitsmittel", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Arbeitsmittel" }, { key: "fortbildung", label: "Fortbildung und Studium", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Fortbildungskosten" }],
  // 2026 as the drafts show it, with the two lump sums and eleven documents; 2024 holds none.
  tax_year: (args) => {
    const year = Number(args?.year ?? 2026);
    const entries = (TAX_ROWS[year] ?? []).map((row) => taxEntry(year, row)).sort((a, b) => a.day.localeCompare(b.day));
    const sections = taxSections(entries);
    const values = year >= 2023 && year <= 2026;
    const rate = year === 2026 ? 38 : 30;
    const commute = values && year >= 2025 ? { km: 18, days: 150, firstKm: 18, firstRate: amountOf(rate), restKm: 0, restRate: amountOf(38), full: amountOf(18 * 150 * rate), cap: null, employer: amountOf(12000), result: amountOf(18 * 150 * rate - 12000), oneRate: true, ratesAlike: rate === 38 } : null;
    const homeoffice = values && year >= 2025 ? { days: 60, perDay: amountOf(600), full: amountOf(36000), max: amountOf(126000), result: amountOf(36000), capped: false } : null;
    const sum = (group: string) => sections.filter((one) => one.category.group === group).reduce((total, one) => total + one.counted.cents, 0);
    const werbungskosten = sum("Werbungskosten") + (commute?.result.cents ?? 0) + (homeoffice?.result.cents ?? 0);
    const months = taxMonths(entries);
    return withShown({
      year, notice: "Keine Steuerberatung, bitte alles selbst prüfen.", valuesSource: values ? (year === 2026 ? "Steueränderungsgesetz 2025, Stand 31.10.2026" : "geprüft am 31.10.2026") : null,
      profile: { commuteKm: commute ? 18 : 0, commuteDays: commute ? 150 : 0, ownCar: true, employerCommuteCents: commute ? 12000 : 0, homeofficeDays: commute ? 60 : 0 },
      sections, entfernungspauschale: commute?.result ?? null, homeoffice: homeoffice?.result ?? null, werbungskosten: amountOf(werbungskosten),
      pauschbetrag: values ? amountOf(123000) : null, abovePauschbetrag: values ? amountOf(Math.max(0, werbungskosten - 123000)) : null, belowPauschbetrag: values ? amountOf(Math.max(0, 123000 - werbungskosten)) : null,
      erstausbildung: amountOf(0), haushaltReduction: values ? amountOf(Math.round(sum("Haushaltsnahe Dienstleistungen (§ 35a)") / 5)) : null, handwerkerReduction: values ? amountOf(Math.round(sum("Handwerkerleistungen (§ 35a)") / 5)) : null,
      groups: [...new Set(sections.map((one) => one.category.group))].map((group) => ({ group, heading: group === "Werbungskosten" ? "Anlage N · Werbungskosten" : group, counted: amountOf(group === "Werbungskosten" ? werbungskosten : sum(group)) })),
      commute, homeofficeParts: homeoffice, months, byDay: entries,
    });
  },
  tax_beside: () => {
    const amount = (cents: number) => ({ cents, text: `${(cents / 100).toFixed(2).replace(".", ",")} €` });
    const line = (kind: string, label: string, earlier: number, later: number) => ({ kind, label, earlier: amount(earlier), later: amount(later), difference: later === earlier ? null : { cents: later - earlier, text: `${later > earlier ? "+" : ""}${((later - earlier) / 100).toFixed(2).replace(".", ",")} €` } });
    return {
      earlier: 2025, later: 2026, running: "2026-12-01",
      lines: [
        line("group", "Werbungskosten", 201999, 224530), line("section", "Entfernungspauschale", 69000, 90600), line("section", "Homeoffice-Pauschale", 36000, 36000), line("section", "Arbeitsmittel", 53999, 41290), line("section", "Fortbildung und Studium", 48000, 48000), line("section", "Fachliteratur", 0, 8640),
        line("group", "Sonderausgaben", 0, 22440), line("section", "Spende oder Mitgliedsbeitrag", 0, 15000), line("section", "Versicherung und Vorsorge", 0, 7440),
        line("group", "Haushaltsnahe Dienstleistungen (§ 35a)", 0, 6800), line("section", "Haushaltsnahe Dienstleistung", 0, 6800),
        line("group", "Handwerkerleistungen (§ 35a)", 29000, 31000), line("section", "Handwerkerleistung", 29000, 31000),
      ],
      alone: [{ label: "Fachliteratur", has: 2026, lacks: 2025, last: "2026-02-11" }, { label: "Spende oder Mitgliedsbeitrag", has: 2026, lacks: 2025, last: "2026-12-12" }],
    };
  },
  set_tax_profile: () => null,
  assign_tax: () => null,
  unassign_tax: () => null,
  tax_rules: () => [{ id: 1, party: 3, partyName: "Beispiel Hochschule", category: "fortbildung", sharePercent: 100, refunded: "2/3", from: "2023-10-01", until: null, period: "ab 01.10.2023", withBookings: false, entries: 4 }],
  tax_sender_of: () => ({ party: 3, name: "Beispiel Hochschule" }),
  // As the core: a "bis" before its "von" is refused.
  tax_rule_preview: (args) => {
    const input = args?.input as { from?: string; until?: string } | undefined;
    if (input?.from && input.until && input.until < input.from) throw { kind: "refused", message: "„Bis“ liegt vor „Von“." };
    return { found: 4, gross: { cents: 576000, text: "5.760,00 €" }, taken: 4, counted: { cents: 192000, text: "1.920,00 €" }, leftOut: 0 };
  },
  save_tax_rule: () => ({ found: 4, gross: { cents: 576000, text: "5.760,00 €" }, taken: 4, counted: { cents: 192000, text: "1.920,00 €" }, leftOut: 0 }),
  remove_tax_rule: () => null,
  export_tax_year: () => ({ status: "notEmpty" }),
  export_tax_year_anyway: () => ({ status: "written", line: "Steuern 2026.csv und 2 Dokumente geschrieben" }),
};

type TaxCategory = { label: string; group: string; elster: string };

const TAX_CATEGORIES: Record<string, TaxCategory> = {
  arbeitsmittel: { label: "Arbeitsmittel", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Arbeitsmittel" },
  fortbildung: { label: "Fortbildung und Studium", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Fortbildungskosten" },
  fachliteratur: { label: "Fachliteratur", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Arbeitsmittel" },
  spende: { label: "Spende oder Mitgliedsbeitrag", group: "Sonderausgaben", elster: "Anlage Sonderausgaben · Zuwendungen" },
  vorsorge: { label: "Versicherung und Vorsorge", group: "Sonderausgaben", elster: "Anlage Vorsorgeaufwand" },
  handwerker: { label: "Handwerkerleistung", group: "Handwerkerleistungen (§ 35a)", elster: "Anlage Haushaltsnahe Aufwendungen · Handwerkerleistungen" },
  haushaltsnah: { label: "Haushaltsnahe Dienstleistung", group: "Haushaltsnahe Dienstleistungen (§ 35a)", elster: "Anlage Haushaltsnahe Aufwendungen · Haushaltsnahe Dienstleistungen" },
};

/**
 * One document of a tax year. `day` is the month and day it was paid, `share` the percent of it for the taxes,
 * `labour` the part of a craftsman's bill that is work, `invoice` that the year is the one of the invoice since no
 * payment was found.
 */
type TaxRow = { document: number; label: string; day: string; key: string; gross: number; share: number; refunded: number; labour: number | null; invoice: boolean };

const TAX_ROWS: Record<number, TaxRow[]> = {
  2026: [
    { document: 1, label: "Rechnung Monitor", day: "03-14", key: "arbeitsmittel", gross: 28900, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 2, label: "Rechnung Tastatur", day: "05-02", key: "arbeitsmittel", gross: 7990, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 3, label: "Rechnung Bürostuhl", day: "09-19", key: "arbeitsmittel", gross: 22000, share: 20, refunded: 0, labour: null, invoice: false },
    { document: 4, label: "Studiengebühr Wintersemester", day: "10-01", key: "fortbildung", gross: 144000, share: 100, refunded: 96000, labour: null, invoice: false },
    { document: 5, label: "Fachbuch Datenbanken", day: "02-11", key: "fachliteratur", gross: 4990, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 6, label: "Zeitschrift, Jahresabo", day: "01-03", key: "fachliteratur", gross: 3650, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 7, label: "Spende Tierheim", day: "12-12", key: "spende", gross: 10000, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 8, label: "Mitgliedsbeitrag Förderverein", day: "01-15", key: "spende", gross: 5000, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 9, label: "Beitragsbescheid Haftpflicht", day: "01-15", key: "vorsorge", gross: 7440, share: 100, refunded: 0, labour: null, invoice: false },
    { document: 10, label: "Rechnung Heizungswartung", day: "11-08", key: "handwerker", gross: 52000, share: 100, refunded: 0, labour: 31000, invoice: true },
    { document: 11, label: "Rechnung Schornsteinfeger", day: "10-14", key: "haushaltsnah", gross: 6800, share: 100, refunded: 0, labour: null, invoice: false },
  ],
  2025: [
    { document: 21, label: "Rechnung Laptop", day: "04-02", key: "arbeitsmittel", gross: 89999, share: 60, refunded: 0, labour: null, invoice: false },
    { document: 22, label: "Studiengebühr Sommersemester", day: "04-01", key: "fortbildung", gross: 144000, share: 100, refunded: 96000, labour: null, invoice: false },
    { document: 23, label: "Rechnung Heizungswartung", day: "11-20", key: "handwerker", gross: 48000, share: 100, refunded: 0, labour: 29000, invoice: false },
  ],
};

const amountOf = (cents: number) => ({ cents, text: euroText(cents) });

function taxEntry(year: number, { document, label, day, key, gross, share, refunded, labour, invoice }: TaxRow) {
  const counted = key === "handwerker" ? Math.round((Math.max(0, Math.min(labour ?? 0, gross) - refunded) * share) / 100) : Math.round((Math.max(0, gross - refunded) * share) / 100);
  return {
    document, booking: null, label, day: `${year}-${day}`, gross: amountOf(gross), counted: amountOf(counted),
    notes: invoice ? ["Jahr nach Rechnungsdatum, keine Zahlung gefunden"] : [], category: key,
    reckoning: { kind: key === "handwerker" ? (labour === null ? "noLabour" : "labour") : "amount", gross: amountOf(gross), refunded: amountOf(refunded), labour: labour === null ? null : amountOf(Math.min(labour, gross)), sharePercent: share },
    madeAt: `${year}-10-02`,
    rule: key === "fortbildung" ? { id: 1, why: "Alle von Beispiel Hochschule, ab 01.10.2023" } : null,
  };
}

type TaxEntry = ReturnType<typeof taxEntry>;

function taxSections(entries: TaxEntry[]) {
  return Object.entries(TAX_CATEGORIES).flatMap(([key, { label, group, elster }]) => {
    const own = entries.filter((one) => one.category === key);
    if (own.length === 0) return [];
    return [{ category: { key, label, group, elster }, entries: own, counted: amountOf(own.reduce((sum, one) => sum + one.counted.cents, 0)) }];
  });
}

function taxMonths(entries: TaxEntry[]) {
  return Array.from({ length: 12 }, (_, at) => {
    const own = entries.filter((one) => Number(one.day.slice(5, 7)) === at + 1);
    return { month: at + 1, count: own.length, gross: amountOf(own.reduce((total, one) => total + one.gross.cents, 0)), fromInvoice: own.filter((one) => one.notes.length > 0).length };
  });
}

type Amount = { cents: number; text: string };
type MockYear = { year: number; pauschbetrag: Amount | null; abovePauschbetrag: Amount | null; belowPauschbetrag: Amount | null; entfernungspauschale: Amount | null; homeoffice: Amount | null; haushaltReduction: Amount | null; handwerkerReduction: Amount | null; sections: { category: { group: string; label: string }; counted: Amount }[]; groups: { group: string }[] };

/** The lump sums and reductions of each group, the parts of the bar and the words of the Pauschbetrag, as `taxes::shown` of the core gives them. */
function withShown<T extends MockYear>(row: T) {
  const more = (amount: Amount | null) => (amount && amount.cents > 0 ? amount : null);
  const lumpSums = [
    { kind: "commute", amount: more(row.entfernungspauschale) },
    { kind: "homeoffice", amount: more(row.homeoffice) },
  ].filter((lump) => lump.amount !== null);
  const reductionOf = (group: string) => (group.startsWith("Haushaltsnahe") ? more(row.haushaltReduction) : group.startsWith("Handwerker") ? more(row.handwerkerReduction) : null);
  const groups = row.groups.map((group) => ({ ...group, lumpSums: group.group === "Werbungskosten" ? lumpSums : [], reduction: reductionOf(group.group) }));
  const barParts = [
    ...lumpSums.map((lump) => ({ name: lump.kind === "commute" ? "Entfernung" : "Homeoffice", cents: lump.amount?.cents ?? 0 })),
    ...row.sections.filter((one) => one.category.group === "Werbungskosten" && one.counted.cents > 0).map((one) => ({ name: one.category.label, cents: one.counted.cents })),
  ];
  const above = more(row.abovePauschbetrag);
  const words = !row.pauschbetrag ? `Für ${row.year} ist kein Pauschbetrag hinterlegt` : above ? `${above.text} über dem Pauschbetrag` : `noch ${row.belowPauschbetrag?.text ?? ""} bis zum Pauschbetrag`;
  return { ...row, groups, barParts, pausch: { words, above: above !== null } };
}
