// The line of a chart that draws itself, apart from the axis and the marks around it (.fa-uncover in components.css).
import type { ReactNode } from "react";

/** A line drawn from its first day to its last, its soft area running out below it. A new key draws it anew. */
export function DrawnLine({ box, area, children }: { box: { width: number; height: number }; area: string; children: ReactNode }) {
  const viewBox = `0 0 ${box.width} ${box.height}`;
  return (
    <span aria-hidden className="fa-uncover absolute -inset-x-1 inset-y-0">
      <span className="absolute inset-0">
        <span className="absolute inset-x-1 inset-y-0">
          {area && (
            <svg viewBox={viewBox} preserveAspectRatio="none" className="fa-area absolute inset-0 size-full">
              <path d={area} fill="var(--cat-1)" fillOpacity={0.12} />
            </svg>
          )}
          <svg viewBox={viewBox} preserveAspectRatio="none" className="absolute inset-0 size-full overflow-visible">
            {children}
          </svg>
        </span>
      </span>
    </span>
  );
}
