import { useState } from "react";
import { type LastChangeRow, commands } from "../bindings";
import { Button, Failure } from "../ui";

/**
 * "Warum?" from the log of changes: the last change of a booking, a document or the values of a depot, when and by
 * whom, with "Rückgängig" where the log can take it back. `onUndone` loads the detail again. Give it the change as its
 * key, so a failure never stands under a later change.
 */
export function LastChange({ last, onUndone }: { last: LastChangeRow | null; onUndone: () => void }) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  if (!last) return null;
  const undo = async () => {
    setBusy(true);
    const undone = await commands.undoChange(last.change);
    setBusy(false);
    if (undone.status === "error") return setFailure(undone.error.message);
    setFailure(null);
    onUndone();
  };
  return <LastChangeLine last={last} busy={busy} failure={failure} onUndo={() => void undo()} />;
}

export function LastChangeLine({ last, busy, failure, onUndo }: { last: LastChangeRow; busy: boolean; failure: string | null; onUndo: () => void }) {
  return (
    <div className="flex flex-col gap-1 text-small">
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-fg-muted">{last.why}</span>
        {last.undoable ? (
          <Button size="small" kind="plain" busy={busy} onClick={onUndo}>
            Rückgängig
          </Button>
        ) : null}
      </div>
      <Failure text={failure} />
    </div>
  );
}
