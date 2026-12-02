import { describe, expect, it } from "vitest";
import { RANGE, folderCounts, countsLine, dayOf, inPeriod, kindsOf, marked, periodOptions, sortRows, downloadsLine, filterRows, formatDay, mailParts, mailboxLine, orderCountsLine, orderState, ordersLine, kindLabel, rowDetail, rowMark, rowState, textStateLabel, filingLine, stateLabel, documentColumns, deleteConsequences } from "./describe";

describe("the list of documents", () => {
  it("names every kind in German", () => {
    expect(kindLabel("invoice")).toBe("Rechnung");
    expect(kindLabel("payslip")).toBe("Gehaltsabrechnung");
    expect(kindLabel("receipt")).toBe("Zahlungsbeleg");
    expect(kindLabel("statement")).toBe("Kontoauszug");
    expect(kindLabel("other")).toBe("Sonstiges");
    expect(kindLabel("payroll")).toBe("Lohnunterlage");
    expect(kindLabel("delivery")).toBe("Lieferschein oder Bestellung");
    expect(kindLabel("notice")).toBe("Bescheid");
    expect(kindLabel("contract")).toBe("Vertrag oder Versicherung");
    expect(kindLabel("unknown")).toBe("Art offen");
    expect(kindLabel("something new")).toBe("Art offen");
  });

  it("shows the day of import in German order", () => {
    expect(formatDay("2026-03-05T12:00:00Z")).toBe("05.03.2026");
  });

  it("says what the intake found in the file", () => {
    expect(textStateLabel("text", 3)).toBe("3 Seiten, Text erkannt");
    expect(textStateLabel("text", 1)).toBe("1 Seite, Text erkannt");
    expect(textStateLabel("scan", 2)).toBe("2 Seiten, Scan ohne Text, wird als Bild gelesen");
    expect(textStateLabel("image", null)).toBe("Bild, wird als Bild gelesen");
    expect(textStateLabel(null, 1)).toBe("1 Seite, noch nicht gelesen");
  });
});

describe("the filing of #16", () => {
  it("says where a document stands", () => {
    expect(stateLabel("filed")).toBe("abgelegt");
    expect(stateLabel("waiting")).toBe("wartet auf dich");
    expect(stateLabel("open")).toBe("noch nicht geprüft");
    expect(stateLabel("held")).toBe("zurückgehalten");
    expect(textStateLabel("table", null)).toBe("Tabelle (CSV-Export der Bank)");
  });

  it("names the rule that filed it and when", () => {
    expect(filingLine("filed", "file.checks-passed:1", "2026-11-26T08:00:00Z")).toBe("Von selbst abgelegt am 26.11.2026, alle Prüfungen bestanden.");
    expect(filingLine("filed", "file.statement:1", "2026-11-26T08:00:00Z")).toBe("Als Kontoauszug abgelegt am 26.11.2026.");
    expect(filingLine("waiting", null, null)).toBe("Wartet auf dich, weil:");
  });
});

describe("the downloads of #28", () => {
  it("says what they gave", () => {
    expect(downloadsLine({ on: false, taken: 0, leftOut: 0, lying: 0 })).toMatch(/^Eingeschaltet nimmt/);
    expect(downloadsLine({ on: true, taken: 3, leftOut: 12, lying: 40 })).toBe("3 übernommen, 12 ausgelassen, 40 lagen schon da.");
    expect(downloadsLine({ on: true, taken: 1, leftOut: 0, lying: 0 })).toBe("1 übernommen, 0 ausgelassen.");
  });
});

