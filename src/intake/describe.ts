import type { IntakeOverview_Serialize as IntakeOverview, JobStage } from "../bindings";

const STAGE_WORDS: Record<JobStage, string> = {
  queued: "wartet",
  stored: "in Arbeit",
  text: "in Arbeit",
  classified: "in Arbeit",
  read: "in Arbeit",
  model: "wartet auf das Modell",
  checked: "in Arbeit",
  filed: "abgelegt",
  waiting: "wartet auf dich",
  failed: "nicht angenommen",
};

export function stageLabel(stage: JobStage): string {
  return STAGE_WORDS[stage];
}

export function intakeLine(overview: IntakeOverview): string {
  const parts: string[] = [];
  if (overview.open > 0) parts.push(`${overview.open} ${overview.open === 1 ? "Datei" : "Dateien"} ${overview.paused ? "angehalten" : "in Arbeit"}`);
  if (overview.addedToday > 0) parts.push(`heute ${overview.addedToday} aufgenommen`);
  if (overview.failed.length > 0) parts.push(`${overview.failed.length} nicht angenommen`);
  // Said once, here and in Einstellungen › Archiv, so the refused PDFs have their cause in one place.
  if (overview.pdfMissing) parts.push(overview.pdfMissing);
  if (parts.length === 0) return overview.paused ? "Eingang angehalten." : "Nichts im Eingang.";
  const text = parts.join(", ");
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
}

/** The answer after a pick, before the queue reports. */
export function queuedLine(files: number): string | null {
  if (files === 0) return null;
  return files === 1 ? "1 Datei ist im Eingang." : `${files} Dateien sind im Eingang.`;
}

/** `null` while nothing is read, paused or refused. */
export function footLine(overview: IntakeOverview): string | null {
  if (overview.paused) return overview.open > 0 ? `${overview.open} angehalten` : "Eingang angehalten";
  if (overview.reading > 0) return `${overview.reading} ${overview.reading === 1 ? "wird" : "werden"} gelesen`;
  if (overview.waitingForModel > 0) return `${overview.waitingForModel} ${overview.waitingForModel === 1 ? "wartet" : "warten"} auf das Modell`;
  if (overview.pdfMissing) return "PDFs werden nicht gelesen";
  if (overview.failed.length > 0) return `${overview.failed.length} nicht angenommen`;
  return null;
}
