// The tooltip of every chart piece: on hover and on keyboard focus of a mark it says what the mark is, its amount and
// the figure its chart compares (tipLogic.ts). It is drawn on the surface of the menu (`bg-raised`, `shadow-raised`),
// so it reads alike in light and dark. It lies in a portal on the body, outside the figure, so the colors of a chart
// stay the ramp, the states and the panel (the rule of scripts/check-views.mjs), and above every panel and scroll box.
// It never takes the pointer and stands beside its mark, never on it (`placeTip`), so a click on a mark still leads to
// its bookings. Its fade is CSS on the duration tokens, so it stops under reduced motion (tokens.css).
import { createContext, Fragment, useLayoutEffect, useMemo, useRef, useState, type FocusEvent, type KeyboardEvent, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import { ABOVE, placeTip, type Side, type Tip } from "./tipLogic";
import { cn } from "./motion";

/** The wait before the first tip, so a pointer that crosses a chart on its way does not light every mark. */
const TIP_DELAY_MS = 120;
/** A tip that went less than this ago comes back at once, so moving from mark to mark never waits. */
const WARM_MS = 300;

type Shown = { mark: Element; key: string; tip: Tip };
/** Hides the tip that stands now, of whichever chart: one tip in the window, so every chart shares it. */
let standing: (() => void) | null = null;
type TipControl = {
  /** Shows the tip of `key` beside `mark`; `now` skips the wait, as the keyboard does. */
  show: (mark: Element, key: string, now?: boolean) => void;
  hide: () => void;
};

/** The control of the tip of the chart around, for a piece that finds its mark itself (the point of a line). */
export const TipContext = createContext<TipControl | null>(null);

/**
 * The tip of one chart: what its figure listens to, and the layer to draw. `tipOf` turns the `data-tip` of a mark into
 * its tip, `order` names the sides of the mark the tip tries first.
 */
export function useChartTip(tipOf: ((key: string) => Tip | null) | undefined, order: Side[] = ABOVE) {
  const { shown, shownRef, control } = useTipControl(tipOf);
  useHiddenWhenMoved(shown, control);
  /** Escape closes the tip and nothing else while a tip stands; else it goes on to what it does in the view. */
  const onEscape = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== "Escape" || !shownRef.current) return;
    control.hide();
    event.stopPropagation();
  };
  return { control, handlers: handlersOf(control), onEscape, layer: shown ? <TipLayer shown={shown} order={order} /> : null };
}

/** The tip shown, and the control that shows it after a short wait, at once from mark to mark and on focus. */
function useTipControl(tipOf: ((key: string) => Tip | null) | undefined) {
  const [shown, setShown] = useState<Shown | null>(null);
  const tipOfRef = useRef(tipOf);
  const shownRef = useRef<Shown | null>(null);
  const timer = useRef<number | null>(null);
  const lastSeen = useRef(0);
  useLayoutEffect(() => {
    tipOfRef.current = tipOf;
    shownRef.current = shown;
  });

  const control = useMemo<TipControl>(() => {
    const cancel = () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
      timer.current = null;
    };
    const put = (next: Shown | null) => {
      if (shownRef.current && !next) lastSeen.current = Date.now();
      // One tip in the window: the pointer on one chart and the focus on another never show two.
      if (next && standing !== hide) standing?.();
      standing = next ? hide : standing === hide ? null : standing;
      shownRef.current = next;
      setShown(next);
    };
    const hide = () => {
      cancel();
      if (shownRef.current) put(null);
    };
    const show = (mark: Element, key: string, now = false) => {
      const current = shownRef.current;
      if (current && current.mark === mark && current.key === key) return;
      const tip = tipOfRef.current?.(key) ?? null;
      cancel();
      if (!tip) {
        hide();
        return;
      }
      if (now || current || Date.now() - lastSeen.current < WARM_MS) {
        put({ mark, key, tip });
        return;
      }
      timer.current = window.setTimeout(() => {
        timer.current = null;
        put({ mark, key, tip });
      }, TIP_DELAY_MS);
    };
    return { show, hide };
  }, []);
  return { shown, shownRef, control };
}

