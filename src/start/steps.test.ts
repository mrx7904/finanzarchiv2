import { describe, expect, it } from "vitest";
import { nextSteps, startSentence } from "./steps";

const quiet = { waiting: 0, modelProblem: null, folderProblems: 0, mailboxProblems: 0, gaps: [], ordersMissing: 0, hints: [] };

describe("the next steps of Start", () => {
  it("are none for a quiet archive", () => {
    expect(nextSteps(quiet)).toEqual([]);
    expect(startSentence([])).toBe("Alles erledigt");
  });

  it("name the overdue invoices and open the filtered list", () => {
    const steps = nextSteps({ ...quiet, overdue: 3 });
    expect(steps).toEqual([{ key: "overdue", icon: "receipt", tone: "danger", title: "3 Rechnungen überfällig", action: "Rechnungen", target: { view: "documents", state: "überfällig" } }]);
    expect(nextSteps({ ...quiet, overdue: 1 })[0]?.title).toBe("1 Rechnung überfällig");
  });

  it("name the documents that wait for a missing model", () => {
    expect(nextSteps({ ...quiet, modelProblem: "Das Modell beispiel:1b ist in Ollama nicht installiert.", waitingForModel: 20 })[0]).toMatchObject({ key: "model", title: "20 Dokumente warten auf das Modell", detail: "Das Modell beispiel:1b ist in Ollama nicht installiert." });
  });

  it("put the most pressing first, each with one action and its place", () => {
    const steps = nextSteps({
      ...quiet,
      waiting: 3,
      ordersMissing: 2,
      overdue: 1,
      modelProblem: "Ollama antwortet nicht.",
      gaps: [{ id: 4, name: "Girokonto" }],
      mailboxProblems: 1,
      hints: [{ key: "fees:2026", subject: "Bankgebühren", line: "2026: 8,45 € in 2 Buchungen" }],
    });
    expect(steps.map((step) => step.key)).toEqual(["overdue", "model", "mailboxes", "review", "gap:4", "orders", "hint:fees:2026"]);
    expect(steps[3]).toMatchObject({ title: "3 Fragen warten in Prüfen", action: "Prüfen", target: { view: "review" } });
    expect(steps[4]?.target).toEqual({ view: "accounts", account: { id: 4, name: "Girokonto" } });
    expect(steps.map((step) => step.tone)).toEqual(["danger", "warn", "warn", "warn", "warn", "warn", "quiet"]);
    expect(startSentence(steps)).toBe("7 Dinge warten");
  });
});

describe("a lookup of Start that failed", () => {
  it("is a step of its own and never reads as nothing waiting", () => {
    const steps = nextSteps({ ...quiet, failed: [{ what: "Prüfen", target: { view: "review" } }] });
    expect(steps.map((step) => step.title)).toEqual(["Prüfen ließ sich nicht prüfen"]);
    expect(startSentence(steps)).toBe("Nicht alles ließ sich prüfen");
    expect(startSentence(steps)).not.toBe("Alles erledigt");
  });

  it("stands before the other steps", () => {
    const steps = nextSteps({ ...quiet, waiting: 2, failed: [{ what: "Die Konten", target: { view: "accounts", account: null }, plural: true }] });
    expect(steps.map((step) => step.key)).toEqual(["failed:Die Konten", "review"]);
    expect(steps[0]?.title).toBe("Die Konten ließen sich nicht prüfen");
    expect(startSentence(steps)).toBe("2 Dinge warten");
  });
});