describe("the mailboxes of #29", () => {
  it("says why a login failed, or when it worked", () => {
    const none = { readAt: null, looked: 0, taken: 0 };
    expect(mailboxLine({ ...none, checkedAt: "2026-11-26T10:00:00Z", problem: "Gmail hat die Anmeldung abgelehnt." })).toBe("Gmail hat die Anmeldung abgelehnt.");
    expect(mailboxLine({ ...none, checkedAt: "2026-11-26T10:00:00Z", problem: null })).toBe("Nur lesend angemeldet, wird gleich gelesen.");
    expect(mailboxLine({ ...none, checkedAt: null, problem: null })).toBe("Noch nicht geprüft.");
    expect(mailboxLine({ checkedAt: null, problem: null, readAt: "2026-11-26T10:00:00Z", looked: 412, taken: 9 })).toBe(
      `Nur lesend, zuletzt gelesen am ${formatDay("2026-11-26T10:00:00Z")}: 412 Mails angesehen, 9 mit Beleg.`,
    );
    expect(mailboxLine({ checkedAt: null, problem: null, readAt: "2026-11-26T10:00:00Z", looked: 1, taken: 0 })).toContain("1 Mail angesehen");
  });
});

describe("a mail kept as its text, #31", () => {
  it("splits its head from its text", () => {
    const { head, body } = mailParts("Von: Beispiel GmbH <info@example.com>\nBetreff: Ihre Rechnung: R-7\n\nGesamt 23,80 €\nDanke\n");
    expect(head).toEqual([
      ["Von", "Beispiel GmbH <info@example.com>"],
      ["Betreff", "Ihre Rechnung: R-7"],
    ]);
    expect(body).toBe("Gesamt 23,80 €\nDanke");
    expect(textStateLabel("mail", null)).toBe("Text einer Mail");
  });
});

describe("the orders of #32", () => {
  it("says how many wait for their invoice", () => {
    expect(ordersLine([])).toMatch(/^Bestellungen, die/);
    expect(ordersLine([{ invoice: 3 }, { invoice: 4 }])).toBe("Jede der 2 Bestellungen hat ihre Rechnung.");
    expect(ordersLine([{ invoice: 3 }, { invoice: null }])).toMatch(/^1 Bestellung wartet auf die Rechnung\./);
    expect(ordersLine([{}, { invoice: null }])).toMatch(/^2 Bestellungen warten/);
  });
});