/** A tip stands only while what it points at stands where it was. */
function useHiddenWhenMoved(shown: Shown | null, control: TipControl) {
  useLayoutEffect(() => {
    if (!shown) return;
    const hide = () => control.hide();
    window.addEventListener("scroll", hide, { capture: true, passive: true });
    window.addEventListener("resize", hide);
    window.addEventListener("blur", hide);
    return () => {
      window.removeEventListener("scroll", hide, { capture: true });
      window.removeEventListener("resize", hide);
      window.removeEventListener("blur", hide);
    };
  }, [shown, control]);
  useLayoutEffect(() => () => control.hide(), [control]);
}

function markOf(target: EventTarget | null, figure: Element) {
  const mark = target instanceof Element ? target.closest("[data-tip]") : null;
  return mark && figure.contains(mark) ? mark : null;
}

function handlersOf(control: TipControl) {
  return {
    onPointerOver: (event: PointerEvent<HTMLElement>) => {
      const mark = markOf(event.target, event.currentTarget);
      if (mark) control.show(mark, mark.getAttribute("data-tip") ?? "");
      // A piece that finds its marks itself (`data-tip-area`) shows and hides its own.
      else if (!(event.target instanceof Element && event.target.closest("[data-tip-area]"))) control.hide();
    },
    onPointerLeave: () => control.hide(),
    onFocus: (event: FocusEvent<HTMLElement>) => {
      const mark = markOf(event.target, event.currentTarget);
      if (mark) control.show(mark, mark.getAttribute("data-tip") ?? "", true);
    },
    onBlur: (event: FocusEvent<HTMLElement>) => {
      if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) control.hide();
    },
  };
}

function TipLayer({ shown, order }: { shown: Shown; order: Side[] }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const node = ref.current;
    if (!node) return;
    // The scheme of the chart, so a tip of a panel in dark is dark when the window around is light (the showcase).
    node.style.colorScheme = getComputedStyle(shown.mark).colorScheme;
    const size = node.getBoundingClientRect();
    const view = document.documentElement;
    // A part of a stack stands beside its whole column (`data-tip-column`), at the height of the part.
    const mark = shown.mark.getBoundingClientRect();
    const column = (shown.mark.closest("[data-tip-column]") ?? shown.mark).getBoundingClientRect();
    const box = { left: column.left, right: column.right, top: mark.top, bottom: mark.bottom };
    const place = placeTip(box, { width: size.width, height: size.height }, { width: view.clientWidth, height: view.clientHeight }, order);
    node.style.left = `${place.left}px`;
    node.style.top = `${place.top}px`;
    node.dataset.side = place.side;
  }, [shown, order]);
  const { tip } = shown;
  return createPortal(
    <div
      ref={ref}
      data-chart-tip
      aria-hidden
      className="fa-tip pointer-events-none fixed top-0 left-0 z-[100] w-max max-w-[min(20rem,calc(100vw-16px))] rounded-row bg-raised px-3 py-2 text-small text-fg shadow-raised"
    >
      <div className="font-medium">{tip.title}</div>
      <div className="mt-1 grid grid-cols-[minmax(0,auto)_auto] items-center gap-x-4 gap-y-0.5">
        {tip.rows.map((row, at) => (
          <Fragment key={`${row.label}-${at}`}>
            <span className="flex min-w-0 items-center gap-1.5 text-fg-muted">
              {row.swatch && <span className={cn("shrink-0", row.line ? "h-[3px] w-3 rounded-full" : "size-[9px] rounded-[2px]")} style={{ background: row.swatch }} />}
              <span className="truncate">{row.label}</span>
            </span>
            <span className={cn("text-right whitespace-nowrap tabular-nums", row.strong && "font-semibold")}>{row.value}</span>
          </Fragment>
        ))}
      </div>
      {tip.note && <div className="mt-1 text-fg-muted tabular-nums">{tip.note}</div>}
    </div>,
    document.body,
  );
}
