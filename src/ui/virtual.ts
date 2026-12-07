// A long list draws only the rows in view and a few around them, so a list of thousands of rows opens and scrolls like
// one of fifty. Every row of such a list has one height, read from the first row drawn.
import { useEffect, useLayoutEffect, useState, type RefObject } from "react";

/** The rows drawn before one is measured. */
const FIRST_ROWS = 40;
/** The height of the view in pixels until it is measured. */
const FIRST_VIEW_HEIGHT = 800;

/** The rows to draw and the room above and below them, for a list scrolled to `top` in a view of `height` pixels. */
export function windowOf(top: number, height: number, row: number, count: number, overscan = 12): { start: number; end: number; above: number; below: number } {
  if (count === 0 || row <= 0) return { start: 0, end: Math.min(count, FIRST_ROWS), above: 0, below: 0 };
  const start = Math.max(0, Math.floor(top / row) - overscan);
  const end = Math.min(count, Math.ceil((top + height) / row) + overscan);
  return { start, end, above: start * row, below: (count - end) * row };
}

export function useWindow(view: RefObject<HTMLElement | null>, count: number) {
  const [scroll, setScroll] = useState({ top: 0, height: FIRST_VIEW_HEIGHT });
  const [row, setRow] = useState(0);
  useEffect(() => {
    const element = view.current;
    if (!element) return;
    const read = () => setScroll({ top: element.scrollTop, height: element.clientHeight });
    read();
    element.addEventListener("scroll", read, { passive: true });
    const observer = new ResizeObserver(read);
    observer.observe(element);
    return () => {
      element.removeEventListener("scroll", read);
      observer.disconnect();
    };
  }, [view]);
  // The height of one row and the gap below it, read once rows stand; it changes with the size of the view.
  useLayoutEffect(() => {
    const rows = view.current?.querySelectorAll<HTMLElement>("[role='option']");
    const first = rows?.[0];
    const second = rows?.[1];
    if (!first) return;
    const measured = second ? second.offsetTop - first.offsetTop : first.offsetHeight;
    if (measured > 0 && measured !== row) setRow(measured);
  });
  return { ...windowOf(scroll.top, scroll.height, row, count), row };
}
