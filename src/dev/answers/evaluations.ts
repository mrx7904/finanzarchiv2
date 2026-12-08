import { moneyAnswers } from "./money";
import { type Args, DAY_MS, euroText, MOCK_MONTH, MOCK_TODAY, mockDay, mockPeriod, mockWeeks } from "../mockArchive";

export const evaluationsAnswers: Record<string, (args: Args) => unknown> = {
  evaluation_years: () => [2026, 2025, 2024, 2023, 2022],
  // A year or any months up to the today of the stand-in, the 31 October 2026; a month after it has no bookings yet.
  // The same month of each year gives the same amounts.
  evaluation_steps: (args) => {
    const period = mockPeriod(args);
    const { keys, first, lastDay } = period;
    const last = keys.filter((key) => key <= MOCK_MONTH).length - 1;
    const names = ["Miete und Wohnen", "Lebensmittel", "Auto und Tanken", "Versicherungen", "Restaurant und Café"];
    const base = [78000, 33000, 18000, 10000, 9000, 6000];
    const ofYear = (at: number) => Number(keys[at]?.slice(5, 7) ?? 1) - 1;
    const wave = (at: number, row: number) => (at > last ? 0 : Math.round(base[row]! * (1 + (((ofYear(at) * 7 + row * 3) % 9) - 4) / 14)));
    const months = keys.map((_, at) => base.map((_, row) => wave(at, row)));
    const weeks = mockWeeks(first, lastDay).map(([from, to], at) => {
      const month = keys.indexOf(from.slice(0, 7));
      return { from, to, parts: base.map((_, row) => (month > last ? 0 : Math.round(wave(month, row) / 4.3 + ((at * 13 + row * 5) % 7) * 300 - (row === 0 ? (at % 4 === 0 ? -50000 : 19000) : 0)))).map((cents) => Math.max(0, cents)), income: month > last ? 0 : at % 4 === 3 ? 259440 : 0 };
    });
    const grid = [...names, "Freizeit", "Gesundheit", null].map((name, row) => ({ id: name ? row + 1 : null, name, months: keys.map((_, at) => (row < 5 ? wave(at, row) : at > last ? 0 : 1500 + ((ofYear(at) * 11 + row * 7) % 9) * 900)), before: (row < 5 ? base[row]! : 9000) * (last + 1) * (row % 2 ? 0.92 : 1.07) }));
    const total = (rows: number[]) => rows.reduce((a, b) => a + b, 0);
    const spent = grid.map((row) => total(row.months));
    const income = 259440 * (last + 1) + (keys.slice(0, last + 1).includes(`${first.slice(0, 4)}-05`) ? 19460 : 0);
    const fig = (now: number, before: number) => ({ now: Math.round(now), before: Math.round(before), text: `${(now / 100).toFixed(2).replace(".", ",")} €` });
    const start = 412300;
    const end = start + income - total(spent) - 50000;
    const to = lastDay < MOCK_TODAY ? lastDay : MOCK_TODAY;
    const year = Number(lastDay.slice(0, 4));
    const figures = withChanges({ to, beforeFrom: period.beforeFirst, beforeTo: period.beforeEnd(to), income: fig(income, income * 0.93), spending: fig(total(spent), total(spent) * 0.97), left: fig(income - total(spent), (income - total(spent)) * 0.85), balance: fig(end, end * 0.8), fixed: fig(98000 * (last + 1), 95000 * (last + 1)), withoutDocument: fig(41260, 52800) });
    return {
      ...besideSteps(grid, figures, { keys, first, lastDay, to }),
      first,
      last: lastDay,
      groups: [...names.map((name, at) => ({ id: at + 1, name, rest: false })), { id: null, name: "Übrige", rest: true }],
      months,
      monthIncome: keys.map((key, at) => (at > last ? 0 : 259440 + (key.endsWith("-05") ? 19460 : 0))),
      weeks,
      grid,
      bridge: { startDay: mockDay(first, -1), start, steps: [{ name: "Einnahmen", cents: income, kind: "income", category: null }, ...grid.map((row, at) => ({ name: row.name ?? "Ohne Kategorie", cents: -spent[at]!, kind: "spending", category: row.id })), { name: "Umbuchungen", cents: -50000, kind: "moves", category: null }], endDay: to, end },
      figures,
      years: Array.from({ length: 5 }, (_, at) => ({ year: year - at, income: income - at * 120000, spending: total(spent) - at * 90000, months: Array.from({ length: 12 }, (_, month) => base.map((cents, row) => Math.round(cents * (1 + (((month * 7 + row * 3) % 9) - 4) / 14) * (1 - at * 0.05)))), categories: [...spent.map((cents) => Math.round(cents * (1 - at * 0.06))), 0] })),
    };
  },
  // The days around the today of the stand-in, the 31 October 2026: booked back to the last statement, the 28 October,
  // and expected after it: the recurring runs, a bill in its window, a usual week and the span around them.
  start_days: (args) => {
    const back = Number(args?.back ?? 7);
    const ahead = Number(args?.ahead ?? 16);
    const today = Date.UTC(2026, 9, 31);
    const iso = (at: number) => new Date(today + at * DAY_MS).toISOString().slice(0, 10);
    const euro = euroText;
    let balance = 412300;
    const KNOWN = -3;
    const booked = Array.from({ length: back + 1 }, (_, index) => {
      const at = index - back;
      const day = iso(at);
      const dom = Number(day.slice(8, 10));
      const rows: { booking: number; name: string; cents: number; text: string; recurring: boolean }[] = [];
      if (dom === 28) rows.push({ booking: 2000 + index, name: "Beispiel Software GmbH", cents: 259440, text: "+2.594,40 €", recurring: true });
      if (dom === 3) rows.push({ booking: 3000 + index, name: "Wohnbau Musterstadt eG", cents: -78000, text: "-780,00 €", recurring: true });
      if (dom === 21) rows.push({ booking: 4000 + index, name: "Beispiel Musik", cents: -1199, text: "-11,99 €", recurring: true });
      const small = at % 3 === 0 ? 2400 + (Math.abs(at) % 7) * 310 : 0;
      if (at <= KNOWN) balance += rows.reduce((sum, row) => sum + row.cents, 0) - small;
      // `&busy`: 60 documents more came in today, as after a large import, for a crowded day.
      const many = at === 0 && new URLSearchParams(window.location.search).has("busy") ? Array.from({ length: 60 }, (_, n) => ({ document: 5000 + n, name: `Beispiel Dokument ${n + 1}`, state: n % 4 === 0 ? "waiting" : "filed", line: n % 4 === 0 ? "wartet auf Prüfung" : "abgelegt" })) : [];
      const documents = at === -2 ? [{ document: 1, name: "Rechnung Beispiel Musik 2026-03", state: "filed", line: "abgelegt, bezahlt am 05.03.2026" }] : at === 0 ? [{ document: 2, name: "Quittung Beispiel Markt", state: "waiting", line: "wartet auf Prüfung" }, ...many] : [];
      return { day, balance, booked: at <= KNOWN ? rows : [], documents, spending: at <= KNOWN ? [rows.some((row) => row.cents === -78000) ? 78000 : 0, small, 0, 0, 0, rows.some((row) => row.cents === -1199) ? 1199 : 0] : [0, 0, 0, 0, 0, 0] };
    });
    // What is expected after the last statement: each payment on its likeliest day, and in the span at the worst and
    // the best day of its window with the smallest and the largest of its amounts.
    const span = { low: new Map<string, number>(), high: new Map<string, number>() };
    const count = (map: Map<string, number>, day: string, cents: number) => map.set(day, (map.get(day) ?? 0) + cents);
    const paymentDays = Array.from({ length: ahead - KNOWN }, (_, index) => {
      const at = KNOWN + 1 + index;
      const day = iso(at);
      const dom = Number(day.slice(8, 10));
      const exact = { earliest: day, latest: day, exact: true, about: false, least: null, most: null };
      const payments = [
        ...(dom === 28 ? [{ party: 1, name: "Beispiel Software GmbH", cents: 259440, text: "+2.594,40 €", incoming: true, ...exact }] : []),
        ...(dom === 3 ? [{ party: 12, name: "Wohnbau Musterstadt eG", cents: -78000, text: "-780,00 €", incoming: false, ...exact }] : []),
        ...(dom === 21 ? [{ party: 11, name: "Beispiel Musik", cents: -1199, text: "-11,99 €", incoming: false, ...exact }] : []),
        ...(dom === 10 ? [{ party: 14, name: "Stadtwerke Musterstadt", cents: -8500, text: "-85,00 €", incoming: false, earliest: iso(at - 3), latest: iso(at + 4), exact: false, about: true, least: -9100, most: -7900 }] : []),
      ];
      for (const one of payments) {
        count(span.low, one.incoming ? one.latest : one.earliest, one.least ?? one.cents);
        count(span.high, one.incoming ? one.earliest : one.latest, one.most ?? one.cents);
      }
      return { day, payments: payments.map(({ least: _least, most: _most, ...row }) => row) };
    });
    // A usual week costs 180 €, a thrifty one 120 € and a dear one 260 €.
    let [expected, low, high] = [balance, balance, balance];
    const expectedDays = paymentDays.map(({ day, payments }) => {
      expected += payments.reduce((sum, payment) => sum + payment.cents, 0) - 2571;
      low += (span.low.get(day) ?? 0) - 3714;
      high += (span.high.get(day) ?? 0) - 1714;
      return { day, payments, expectedBalance: expected, low, high };
    });
    const awaited = [{ name: "Gehaltsabrechnung Oktober", earliest: iso(-6), latest: iso(0) }, { name: "Gehaltsabrechnung November", earliest: iso(25), latest: iso(31) }].filter((one) => one.latest >= iso(-back) && one.earliest <= iso(ahead));
    return { today: iso(0), knownUntil: iso(KNOWN), awaited, balance, balanceText: euro(balance), groups: ["Miete und Wohnen", "Lebensmittel", "Auto und Tanken", "Versicherungen", "Freizeit"].map((name, at) => ({ id: at + 1, name, rest: false })).concat([{ id: null as unknown as number, name: "Übrige", rest: true }]), booked, expected: expectedDays, nextSalary: "2026-11-28", outUntilSalary: "1.240,00 €", lowestUntilSalary: "312,40 €", lowestDay: "2026-11-27", lowestAheadDay: lowestAhead(expectedDays, iso(0)) };
  },
  evaluation_period: (args) => {
    const { keys, first, lastDay } = mockPeriod(args);
    const sum = (cents: number, count = 1) => ({ cents, text: `${(cents / 100).toFixed(2)} €`, count });
    const ofYear = (key: string) => Number(key.slice(5, 7)) - 1;
    const income = keys.map((key) => (key > MOCK_MONTH ? sum(0, 0) : sum(259440 + (ofYear(key) === 4 ? 19460 : 0))));
    const spending = keys.map((key) => (key > MOCK_MONTH ? sum(0, 0) : sum([182310, 141220, 168900, 152040, 201330, 139870, 233110, 147650, 158220, 149990, 151000, 210000][ofYear(key)] ?? 0)));
    const total = (rows: { cents: number; count: number }[]) => sum(rows.reduce((s, r) => s + r.cents, 0), rows.reduce((s, r) => s + r.count, 0));
    const part = (id: number | null, name: string | null, cents: number) => ({ id, name, income: false, sum: sum(cents, 3) });
    return {
      first, last: lastDay, income, spending, incomeTotal: total(income), spendingTotal: total(spending), balance: sum(0), parties: [{ id: 12, name: "Wohnbau Musterstadt eG", income: false, sum: sum(780000, 10) }, { id: 2, name: "Beispiel Markt", income: false, sum: sum(341220, 40) }, { id: null, name: null, income: false, sum: sum(22950, 4) }, { id: 1, name: "Beispiel Software GmbH", income: true, sum: sum(2594400, 10) }], previousIncome: sum(0), previousSpending: sum(0),
      // The categories as the steps sum them, so "Wofür" and the grid agree as they do with the core.
      categories: ((evaluationsAnswers.evaluation_steps?.(args) ?? { grid: [] }) as { grid: { id: number | null; name: string | null; months: number[] }[] }).grid.map((row) => part(row.id, row.name, row.months.reduce((a, b) => a + b, 0))),
    };
  },
  // The payslips of January to October 2026, March missing, within the asked months; null when none falls into them.
  salary_period: (args) => {
    const { keys } = mockPeriod(args);
    const months = Array.from({ length: 10 }, (_, at) => ({ month: `2026-${String(at + 1).padStart(2, "0")}`, missing: at === 2, payslips: at === 2 ? [] : [5], bookings: at === 2 ? [] : [1], amounts: at === 2 ? [] : [{ field: "brutto", label: "Brutto", cents: 410000, text: "4.100,00 €" }, { field: "lohnsteuer", label: "Lohnsteuer", cents: 61233, text: "612,33 €" }, { field: "netto", label: "Netto", cents: 259440, text: "2.594,40 €" }], paidText: at === 2 ? null : at === 4 ? "2.544,40 €" : "2.594,40 €", differenceText: at === 4 ? "-50,00 €" : null })).filter((month) => keys.includes(month.month));
    if (months.length === 0) return null;
    const read = months.filter((month) => !month.missing).length;
    const euro = euroText;
    const amount = (field: string, label: string, cents: number) => ({ field, label, cents: cents * read, text: euro(cents * read) });
    return { missing: months.length - read, totals: [amount("brutto", "Brutto", 410000), amount("lohnsteuer", "Lohnsteuer", 61233), amount("netto", "Netto", 259440)], months, withoutMonth: [] };
  },
  list_recurring: () => recurringList([
    { party: 11, name: "Beispiel Musik", incoming: false, rhythm: "monthly", rhythmName: "monatlich", since: "2025-04-05", last: "2026-03-05", next: "2026-04-05", count: 12, cents: -1199, text: "11,99 €", perYearCents: -14388, perYearText: "143,88 €", change: "seit August 2025 2,00 € mehr", ended: false, category: "Abos und Medien", bookings: [21, 22], history: ["2025-04-05", "2025-05-05", "2025-06-05", "2025-07-05", "2025-08-05", "2025-09-05", "2025-10-05", "2025-11-05", "2025-12-05", "2026-01-05", "2026-02-05", "2026-03-05"].map((day, at) => ({ booking: 120 + at, day, cents: at < 4 ? -999 : -1199, text: at < 4 ? "9,99 €" : "11,99 €" })) },
    { party: 12, name: "Wohnbau Musterstadt eG", incoming: false, rhythm: "monthly", rhythmName: "monatlich", since: "2024-01-03", last: "2026-03-03", next: "2026-04-03", count: 27, cents: -78000, text: "780,00 €", perYearCents: -936000, perYearText: "9.360,00 €", change: null, ended: false, category: "Miete und Wohnen", bookings: [31], history: [{ booking: 4, day: "2026-03-03", cents: -78000, text: "780,00 €" }] },
    { party: 13, name: "Beispiel Film", incoming: false, rhythm: "monthly", rhythmName: "monatlich", since: "2025-01-20", last: "2025-06-20", next: null, count: 6, cents: -1399, text: "13,99 €", perYearCents: -16788, perYearText: "167,88 €", change: null, ended: true, category: "Abos und Medien", bookings: [41], history: [] },
  ]),
  list_hints: () => [
    { kind: "fees", key: "fees:2026", numbers: "2", subject: "Bankgebühren", line: "2026: 8,45 € in 2 Buchungen", cents: 845, text: "8,45 €", bookings: [5, 6], documents: [] },
    { kind: "rose", key: "rose:11", numbers: "1199", subject: "Beispiel Musik", line: "seit August 2025 2,00 € mehr, 143,88 € im Jahr", cents: 14388, text: "143,88 €", bookings: [3], documents: [] },
    { kind: "above", key: "above:2", numbers: "34122", subject: "Lebensmittel", line: "2026 bis März: 341,22 € statt 250,00 €", cents: 9122, text: "91,22 €", bookings: [2, 6], documents: [] },
    { kind: "twice", key: "twice:abos", numbers: "2", subject: "Abos und Medien", line: "2 laufend: Beispiel Musik, Beispiel Film, zusammen 311,76 € im Jahr", cents: 31176, text: "311,76 €", bookings: [3], documents: [] },
  ],
  dismiss_hint: () => null,
  undismiss_hint: () => null,
};

