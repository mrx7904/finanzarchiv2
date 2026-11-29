import { cn } from "./motion";

/** What the core refused or failed at, in its German words, where the owner acted (#59). Nothing without a text. */
export function Failure({ text, className }: { text: string | null | undefined; className?: string }) {
  return text ? (
    <p role="alert" className={cn("text-small text-danger", className)}>
      {text}
    </p>
  ) : null;
}
