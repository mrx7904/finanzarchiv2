import { useEffect, useState } from "react";
import { commands } from "../bindings";

/** Why the local model does not answer, `null` while it does (#76): for the views that stay empty without it. */
export function useModelMissing(): string | null {
  const [missing, setMissing] = useState<string | null>(null);
  useEffect(() => {
    // failure: a status that did not load says nothing here, Einstellungen › Modell shows its failure.
    void commands.modelStatus().then((result) => {
      if (result.status === "ok") setMissing(result.data.installed ? null : (result.data.problem ?? "Das lokale Modell antwortet nicht."));
    });
  }, []);
  return missing;
}
