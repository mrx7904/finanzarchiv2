import type { ReactNode } from "react";

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-5 min-w-5 items-center justify-center rounded-[4px] bg-canvas px-1 font-sans text-small text-fg-muted shadow-[inset_0_-1px_0_var(--line-strong),0_0_0_1px_var(--line)]">
      {children}
    </kbd>
  );
}
