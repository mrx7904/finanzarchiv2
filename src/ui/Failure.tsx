import { NOTHING_CHANGED } from "../bindings";
import { cn } from "./motion";

/**
 * What the core refused or failed at, in its German words, where the owner acted. That nothing changed is no failure:
 * it stands as a quiet notice. Nothing without a text.
 */
export function Failure({ text, className }: { text: string | null | undefined; className?: string }) {
  if (!text) return null;
  const notice = text === NOTHING_CHANGED;
  return (
    <p role={notice ? "status" : "alert"} className={cn("text-small", notice ? "text-fg-muted" : "text-danger", className)}>
      {text}
    </p>
  );
}