/** The first of the lowest balances expected after today, as `StartDays::lowest_ahead` of the core finds it. */
function lowestAhead(days: { day: string; expectedBalance: number }[], today: string): string | null {
  return days.filter((day) => day.day > today).reduce<{ day: string; expectedBalance: number } | null>((low, day) => (low === null || day.expectedBalance < low.expectedBalance ? day : low), null)?.day ?? null;
}

type MockPayment = { incoming: boolean; ended: boolean; change: string | null; perYearCents: number; bookings: number[] };

/** The payments with their marks and the sums of the running ones out, as `list_recurring` of the core gives them. */
function recurringList<T extends MockPayment>(payments: T[]) {
  const hints = evaluationsAnswers.list_hints?.(undefined) as { kind: string; bookings: number[] }[];
  const doubled = new Set(hints.filter((hint) => hint.kind === "twice").flatMap((hint) => hint.bookings));
  const markOf = (payment: T) => (payment.ended ? { tone: "neutral", label: "beendet" } : payment.bookings.some((booking) => doubled.has(booking)) ? { tone: "danger", label: "doppelt?" } : payment.change?.endsWith("mehr") ? { tone: "warn", label: "gestiegen" } : { tone: "neutral", label: "läuft" });
  const running = payments.filter((payment) => !payment.ended && !payment.incoming);
  const yearCents = running.reduce((sum, payment) => sum + Math.abs(payment.perYearCents), 0);
  return { payments: payments.map((payment) => ({ ...payment, mark: markOf(payment) })), monthCents: Math.round(yearCents / 12), yearCents, running: running.length };
}

