import type { EvaluationsPage, ViewId } from "./navigation";
import type { IconName } from "./ui";

/** The views in the sidebar, in groups without a title. */
export const VIEW_GROUPS: { id: ViewId; label: string; icon: IconName }[][] = [
  [
    { id: "start", label: "Start", icon: "home" },
    { id: "review", label: "Prüfen", icon: "checklist" },
  ],
  [
    { id: "documents", label: "Dokumente", icon: "document" },
    { id: "accounts", label: "Konten", icon: "card" },
  ],
  [
    { id: "evaluations", label: "Auswertungen", icon: "chart" },
    { id: "taxes", label: "Steuern", icon: "scale" },
    { id: "chat", label: "Chat", icon: "chat" },
  ],
];

/** In the path and the quick search. */
export const EVALUATION_PAGES: Record<EvaluationsPage, string> = { gehalt: "Gehalt", spartipps: "Spartipps" };
