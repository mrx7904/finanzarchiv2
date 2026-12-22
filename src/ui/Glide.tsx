// The tint of the chosen one in a row of choices, one layer that glides from the old choice to the new instead of going
// out here and on there: the views of the sidebar, the rows of a list, the segments, the hits of the quick search. It
// reads where the chosen one stands from the page itself, so whatever chooses (a click, a key, a jump) moves it. Each
// choice keeps a tint of its own for the moment before it is placed and while several rows are chosen
// (`data-glides`, components.css).
// The layer measured against its row is adapted from Beautiful UI "Glide Menu" (github.com/slev12397/beautiful-ui,
// components/primitives/GlideMenu.tsx, MIT, Copyright (c) 2026 Shane Levine).
import { useLayoutEffect, useRef } from "react";
import { cn } from "./motion";

type GlideProps = {
  /** The attribute that says which one is chosen, with its value. */
  of: "aria-selected=true" | "aria-current=page" | "aria-checked=true" | "data-selected=true";
  className?: string;
};

/** Stands first in the box of the choices, which is `relative`. */
export function Glide({ of, className }: GlideProps) {
  const layer = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const glide = layer.current;
    const box = glide?.parentElement;
    if (!glide || !box) return;
    const [attribute = "", value = ""] = of.split("=");
    const place = () => placeOver(glide, box, `[${attribute}="${value}"]`);
    place();
    const chosen = new MutationObserver(place);
    chosen.observe(box, { subtree: true, childList: true, attributes: true, attributeFilter: [attribute] });
    const sized = new ResizeObserver(place);
    sized.observe(box);
    return () => {
      chosen.disconnect();
      sized.disconnect();
    };
  }, [of]);
  return <span ref={layer} aria-hidden data-glide className={cn("fa-glide pointer-events-none absolute top-0 left-0 rounded-row bg-selected", className)} />;
}

/** Lays the layer over the one chosen. Without one, or with several, it goes, and the next choice finds it in place. */
function placeOver(glide: HTMLElement, box: HTMLElement, chosen: string) {
  const [one, second] = box.querySelectorAll<HTMLElement>(chosen);
  if (!one || second) {
    delete box.dataset.glides;
    return;
  }
  const { left, top } = placeIn(box, one);
  glide.style.width = `${one.offsetWidth}px`;
  glide.style.height = `${one.offsetHeight}px`;
  glide.style.translate = `${left}px ${top}px`;
  // Placed before it glides, so the first choice does not fly in from the corner.
  if (box.dataset.glides === undefined) void glide.offsetWidth;
  box.dataset.glides = "";
}

/** Where `one` stands in `box`, by the layout: a dialog that still grows as it opens would falsify what is seen. */
function placeIn(box: HTMLElement, one: HTMLElement) {
  let left = 0;
  let top = 0;
  for (let at: Element | null = one; at instanceof HTMLElement && at !== box; at = at.offsetParent) {
    left += at.offsetLeft;
    top += at.offsetTop;
  }
  return { left, top };
}
