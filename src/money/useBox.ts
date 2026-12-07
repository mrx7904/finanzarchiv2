import { useLayoutEffect, useState } from "react";

/**
 * The width and the height of an element, followed while it changes; both 0 until it is measured. The element is
 * followed itself, so one drawn anew in another place of the view is measured there.
 */
export function useBox(): [(element: HTMLElement | null) => void, { width: number; height: number }] {
  const [element, setElement] = useState<HTMLElement | null>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    if (!element) return;
    const measure = () => setSize({ width: element.clientWidth, height: element.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [element]);
  return [setElement, size];
}
