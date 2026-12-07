// How the window writes a statement exported as CSV. The core parses the file, this only words what it gives.
import type { StatementTable, TableRow } from "../bindings";
import { formatIsoDay } from "../money/describe";
import { euros } from "../ui/amount";

/** The head of the table: the account, the IBAN with the bank, the period and the balance at its end. */
export function tableHead(table: StatementTable): { title: string; account: string; period: string; closing: string; count: string } {
  const rows = table.rows.length;
  return {
    title: table.name ?? "Konto",
    account: [table.iban, table.bank].filter((part): part is string => Boolean(part)).join(" · "),
    period: `${formatIsoDay(table.from)} bis ${formatIsoDay(table.to)}`,
    closing: `Saldo am ${formatIsoDay(table.to)}: ${euros(table.closing)}`,
    count: rows === 1 ? "1 Buchung" : `${rows} Buchungen`,
  };
}

/** A row as it reads: who, what under it (the kind of the booking and its purpose), money in with "+" (rule 13 of knowledge/decision-views.md). */
export function tableRow(row: TableRow): { day: string; who: string; what: string; amount: string; balance: string } {
  return {
    day: formatIsoDay(row.day),
    who: row.otherSide ?? row.kind,
    what: [row.otherSide ? row.kind : "", row.purpose].filter(Boolean).join(" · "),
    amount: euros(row.cents, true),
    balance: euros(row.balance),
  };
}
