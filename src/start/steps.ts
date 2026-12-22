// The next steps of "Start", derived from the archive each time and never stored, the most pressing first: a lookup
// that failed, overdue invoices (they cost money), the local model out of reach (nothing is read without it), a folder
// or a mailbox with a problem (nothing comes in), documents that wait in Prüfen, an account with a statement missing,
// orders without an invoice, a savings hint.
import type { IconName } from "../ui";

export type StepTarget =
  | { view: "review" }
  | { view: "settings"; page: "modell" | "ordner" | "postfaecher" }
  | { view: "accounts"; account: { id: number; name: string } | null }
  | { view: "orders" }
  | { view: "documents"; state?: "überfällig" | "bestätigt" }
  | { view: "evaluations" };

/** `danger` is late or broken, `warn` waits for the owner, `quiet` is worth a look. */
export type StepTone = "danger" | "warn" | "quiet";

export type Step = { key: string; title: string; detail?: string; action: string; target: StepTarget; failed?: boolean; icon: IconName; tone: StepTone };

type StartFacts = {
  waiting: number;
  modelProblem: string | null;
  /** Documents that wait for the model. */
  waitingForModel?: number;
  folderProblems: number;
  mailboxProblems: number;
  /** Accounts whose findings name a missing statement. */
  gaps: { id: number; name: string }[];
  ordersMissing: number;
  overdue?: number;
  hints: { key: string; subject: string; line: string }[];
  /** Each named as the owner knows it, such as "Prüfen" or "die Konten". */
  failed?: { what: string; target: StepTarget; plural?: boolean }[];
};

export function nextSteps(facts: StartFacts): Step[] {
  const steps: Step[] = [];
  // A lookup that failed is no zero: it stands first, so its silence is not read as "nothing waits".
  for (const failed of facts.failed ?? []) steps.push({ key: `failed:${failed.what}`, icon: "refresh", tone: "danger", title: `${failed.what} ${failed.plural ? "ließen" : "ließ"} sich nicht prüfen`, action: "Ansehen", target: failed.target, failed: true });
  if ((facts.overdue ?? 0) > 0) steps.push({ key: "overdue", icon: "receipt", tone: "danger", title: facts.overdue === 1 ? "1 Rechnung überfällig" : `${facts.overdue} Rechnungen überfällig`, action: "Rechnungen", target: { view: "documents", state: "überfällig" } });
  if (facts.modelProblem) {
    const waiting = facts.waitingForModel ?? 0;
    const title = waiting === 0 ? "Das lokale Modell ist nicht erreichbar" : waiting === 1 ? "1 Dokument wartet auf das Modell" : `${waiting} Dokumente warten auf das Modell`;
    steps.push({ key: "model", icon: "chip", tone: "warn", title, detail: facts.modelProblem, action: "Modell ansehen", target: { view: "settings", page: "modell" } });
  }
  if (facts.folderProblems > 0) steps.push({ key: "folders", icon: "folder", tone: "warn", title: facts.folderProblems === 1 ? "Ein Ordner hat ein Problem" : `${facts.folderProblems} Ordner haben ein Problem`, action: "Ordner ansehen", target: { view: "settings", page: "ordner" } });
  if (facts.mailboxProblems > 0) steps.push({ key: "mailboxes", icon: "mail", tone: "warn", title: facts.mailboxProblems === 1 ? "Ein Postfach hat ein Problem" : `${facts.mailboxProblems} Postfächer haben ein Problem`, action: "Postfächer ansehen", target: { view: "settings", page: "postfaecher" } });
  if (facts.waiting > 0) steps.push({ key: "review", icon: "checklist", tone: "warn", title: facts.waiting === 1 ? "1 Frage wartet in Prüfen" : `${facts.waiting} Fragen warten in Prüfen`, action: "Prüfen", target: { view: "review" } });
  for (const account of facts.gaps) steps.push({ key: `gap:${account.id}`, icon: "card", tone: "warn", title: `Im ${account.name} fehlt ein Kontoauszug`, action: "Konto ansehen", target: { view: "accounts", account } });
  if (facts.ordersMissing > 0) steps.push({ key: "orders", icon: "tag", tone: "warn", title: facts.ordersMissing === 1 ? "Einer Bestellung fehlt die Rechnung" : `${facts.ordersMissing} Bestellungen fehlt die Rechnung`, action: "Bestellungen", target: { view: "orders" } });
  for (const hint of facts.hints.slice(0, 2)) steps.push({ key: `hint:${hint.key}`, icon: "info", tone: "quiet", title: hint.subject, detail: hint.line, action: "Auswertungen", target: { view: "evaluations" } });
  return steps;
}

export function startSentence(steps: Step[]): string {
  if (steps.length === 0) return "Alles erledigt";
  if (steps.every((step) => step.failed)) return "Nicht alles ließ sich prüfen";
  return steps.length === 1 ? "Eine Sache wartet" : `${steps.length} Dinge warten`;
}
