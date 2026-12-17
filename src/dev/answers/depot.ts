// The depot of the stand-in of the core: three values, two proposed deposits, and the answers that change them, so the
// check of the views can change and remove a value and see the balance follow. As the core reckons it, the balance is
// the newest value, no deposit standing after it.
import { type Args, euroText } from "../mockArchive";

type Value = { day: string; cents: number };

const values: Value[] = [
  { day: "2026-10-31", cents: 191430 },
  { day: "2026-06-30", cents: 186000 },
  { day: "2026-03-31", cents: 181200 },
];
const deposits = [
  { booking: 901, day: "2026-11-03", payee: "Beispiel Fonds", amount: "100,00 €" },
  { booking: 902, day: "2026-10-01", payee: "Beispiel Fonds", amount: "100,00 €" },
];

function newestFirst() {
  values.sort((a, b) => b.day.localeCompare(a.day));
  return values.map((value) => ({ ...value, text: euroText(value.cents) }));
}

function put(value: Value) {
  const at = values.findIndex((one) => one.day === value.day);
  if (at >= 0) values.splice(at, 1);
  values.push(value);
}

function take(day: string) {
  const at = values.findIndex((one) => one.day === day);
  if (at >= 0) values.splice(at, 1);
}

/** The deposits a "Nein" took from the list, so its "Rückgängig" can put one back. */
const declined: typeof deposits = [];

function answered(booking: unknown) {
  const at = deposits.findIndex((one) => one.booking === Number(booking));
  return at >= 0 ? deposits.splice(at, 1) : [];
}

function askedAgain(booking: unknown) {
  const at = declined.findIndex((one) => one.booking === Number(booking));
  if (at < 0) return;
  deposits.push(...declined.splice(at, 1));
  deposits.sort((a, b) => b.day.localeCompare(a.day));
}

/** As the core reckons it, without deposits between the values of the stand-in. */
function gainOf(listed: Value[]) {
  const newest = listed[0];
  const first = listed.at(-1);
  if (!newest || !first || newest === first) return { gain: null, gainSince: null };
  const cents = newest.cents - first.cents;
  return { gain: `${cents > 0 ? "+" : ""}${euroText(cents)}`, gainSince: first.day };
}

/** The row of "Konten" of the depot. */
export function depotAccount() {
  const listed = newestFirst();
  return { id: 6, name: "Fondsdepot", iban: null, balance: listed[0]?.text ?? "1.800,00 €", bankBalance: null, bankDay: null, findings: [], missingStatement: false, byHand: true, openingFree: true, kind: "depot", expects: "none", depot: { paidIn: "1.800,00 €", values: listed, deposits: [...deposits], ...gainOf(listed), lastChange: null } };
}

export const depotAnswers: Record<string, (args: Args) => unknown> = {
  set_depot_value: (args) => {
    put({ day: String(args?.on), cents: Number(args?.cents) });
    return null;
  },
  change_depot_value: (args) => {
    const change = args?.change as { from: string; cents: number; on: string };
    take(change.from);
    put({ day: change.on, cents: change.cents });
    return null;
  },
  remove_depot_value: (args) => {
    take(String(args?.on));
    return null;
  },
  decline_depot_deposit: (args) => {
    declined.push(...answered(args?.booking));
    return null;
  },
  ask_depot_deposit_again: (args) => {
    askedAgain(args?.booking);
    return null;
  },
  move_to_hand_account: (args) => {
    answered(args?.booking);
    return 1;
  },
};
