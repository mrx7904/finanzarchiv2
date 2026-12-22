// A figure whose digits roll to their value, as the drum of a counter does: from nothing when it comes, from the
// figure before when it changes. The text comes ready from the core and stays the text of the page, so a screen reader,
// a copy and the find of the page have it; the drum of each digit is drawn beside it by CSS (components.css), so it
// stops under reduced motion with every other transition.
// After the idea of NumberFlow (number-flow.barvian.me, MIT) and the "Number Ticker" of Magic UI, drawn for this app:
// both want a number and format it themselves, the figures here come as text.
import type { CSSProperties } from "react";
import { cn } from "./motion";

const DIGIT = /\d/;

export function RollingFigure({ value, className }: { value: string; className?: string }) {
  const letters = [...value];
  return (
    <span className={cn("whitespace-nowrap tabular-nums", className)}>
      {letters.map((letter, at) => {
        // Counted from the right, so the cents stay the cents when the figure gains a digit at its left.
        const place = letters.length - at;
        if (!DIGIT.test(letter)) return <span key={`${place}${letter}`}>{letter}</span>;
        return (
          <span key={place} className="fa-digit" style={{ "--digit": letter, "--place": at } as CSSProperties}>
            {letter}
          </span>
        );
      })}
    </span>
  );
}
