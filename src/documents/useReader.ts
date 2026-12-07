// Pages, zoom, wheel and drag of one reading place, shared by the page column and "Groß lesen". Read as in a PDF
// reader: zoomed, the pages stand under each other and scroll by the wheel, the count follows the page that fills most
// of the view, and a page is moved by dragging it. At "Ganze Seite" one turn of the wheel is one page. Strg (⌘ on the
// Mac) with the wheel zooms and keeps the point under the pointer.
import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { WHEEL_START, type WheelState, type Zoom, currentPage, dragScroll, pageStep, pinchSteps, wheelTurn, zoomAnchor, zoomStep, zoomWidth } from "./pages";

/** The room between two pages and above the first, in pixels. */
export const GAP = 12;
/** How far a pointer moves before a press on a zoomed page is a drag and no click, in pixels. */
const DRAG_LEAST_PX = 4;

/** What the next render scrolls to: a page, or the point under the pointer after a zoom. */
type Pending = { page: number } | { anchor: { x: number; y: number }; ratio: number } | null;
/** The newest values, for the listeners that are registered once. */
type Latest = { page: number; zoom: Zoom; column: number | null; wheel: WheelState };

export function useReader({ document, pages, start, startZoom, inset = 0 }: { document: number; pages: number; start: number; startZoom: Zoom; inset?: number }) {
  const [page, setPage] = useState(start);
  const [zoom, setZoom] = useState<Zoom>(startZoom);
  const view = useRef<HTMLDivElement>(null);
  const width = useMeasuredWidth(view);
  const column = width === null ? null : Math.max(0, width - inset);
  const pending = useRef<Pending>({ page: start });
  const latest = useRef<Latest>({ page, zoom, column, wheel: WHEEL_START });
  latest.current = { ...latest.current, page, zoom, column };
  const [scrollTick, setScrollTick] = useState(0);
  const goTo = useCallback(
    (target: number) => {
      const next = pageStep(target, pages, 0);
      setPage(next);
      pending.current = { page: next };
      setScrollTick((tick) => tick + 1);
    },
    [pages],
  );
  useEffect(() => goTo(start), [document, start, goTo]);
  // Turning to the page of another reading keeps the zoom, another document starts at its own.
  useEffect(() => setZoom(startZoom), [document, startZoom]);
  usePendingScroll(view, pending, { zoom, scrollTick, column });
  useWheelAndPinch(view, { pages, latest, pending, setPage, setZoom });
  const drag = useDragScroll(view, zoom);
  const zoomTo = (next: Zoom) => {
    pending.current = { page };
    setZoom(next);
  };
  const onScroll = () => followScroll(view, latest, setPage);
  return { page, zoom, column, goTo, zoomTo, view, dragging: drag.dragging, handlers: { onScroll, ...drag.handlers } };
}

