import { createContext, useContext, useEffect, useState, type RefObject } from "react";

// The four steps of a view (#84, knowledge/decision-views.md): a larger screen shows more, not the same larger. The step
// follows the room the view really has, after the sidebar, a folded column and the size Klein, Mittel or Groß (#53),
// never the window, and the owner never chooses it.

export type Step = "S" | "M" | "L" | "XL";

/** The thresholds of the drafts (docs/entwurf-layout/), to be held against the owner's screens. */
export const STEPS = { m: 1_800, l: 3_000, lHeight: 1_800, xl: 4_200 } as const;

/** The step of a view with this room. A view wide enough for L but lower than its height takes M. */
export function stepOf(width: number, height: number): Step {
  if (width >= STEPS.xl) return "XL";
  if (width >= STEPS.l && height >= STEPS.lHeight) return "L";
  if (width >= STEPS.m) return "M";
  return "S";
}

/** Whether a step shows at least what another shows: every step shows all a smaller one does. */
export function atLeast(step: Step, than: Step): boolean {
  const order: Step[] = ["S", "M", "L", "XL"];
  return order.indexOf(step) >= order.indexOf(than);
}

/** The step of the element, followed while it changes size. Only the step changes state, not every pixel. */
export function useStep(view: RefObject<HTMLElement | null>): Step {
  const [step, setStep] = useState<Step>("S");
  useEffect(() => {
    const element = view.current;
    if (!element) return;
    const measure = () => setStep(stepOf(element.clientWidth, element.clientHeight));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [view]);
  return step;
}

/** The step of the view in the frame of the window, measured once by the AppShell for every view. */
export const ViewStep = createContext<Step>("S");

/** The step of the view this piece stands in. */
export function useViewStep(): Step {
  return useContext(ViewStep);
}