describe("a row of Dokumente (#46)", () => {
  const row = (state: string, kind = "invoice", name = "Rechnung Beispiel Musik") => ({ state, kind, name, originalName: "r.pdf", importedAt: "2026-03-02T08:00:00Z" });
  it("says its state in the words of rule 11", () => {
    expect(rowState("filed")).toEqual({ tone: "ok", label: "bestätigt" });
    expect(rowState("waiting").label).toBe("prüfen");
    expect(rowState("held").label).toBe("prüfen");
    expect(rowState("open")).toEqual({ tone: "neutral", label: "läuft" });
  });
  it("has its kind and its own date as detail, never the day it came, and the counts say what waits (#120)", () => {
    expect(rowDetail({ ...row("filed", "statement"), day: "2025-02-28" })).toBe("Kontoauszug · 28.02.2025");
    expect(rowDetail(row("filed"))).toBe("Rechnung");
    expect(countsLine([row("filed"), row("waiting"), row("filed")])).toBe("3 Dokumente · 1 prüfen");
    expect(countsLine([row("filed")])).toBe("1 Dokument");
  });
  it("says paid, open or overdue of a filed invoice with its day (#63)", () => {
    const paid = { ...row("filed"), payment: "paid", paymentDay: "2026-03-10" };
    const open = { ...row("filed"), payment: "open", paymentDay: "2026-12-04" };
    const overdue = { ...row("filed"), payment: "overdue", paymentDay: "2026-10-31" };
    expect(rowMark(paid)).toEqual({ tone: "ok", label: "bezahlt" });
    expect(rowDetail(paid)).toBe("Rechnung · bezahlt am 10.03.2026");
    expect(rowDetail(open)).toBe("Rechnung · fällig am 04.12.2026");
    expect(rowMark(overdue)).toEqual({ tone: "danger", label: "überfällig" });
    expect(rowDetail(overdue)).toBe("Rechnung · fällig seit 31.10.2026");
    expect(rowMark({ ...row("waiting"), payment: "open", paymentDay: "2026-12-04" }).label).toBe("prüfen");
    expect(filterRows([paid, open, overdue], "", "", "überfällig")).toEqual([overdue]);
    expect(filterRows([paid, open, overdue], "", "", "offen")).toEqual([open]);
    expect(filterRows([paid, open, overdue], "", "", "bestätigt").length).toBe(3);
  });
  it("names the person who paid an invoice for the owner (#166)", () => {
    const byOther = { ...row("filed"), payment: "paid", paymentDay: "2026-06-28", paidBy: "Erika Beispiel" };
    expect(rowMark(byOther)).toEqual({ tone: "ok", label: "bezahlt" });
    expect(rowDetail(byOther)).toBe("Rechnung · bezahlt von Erika Beispiel");
    expect(filterRows([byOther], "", "", "überfällig")).toEqual([]);
  });

  it("names an account without statements and a credit note whose money came in (#167)", () => {
    const outside = { ...row("filed"), payment: "paid", paymentDay: "2026-03-02", paidOutside: true };
    expect(rowMark(outside)).toEqual({ tone: "ok", label: "bezahlt" });
    expect(rowDetail(outside)).toBe("Rechnung · bezahlt, Konto ohne Auszüge");
    expect(filterRows([outside], "", "", "offen")).toEqual([]);
    const credited = { ...row("filed"), payment: "credited", paymentDay: "2026-10-09" };
    expect(rowMark(credited)).toEqual({ tone: "ok", label: "erstattet" });
    expect(rowDetail(credited)).toBe("Rechnung · erstattet am 09.10.2026");
  });

  it("falls into a period from a day to a day, either end open (#62)", () => {
    const row = { day: "2026-03-15", importedAt: "2026-04-01T08:00:00Z" };
    expect(inPeriod(row, RANGE, "2026-03-01", "2026-03-31")).toBe(true);
    expect(inPeriod(row, RANGE, "2026-03-16", "")).toBe(false);
    expect(inPeriod(row, RANGE, "", "2026-03-15")).toBe(true);
    expect(inPeriod(row, RANGE, "", "")).toBe(true);
    expect(inPeriod({ day: null, importedAt: "2026-04-01T08:00:00Z" }, RANGE, "2026-04-01", "2026-04-01")).toBe(true);
  });

  it("counts what a watched folder took and left out (#78)", () => {
    expect(folderCounts({ taken: 0, leftOut: 0 })).toBe("");
    expect(folderCounts({ taken: 12, leftOut: 0 })).toBe("12 übernommen");
    expect(folderCounts({ taken: 1200, leftOut: 3 })).toBe("1.200 übernommen · 3 ausgelassen");
  });

  it("is left by a search, a kind and a state", () => {
    const rows = [row("filed"), row("waiting", "receipt", "Quittung Beispiel Markt"), row("filed", "statement", "Kontoauszug März")];
    expect(filterRows(rows, "beispiel", "", "").length).toBe(2);
    expect(filterRows(rows, "", "statement", "").map((r) => r.name)).toEqual(["Kontoauszug März"]);
    expect(filterRows(rows, "", "", "prüfen").map((r) => r.kind)).toEqual(["receipt"]);
  });
  it("an order is complete with an invoice or when it needs none", () => {
    expect(orderState({ invoice: 4, noInvoice: false }).label).toBe("vollständig");
    expect(orderState({ invoice: null, noInvoice: true }).label).toBe("vollständig");
    expect(orderState({ invoice: null, noInvoice: false })).toEqual({ tone: "danger", label: "fehlt" });
    expect(orderCountsLine([{ invoice: null, noInvoice: false }, { invoice: 1, noInvoice: false }])).toBe("2 Bestellungen · 1 fehlt");
  });
});

