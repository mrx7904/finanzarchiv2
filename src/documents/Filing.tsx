import { useEffect, useState } from "react";
import { type DocumentChecks_Serialize as DocumentChecks, commands } from "../bindings";
import { Button, Failure } from "../ui";
import { filingLine } from "./describe";

// "Warum?" and "Rückgängig" of #16: why a document was filed by itself, or why it waits.
/** `onQuestion`: "Zur Frage" of a waiting document leads to its first question in "Prüfen" (#61). */
export function Filing({ document, revision = 0, onChanged, onQuestion }: { document: number; revision?: number; onChanged: () => void; onQuestion?: () => void }) {
  const [checks, setChecks] = useState<DocumentChecks | null>(null);
  const [why, setWhy] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    setWhy(false);
    setFailure(null);
    void commands.documentChecks(document).then((result) => {
      if (!current) return;
      if (result.status === "ok") setChecks(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
    // The reasons load again after a correction or a change of kind (#138).
  }, [document, revision]);

  if (checks === null) return <Failure text={failure} />;
  const failed = checks.checks.filter((check) => !check.passed);
  const passed = checks.checks.filter((check) => check.passed);

  const undo = async () => {
    setBusy(true);
    const result = await commands.undoFiling(document);
    setBusy(false);
    if (result.status === "ok") {
      setFailure(null);
      setChecks(result.data);
      onChanged();
    } else setFailure(result.error.message);
  };

  return (
    <div className="flex flex-col gap-1.5 text-small">
      <p className={checks.state === "waiting" ? "font-medium" : "text-fg-muted"}>{filingLine(checks.state, checks.rule, checks.decidedAt)}</p>
      {checks.state === "waiting" && failed.length > 0 ? (
        <ul className="flex list-disc flex-col gap-0.5 pl-4">
          {failed.map((check, index) => (
            <li key={`${check.check}-${check.field ?? ""}-${index}`}>{check.detail}</li>
          ))}
        </ul>
      ) : null}
      {checks.state === "waiting" && onQuestion ? (
        <div>
          <Button size="small" kind="plain" onClick={onQuestion}>
            Zur Frage
          </Button>
        </div>
      ) : null}
      {checks.state === "filed" ? (
        <div className="flex gap-2">
          <Button size="small" kind="plain" onClick={() => setWhy(!why)} aria-expanded={why}>
            Warum?
          </Button>
          {checks.rule !== null ? (
            <Button size="small" kind="plain" busy={busy} onClick={() => void undo()}>
              Rückgängig
            </Button>
          ) : null}
        </div>
      ) : null}
      <Failure text={failure} />
      {why ? (
        <ul className="flex list-disc flex-col gap-0.5 pl-4 text-fg-muted">
          {passed.map((check, index) => (
            <li key={`${check.check}-${check.field ?? ""}-${index}`}>{check.detail}</li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
