import { accountsOverview, type Jumps } from "./jumps";
import { moneyPath } from "./money/describe";
import type { Nav } from "./navigation";
import { reviewPath } from "./review/keys";
import { settingsPages } from "./settings/Settings";
import type { PathSegment } from "./ui/Path";
import { EVALUATION_PAGES } from "./views";

/** The path of the page in the top bar, one segment while the archive is not ready. */
export function pathOf(nav: Nav, ready: boolean, jumps: Jumps): PathSegment[] {
  if (!ready) return [{ label: "Finanzarchiv" }];
  const { review, documents, accounts, evaluations, settings } = nav.places;
  switch (nav.view) {
    case "review":
      return reviewPath(review.group?.label ?? null, review.question?.name ?? null, {
        toStart: () => jumps.set({ view: "review", place: { group: null, question: null } }),
        toGroup: () => jumps.set({ view: "review", place: { group: review.group, question: null } }),
      });
    case "accounts":
      if (accounts.recurring) return [{ label: "Konten", onSelect: () => jumps.set({ view: "accounts", place: accountsOverview() }) }, { label: "Wiederkehrend" }];
      return moneyPath(accounts.bookingsOf?.name ?? null, accounts.bookingsOf !== undefined, {
        toAccounts: () => jumps.set({ view: "accounts", place: accountsOverview() }),
      });
    case "evaluations":
      return evaluations.page ? [{ label: "Auswertungen", onSelect: () => jumps.openEvaluations(undefined) }, { label: EVALUATION_PAGES[evaluations.page] }] : [{ label: "Auswertungen" }];
    case "start":
      return [{ label: "Start" }];
    case "taxes":
      return [{ label: "Steuern" }];
    case "chat":
      return [{ label: "Chat" }];
    case "settings":
      return [{ label: "Einstellungen", onSelect: () => jumps.openSettings("ordner") }, { label: settingsPages.find((entry) => entry.id === settings.page)?.label ?? "" }];
    case "documents":
      return documents.orders ? [{ label: "Dokumente", onSelect: () => jumps.set({ view: "documents", place: { ...documents, orders: false } }) }, { label: "Bestellungen" }] : [{ label: "Dokumente" }];
  }
}