/** The width of the view; unknown until measured, so no page is asked at a width it is not shown at. */
function useMeasuredWidth(view: RefObject<HTMLDivElement | null>) {
  const [width, setWidth] = useState<number | null>(null);
  useEffect(() => {
    const element = view.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setWidth(Math.round(entry.contentRect.width));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return width;
}

/** Scrolls after the pages of the new zoom or the new page stand. */
function usePendingScroll(view: RefObject<HTMLDivElement | null>, pending: RefObject<Pending>, { zoom, scrollTick, column }: { zoom: Zoom; scrollTick: number; column: number | null }) {
  useLayoutEffect(() => {
    const element = view.current;
    const wanted = pending.current;
    if (!element || !wanted || zoom === "fit") return;
    pending.current = null;
    if ("page" in wanted) {
      const target = element.querySelector<HTMLElement>(`[data-page="${wanted.page}"]`);
      if (target) element.scrollTop = target.getBoundingClientRect().top - element.getBoundingClientRect().top + element.scrollTop - GAP;
    } else {
      const to = zoomAnchor({ left: element.scrollLeft, top: element.scrollTop }, wanted.anchor, wanted.ratio);
      element.scrollLeft = to.left;
      element.scrollTop = to.top;
    }
  }, [zoom, scrollTick, column]);
}

/** The count follows the page that fills most of the view. */
function followScroll(view: RefObject<HTMLDivElement | null>, latest: RefObject<Latest>, setPage: (page: number) => void) {
  const element = view.current;
  if (!element || latest.current.zoom === "fit") return;
  const box = element.getBoundingClientRect();
  const boxes = [...element.querySelectorAll<HTMLElement>("[data-page]")].map((at) => {
    const rect = at.getBoundingClientRect();
    return { page: Number(at.dataset.page), top: rect.top, bottom: rect.bottom };
  });
  const now = currentPage(boxes, box.top, box.bottom);
  if (now !== latest.current.page) setPage(now);
}

/** The scroll that keeps the point under the pointer when the zoom changes from `was` to `next`, or the page at "Ganze Seite". */
function aroundPointer(element: HTMLElement, latest: Latest, next: Zoom, pointer: { clientX: number; clientY: number }): Pending {
  const { zoom: was, column: width, page } = latest;
  if (was === "fit" || width === null) return { page };
  const box = element.getBoundingClientRect();
  return { anchor: { x: pointer.clientX - box.left, y: pointer.clientY - box.top }, ratio: zoomWidth(width, next) / zoomWidth(width, was) };
}

type WheelParts = { pages: number; latest: RefObject<Latest>; pending: RefObject<Pending>; setPage: (page: number) => void; setZoom: (zoom: Zoom) => void };

/** The wheel needs a listener that may prevent the zoom of the whole window, which React's passive one may not. */
function useWheelAndPinch(view: RefObject<HTMLDivElement | null>, { pages, latest, pending, setPage, setZoom }: WheelParts) {
  useEffect(() => {
    const element = view.current;
    if (!element) return;
    const zoomAround = (next: Zoom, pointer: { clientX: number; clientY: number }) => {
      pending.current = aroundPointer(element, latest.current, next, pointer);
      setZoom(next);
    };
    const onWheel = (event: WheelEvent) => {
      const { zoom: was, page: at } = latest.current;
      if (event.ctrlKey || event.metaKey) {
        event.preventDefault();
        const next = zoomStep(was, event.deltaY < 0 ? 1 : -1);
        if (next !== was) zoomAround(next, event);
        return;
      }
      if (was !== "fit") return;
      event.preventDefault();
      const turned = wheelTurn(at, pages, event.deltaY, event.timeStamp, latest.current.wheel);
      latest.current.wheel = turned.state;
      if (turned.page !== at) setPage(turned.page);
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    const pinch = pinchListeners(latest, zoomAround);
    element.addEventListener("gesturestart", pinch.onGestureStart);
    element.addEventListener("gesturechange", pinch.onGestureChange);
    return () => {
      element.removeEventListener("wheel", onWheel);
      element.removeEventListener("gesturestart", pinch.onGestureStart);
      element.removeEventListener("gesturechange", pinch.onGestureChange);
    };
  }, [pages]);
}

/**
 * Two fingers pinching on the trackpad of the Mac: WebKit gives gesture events with the scale since the pinch began
 * (GestureEvent, Safari Desktop), each whole step of it one step of the zoom around the pointer.
 */
function pinchListeners(latest: RefObject<Latest>, zoomAround: (next: Zoom, pointer: { clientX: number; clientY: number }) => void) {
  let pinched = 0;
  const onGestureStart = (event: Event) => {
    event.preventDefault();
    pinched = 0;
  };
  const onGestureChange = (event: Event) => {
    event.preventDefault();
    const gesture = event as Event & { scale: number; clientX: number; clientY: number };
    const steps = pinchSteps(gesture.scale);
    if (steps === pinched) return;
    const was = latest.current.zoom;
    let next = was;
    for (let step = pinched; step !== steps; step += Math.sign(steps - pinched)) next = zoomStep(next, steps > pinched ? 1 : -1);
    pinched = steps;
    if (next !== was) zoomAround(next, gesture);
  };
  return { onGestureStart, onGestureChange };
}

/** A zoomed page is moved by dragging it; a click without a move stays a click. */
function useDragScroll(view: RefObject<HTMLDivElement | null>, zoom: Zoom) {
  const [dragging, setDragging] = useState(false);
  const drag = useRef<{ x: number; y: number; left: number; top: number; moved: boolean } | null>(null);
  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    const element = view.current;
    if (!element || zoom === "fit" || event.button !== 0 || event.pointerType !== "mouse") return;
    drag.current = { x: event.clientX, y: event.clientY, left: element.scrollLeft, top: element.scrollTop, moved: false };
  };
  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    const element = view.current;
    const from = drag.current;
    if (!element || !from) return;
    const moved = { x: event.clientX - from.x, y: event.clientY - from.y };
    if (!from.moved && Math.hypot(moved.x, moved.y) < DRAG_LEAST_PX) return;
    if (!from.moved) {
      from.moved = true;
      element.setPointerCapture(event.pointerId);
      setDragging(true);
    }
    const to = dragScroll(from, moved, { left: element.scrollWidth - element.clientWidth, top: element.scrollHeight - element.clientHeight });
    element.scrollLeft = to.left;
    element.scrollTop = to.top;
  };
  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>) => {
    const from = drag.current;
    drag.current = null;
    if (!from?.moved) return;
    view.current?.releasePointerCapture(event.pointerId);
    setDragging(false);
    // The click that ends a drag is not a click. It follows the release at once, if at all, so a later click stays one.
    const swallow = (click: MouseEvent) => click.stopPropagation();
    window.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", swallow, { capture: true }), 0);
  };
  return { dragging, handlers: { onPointerDown, onPointerMove, onPointerUp, onPointerCancel: onPointerUp, onDragStart: (event: React.DragEvent) => event.preventDefault() } };
}