type Figure = { now: number; before: number; text: string };
type DayCents = { day: string; cents: number };

/** The change from the period before, as `shares::change` of the core says it. */
function changeOf(now: number, before: number, upIsGood: boolean) {
  if (before === 0) return null;
  const percent = Math.round(((now - before) / Math.abs(before)) * 1000) / 10;
  return { text: `${percent > 0 ? "+" : ""}${percent.toLocaleString("de-DE")} %`, tone: percent === 0 ? "same" : percent > 0 === upIsGood ? "better" : "worse" };
}

/** Each key figure with its change: up is better for income, what is left and the balance. */
function withChanges<T extends Record<"income" | "spending" | "left" | "balance" | "fixed" | "withoutDocument", Figure>>(figures: T) {
  const up = { income: true, spending: false, left: true, balance: true, fixed: false, withoutDocument: false };
  const changed = Object.fromEntries(Object.entries(up).map(([key, upIsGood]) => [key, { ...figures[key as keyof typeof up], change: changeOf(figures[key as keyof typeof up].now, figures[key as keyof typeof up].before, upIsGood) }]));
  return { ...figures, ...changed };
}

/** "Wofür" and the ends of the balance, as `overview::beside` of the core reckons them from the grid and the days. */
function besideSteps(grid: { id: number | null; name: string | null; months: number[]; before: number }[], figures: { spending: Figure; fixed: Figure }, period: { keys: string[]; first: string; lastDay: string; to: string }) {
  const spending = figures.spending.now;
  const percentOf = (cents: number) => (spending > 0 ? Math.round((cents / spending) * 100) : null);
  const wofuer = grid
    .map((row) => {
      const cents = row.months.reduce((a, b) => a + b, 0);
      return { id: row.id, name: row.name ?? "Ohne Kategorie", cents, count: 3, before: row.before, months: row.months, percent: percentOf(cents), change: changeOf(cents, row.before, false) };
    })
    .filter((one) => one.cents !== 0 || one.before !== 0);
  const days = moneyAnswers.balance_days?.({ from: period.first, to: period.lastDay }) as { accounts: { id: number; name: string; days: DayCents[] }[]; total: DayCents[]; weeks: DayCents[] };
  const lastOn = (series: DayCents[], day: string) => series.filter((point) => point.day <= day).at(-1)?.cents ?? null;
  const monthEnd = (key: string) => new Date(Date.UTC(Number(key.slice(0, 4)), Number(key.slice(5, 7)), 0)).toISOString().slice(0, 10);
  const ends = {
    months: period.keys.filter((key) => `${key}-01` <= period.to).map((key) => lastOn(days.total, monthEnd(key))),
    weeks: days.weeks.filter((point) => point.day <= period.to),
    accounts: days.accounts.map((account) => ({ id: account.id, name: account.name, cents: lastOn(account.days, period.to) })),
  };
  return { wofuer, fixedPercent: percentOf(figures.fixed.now), ends, running: runningOf(period.keys, period.to) };
}

