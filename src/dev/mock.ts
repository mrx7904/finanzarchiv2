// A stand-in for the core in the dev server only, opened with `?mock` (http://localhost:1420/?mock): the commands
// answer with invented data, so a view can be seen in a browser without the Tauri window and without touching the
// owner's archive. Loaded by main.tsx in the dev build only, so it is in no release.
import { type Args } from "./mockArchive";
import { chatAnswers } from "./answers/chat";
import { keepCallback, listen, unlisten } from "./events";
import { documentsAnswers } from "./answers/documents";
import { evaluationsAnswers } from "./answers/evaluations";
import { calmAnswer, startAnswers } from "./answers/start";
import { moneyAnswers } from "./answers/money";
import { SETTINGS_ANSWERS, SETTINGS_LISTS, SETTINGS_READS, settingsAnswers, settingsView } from "./answers/settings";
import { taxesAnswers } from "./answers/taxes";

const answers: Record<string, (args: Args) => unknown> = { ...documentsAnswers, ...moneyAnswers, ...evaluationsAnswers, ...startAnswers, ...taxesAnswers, ...chatAnswers, ...settingsAnswers };

/** `?mock=empty`, `?mock=error` or `?mock=slow`: the lists answer empty, with an error, or after 1.5 s. `?mock=nopage` renders no page. */
const mode = new URLSearchParams(window.location.search).get("mock") ?? "";
const LISTS = ["list_documents", "list_accounts", "list_orders", "review_groups", "list_bookings", "list_booking_months", "list_recurring"];
/** How often each command was called, for the probes of `npm run check:views`. */
const calls: Record<string, number> = {};
/** Each page asked, as "document:page:width", for the probes of `npm run check:views`. */
const asked: string[] = [];
(window as unknown as { __calls: typeof calls; __asked: typeof asked }).__calls = calls;
(window as unknown as { __asked: typeof asked }).__asked = asked;
const internals = {
  invoke: async (command: string, args: Args) => {
    if (command === "plugin:event|listen") return listen(args);
    if (command === "plugin:event|unlisten") return unlisten(args);
    if (command.startsWith("plugin:event|")) return 0;
    calls[command] = (calls[command] ?? 0) + 1;
    if (command === "page_image") asked.push(`${String(args?.document)}:${String(args?.page)}:${String(args?.width)}`);
    if (mode === "nopage" && command === "page_image") throw { kind: "internal", message: "Die Seite ließ sich nicht darstellen." };
    if (LISTS.includes(command)) {
      if (mode === "empty") return command === "review_groups" ? { groups: [], waiting: 0 } : command === "list_bookings" ? { rows: [], total: 0, income: "0,00 €", spending: "0,00 €" } : command === "list_booking_months" ? { months: [], days: [], newer: null, older: null, total: 0, monthsWithHits: 0 } : command === "list_recurring" ? { payments: [], monthCents: 0, yearCents: 0, running: 0 } : [];
      if (mode === "error") throw { kind: "internal", message: "Die Liste ließ sich nicht laden." };
      if (mode === "slow") await new Promise((resolve) => setTimeout(resolve, 1500));
    }
    // Einstellungen: what its pages read answers empty, failing or late too, only in that view, so the other
    // views keep their answers.
    if (settingsView() && SETTINGS_READS.includes(command)) {
      if (mode === "empty" && SETTINGS_LISTS.includes(command)) return [];
      if (mode === "error") throw { kind: "internal", message: "Das ließ sich nicht laden." };
      if (mode === "slow") await new Promise((resolve) => setTimeout(resolve, 1500));
    }
    const settled = settingsView() ? SETTINGS_ANSWERS[command] : undefined;
    if (settled) return settled(args);
    const answer = answers[command];
    if (!answer) throw { kind: "internal", message: `Im Mock gibt es ${command} nicht.` };
    return calmAnswer(command, answer(args));
  },
  transformCallback: keepCallback,
  unregisterCallback: () => undefined,
  metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
};

(window as unknown as { __TAURI_INTERNALS__: typeof internals }).__TAURI_INTERNALS__ = internals;

// `&rail`, `&fold` and `&size=klein|gross` set what the owner fits, for the check of the views.
{
  const params = new URLSearchParams(window.location.search);
  const set = (key: string, value: string | null) => (value === null ? window.localStorage.removeItem("finanzarchiv.layout." + key) : window.localStorage.setItem("finanzarchiv.layout." + key, value));
  set("rail", params.has("rail") ? "1" : null);
  set("documents.values", params.has("fold") ? "0" : null);
  set("bookings.detail.shown", params.has("fold") ? "0" : null);
  const size = params.get("size");
  set("size", size === "klein" || size === "gross" ? size : null);
}
(window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__: object }).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => undefined };