describe("finding and ordering documents (#62)", () => {
  const rows = [
    { name: "Rechnung Beispiel Musik", importedAt: "2026-03-05T08:00:00Z", day: "2026-03-02", cents: 11900, kind: "invoice" },
    { name: "Quittung Bäckerei", importedAt: "2026-03-09T08:00:00Z", day: null, cents: 320, kind: "receipt" },
    { name: "Abrechnung", importedAt: "2025-12-01T08:00:00Z", day: "2025-11-01", cents: null, kind: "mystery" },
  ];

  it("files a document under its own date, else the day it came, by year and month", () => {
    expect(dayOf(rows[1]!)).toBe("2026-03-09");
    expect(periodOptions(rows).map((option) => option.label)).toEqual(["2026", "März 2026", "2025", "November 2025"]);
    expect(rows.filter((row) => inPeriod(row, "2026-03")).length).toBe(2);
    expect(rows.filter((row) => inPeriod(row, "2025")).length).toBe(1);
    expect(rows.filter((row) => inPeriod(row, "")).length).toBe(3);
  });

  it("sorts by the newest, the date of the document, the name and the amount", () => {
    expect(sortRows(rows, "new").map((row) => row.name)).toEqual(["Quittung Bäckerei", "Rechnung Beispiel Musik", "Abrechnung"]);
    expect(sortRows(rows, "day").map((row) => row.name)).toEqual(["Quittung Bäckerei", "Rechnung Beispiel Musik", "Abrechnung"]);
    expect(sortRows(rows, "name").map((row) => row.name)).toEqual(["Abrechnung", "Quittung Bäckerei", "Rechnung Beispiel Musik"]);
    expect(sortRows(rows, "amount").map((row) => row.name)).toEqual(["Rechnung Beispiel Musik", "Quittung Bäckerei", "Abrechnung"]);
  });

  it("lists every kind the archive holds, an unknown one as Art offen", () => {
    expect(kindsOf(rows)).toEqual(["invoice", "receipt", "unknown"]);
  });

  it("marks the words of the search in the line, umlauts folded", () => {
    expect(marked("Bäckerei Müller", "muller")).toEqual([{ text: "Bäckerei ", hit: false }, { text: "Müller", hit: true }]);
    expect(marked("Pos. 1 Gitarrensaiten", "gitarre").filter((part) => part.hit).map((part) => part.text)).toEqual(["Gitarre"]);
  });
});

describe("the table of Dokumente (#88)", () => {
  it("shows a column only where the name keeps 280 px", () => {
    expect(documentColumns(280)).toEqual([]);
    expect(documentColumns(280 + 104 + 12)).toEqual(["state"]);
    expect(documentColumns(280 + 104 + 12 - 1)).toEqual([]);
    expect(documentColumns(600)).toEqual(["state", "day"]);
    expect(documentColumns(900)).toEqual(["state", "day", "amount", "kind"]);
    expect(documentColumns(1400)).toEqual(["state", "day", "amount", "kind", "sender", "paid"]);
  });
});

describe("deleteConsequences (#129)", () => {
  it("names the bookings of a statement as going", () => {
    expect(deleteConsequences(1, 1).goes).toContain("Die Buchungen des Kontoauszugs");
    expect(deleteConsequences(1, 1).stays).toEqual(["Die Datei im Papierkorb des Archivs"]);
    expect(deleteConsequences(3, 0).stays).toContain("Die Buchungen im Konto");
    const mixed = deleteConsequences(3, 2);
    expect(mixed.goes).toContain("Die Buchungen der 2 Kontoauszüge darunter");
    expect(mixed.stays).toContain("Die übrigen Buchungen im Konto, auch die, mit denen die anderen bezahlt wurden");
  });
});

describe("the local day (#140)", () => {
  it("dates a document of the night by the owner's day and writes a civil day as it is", () => {
    expect(dayOf({ importedAt: new Date(2026, 11, 2, 0, 30).toISOString() })).toBe("2026-12-02");
    expect(formatDay("2026-12-02")).toBe("02.12.2026");
  });
});