type MockPoint = { booking: number; day: string; cents: number };

/** The running payments out, the dearest first, each month paid, changed, open or nothing, as the core marks them. */
function runningOf(keys: string[], to: string) {
  const { payments } = evaluationsAnswers.list_recurring!(undefined) as { payments: { party: number; rhythmName: string; since: string; name: string; text: string; incoming: boolean; ended: boolean; perYearCents: number; next: string | null; history: MockPoint[] }[] };
  const stateOf = (history: MockPoint[], next: string | null, key: string) => {
    const first = history.find((point) => point.day.startsWith(key));
    const previous = history.filter((point) => point.day < key).at(-1);
    if (first) return { month: key, state: previous && previous.cents !== first.cents ? "changed" : "paid", cents: Math.abs(first.cents), booking: first.booking };
    const due = next !== null && next.slice(0, 7) === key;
    return { month: key, state: `${key}-01` > to || due ? "open" : "none", cents: null, booking: null };
  };
  return payments
    .filter((payment) => !payment.incoming && !payment.ended)
    .sort((a, b) => Math.abs(b.perYearCents) - Math.abs(a.perYearCents))
    .map((payment) => ({ party: payment.party, rhythm: payment.rhythmName, since: payment.since, name: payment.name, text: payment.text, months: keys.map((key) => stateOf(payment.history, payment.next, key)) }));
}
