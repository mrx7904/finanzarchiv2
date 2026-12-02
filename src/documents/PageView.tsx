import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Icon, cn } from "../ui";
import { PageImage } from "./PageImage";
import { KEYS, keyLabel, onMac } from "../keys";
import { WHEEL_START, type Zoom, currentPage, dragScroll, pageStep, pinchSteps, requestWidth, wheelTurn, zoomAnchor, zoomLabel, zoomStep, zoomWidth } from "./pages";

// The page of a document with its tools under it (#54): the page and the count with back and forward, smaller and
// larger from "Ganze Seite", and "Groß lesen". A document of one page shows no paging. The page is asked from the core
// at the width it is shown, so it stays sharp at 200 %. The column keeps the room of its scroll bar, so a page that
// grows higher than its box does not narrow it and ask again (#55). `overlay` draws on the image of a page, such as the
// marked place of a question in Prüfen, and is asked per page, so a mark shows only on its own page (#57).
//
// Read as in a PDF reader (#56): zoomed, the pages stand under each other and scroll by the wheel, the count follows
// the page that fills most of the view, and a page is moved by dragging it. At "Ganze Seite" one turn of the wheel is
// one page. Strg (⌘ on the Mac) with the wheel zooms and keeps the point under the pointer.

/** The room between two pages and above the first, in pixels. */
const GAP = 12;

/** Pages, zoom, wheel and drag of one reading place, shared by the page column and "Groß lesen". */
function useReader({ document, pages, start, startZoom, inset = 0 }: { document: number; pages: number; start: number; startZoom: Zoom; inset?: number }) {
  const [page, setPage] = useState(start);
  const [zoom, setZoom] = useState<Zoom>(startZoom);
  // Unknown until measured, so no page is asked at a width it is not shown at.
  const [width, setWidth] = useState<number | null>(null);
  const [dragging, setDragging] = useState(false);
  const view = useRef<HTMLDivElement>(null);
  const column = width === null ? null : Math.max(0, width - inset);
  // What the next render scrolls to: a page, or the point under the pointer after a zoom.
  const pending = useRef<{ page: number } | { anchor: { x: number; y: number }; ratio: number } | null>({ page: start });
  const state = useRef({ page, zoom, column, wheel: WHEEL_START });
  state.current = { ...state.current, page, zoom, column };

  useEffect(() => {
    const element = view.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setWidth(Math.round(entry.contentRect.width));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const goTo = useCallback(
    (target: number) => {
      const next = pageStep(target, pages, 0);
      setPage(next);
      pending.current = { page: next };
      setScrollTick((tick) => tick + 1);
    },
    [pages],
  );
  const [scrollTick, setScrollTick] = useState(0);

  useEffect(() => goTo(start), [document, start, goTo]);
  // Turning to the page of another reading keeps the zoom, another document starts at its own.
  useEffect(() => setZoom(startZoom), [document, startZoom]);

  // Scrolls after the pages of the new zoom or the new page stand.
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

  // The count follows the page that fills most of the view.
  const onScroll = () => {
    const element = view.current;
    if (!element || state.current.zoom === "fit") return;
    const box = element.getBoundingClientRect();
    const boxes = [...element.querySelectorAll<HTMLElement>("[data-page]")].map((at) => {
      const rect = at.getBoundingClientRect();
      return { page: Number(at.dataset.page), top: rect.top, bottom: rect.bottom };
    });
    const now = currentPage(boxes, box.top, box.bottom);
    if (now !== state.current.page) setPage(now);
  };

  // The wheel needs a listener that may prevent the zoom of the whole window, which React's passive one may not.
  useEffect(() => {
    const element = view.current;
    if (!element) return;
    const onWheel = (event: WheelEvent) => {
      const { zoom: was, column: wide, page: at } = state.current;
      if (event.ctrlKey || event.metaKey) {
        event.preventDefault();
        const next = zoomStep(was, event.deltaY < 0 ? 1 : -1);
        if (next === was) return;
        const box = element.getBoundingClientRect();
        pending.current = was === "fit" || wide === null ? { page: at } : { anchor: { x: event.clientX - box.left, y: event.clientY - box.top }, ratio: zoomWidth(wide, next) / zoomWidth(wide, was) };
        setZoom(next);
        return;
      }
      if (was !== "fit") return;
      event.preventDefault();
      const turned = wheelTurn(at, pages, event.deltaY, event.timeStamp, state.current.wheel);
      state.current.wheel = turned.state;
      if (turned.page !== at) setPage(turned.page);
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    // Two fingers pinching on the trackpad of the Mac (#75): WebKit gives gesture events with the scale since the
    // pinch began (GestureEvent, Safari Desktop), each whole step of it one step of the zoom around the pointer.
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
      const { zoom: was, column: wide, page: at } = state.current;
      let next = was;
      for (let step = pinched; step !== steps; step += Math.sign(steps - pinched)) next = zoomStep(next, steps > pinched ? 1 : -1);
      pinched = steps;
      if (next === was) return;
      const box = element.getBoundingClientRect();
      pending.current = was === "fit" || wide === null ? { page: at } : { anchor: { x: gesture.clientX - box.left, y: gesture.clientY - box.top }, ratio: zoomWidth(wide, next) / zoomWidth(wide, was) };
      setZoom(next);
    };
    element.addEventListener("gesturestart", onGestureStart);
    element.addEventListener("gesturechange", onGestureChange);
    return () => {
      element.removeEventListener("wheel", onWheel);
      element.removeEventListener("gesturestart", onGestureStart);
      element.removeEventListener("gesturechange", onGestureChange);
    };
  }, [pages]);

  // A zoomed page is moved by dragging it; a click without a move stays a click.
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
    if (!from.moved && Math.hypot(moved.x, moved.y) < 4) return;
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

  const zoomTo = (next: Zoom) => {
    pending.current = { page };
    setZoom(next);
  };

  return {
    page,
    zoom,
    column,
    goTo,
    zoomTo,
    view,
    dragging,
    handlers: { onScroll, onPointerDown, onPointerMove, onPointerUp, onPointerCancel: onPointerUp, onDragStart: (event: React.DragEvent) => event.preventDefault() },
  };
}

type PageViewProps = {
  document: number;
  name: string;
  pages: number;
  page?: number;
  onLarge?: () => void;
  overlay?: (page: number) => ReactNode;
  /** Prüfen starts at the column's width, so the marked place stands on the page. */
  startZoom?: Zoom;
};

export function PageView({ document, name, pages, page: start = 1, onLarge, overlay, startZoom = "fit" }: PageViewProps) {
  const reader = useReader({ document, pages, start, startZoom });
  return (
    <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-2">
      <Pages reader={reader} document={document} name={name} pages={pages} overlay={overlay} className="w-full flex-1" />
      <PageTools page={reader.page} pages={pages} zoom={reader.zoom} onPage={reader.goTo} onZoom={reader.zoomTo} onLarge={onLarge} />
    </div>
  );
}

/** The pages: one fitted page at "Ganze Seite", else all pages under each other, asked only near the view. */
function Pages({ reader, document, name, pages, overlay, className }: { reader: ReturnType<typeof useReader>; document: number; name: string; pages: number; overlay?: (page: number) => ReactNode; className?: string }) {
  const { view, zoom, page, column, dragging, handlers } = reader;
  const ratio = typeof window === "undefined" ? 1 : window.devicePixelRatio;
  const request = column === null ? 0 : requestWidth(column, zoom, ratio);
  return (
    <div
      ref={view}
      data-pages
      {...handlers}
      className={cn(
        "relative min-h-0",
        zoom === "fit" ? "flex items-center justify-center overflow-hidden" : "overflow-auto [scrollbar-gutter:stable] select-none",
        zoom !== "fit" && (dragging ? "cursor-grabbing" : "cursor-grab"),
        className,
      )}
    >
      {column === null ? null : zoom === "fit" ? (
        <div className="relative flex h-full max-h-full items-center justify-center">
          <PageImage document={document} page={page} width={request} label={`Seite ${page} von ${name}`} fit overlay={overlay?.(page)} />
        </div>
      ) : (
        <div className="mx-auto flex flex-col" style={{ width: zoomWidth(column, zoom), gap: GAP, paddingBlock: GAP }}>
          {Array.from({ length: Math.max(1, pages) }, (_, at) => at + 1).map((number) => (
            <div key={number} data-page={number}>
              <PageImage document={document} page={number} width={request} label={`Seite ${number} von ${name}`} className="rounded-control shadow-panel" overlay={overlay?.(number)} near />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function PageTools({ page, pages, zoom, onPage, onZoom, onLarge }: { page: number; pages: number; zoom: Zoom; onPage: (page: number) => void; onZoom: (zoom: Zoom) => void; onLarge?: () => void }) {
  const key = "flex size-7 items-center justify-center rounded-[6px] text-fg-muted transition-quick hover:bg-hover hover:text-fg disabled:opacity-40";
  return (
    <div className="flex h-9 shrink-0 items-center gap-0.5 rounded-row bg-raised px-1 text-small whitespace-nowrap shadow-raised">
      {pages > 1 && (
        <>
          <button type="button" aria-label="Vorige Seite" disabled={page <= 1} onClick={() => onPage(pageStep(page, pages, -1))} className={key}>
            <Icon name="back" size={15} />
          </button>
          <span className="px-1.5 font-medium tabular-nums">
            {page} von {pages}
          </span>
          <button type="button" aria-label="Nächste Seite" disabled={page >= pages} onClick={() => onPage(pageStep(page, pages, 1))} className={key}>
            <Icon name="chevronRight" size={15} />
          </button>
          <span aria-hidden className="mx-1 h-4 w-px bg-line-strong" />
        </>
      )}
      <button type="button" aria-label="Kleiner" disabled={zoom === "fit"} onClick={() => onZoom(zoomStep(zoom, -1))} className={key}>
        <span aria-hidden className="text-[16px] leading-none">−</span>
      </button>
      <button type="button" onClick={() => onZoom("fit")} className="min-w-22 px-1 text-center font-medium tabular-nums">
        {zoomLabel(zoom)}
      </button>
      <button type="button" aria-label="Größer" disabled={zoom === 300} onClick={() => onZoom(zoomStep(zoom, 1))} className={key}>
        <Icon name="plus" size={15} />
      </button>
      {onLarge && (
        <>
          <span aria-hidden className="mx-1 h-4 w-px bg-line-strong" />
          <button type="button" aria-label="Groß lesen" title={`Groß lesen (${keyLabel(KEYS.large, onMac)})`} onClick={onLarge} className={key}>
            <Icon name="upDown" size={15} />
          </button>
        </>
      )}
    </div>
  );
}


/**
 * "Groß lesen": the document over the whole window without the sidebar, the pages as small images at the left, the
 * pages at their zoom, the tools in a bar at the top. Esc and "Schließen" lead back; the arrow and page keys turn pages,
 * Strg with the wheel zooms. The small image of the current page stays in view while the pages scroll (#56).
 */
export function ReadLarge({ document, name, pages, onClose }: { document: number; name: string; pages: number; onClose: () => void }) {
  const reader = useReader({ document, pages, start: 1, startZoom: "fit" });
  const { page, goTo } = reader;
  const nav = useRef<HTMLElement>(null);
  // A modal dialog of the system (#138): it takes the focus and keeps it, so the arrows and Entf never reach the list
  // behind it.
  const box = useRef<HTMLDialogElement>(null);
  // Closed before it leaves the page, and the focus goes back where it was (#151): it fell to the body.
  useLayoutEffect(() => {
    const dialog = box.current;
    const before = window.document.activeElement instanceof HTMLElement ? window.document.activeElement : null;
    if (dialog && !dialog.open) dialog.showModal();
    return () => {
      dialog?.close();
      before?.focus();
    };
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
      else if (event.key === "ArrowRight" || event.key === "PageDown" || event.key === "ArrowDown") goTo(pageStep(page, pages, 1));
      else if (event.key === "ArrowLeft" || event.key === "PageUp" || event.key === "ArrowUp") goTo(pageStep(page, pages, -1));
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [page, pages, goTo, onClose]);
  useEffect(() => {
    nav.current?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: "nearest" });
  }, [page]);
  return (
    <dialog
      ref={box}
      aria-label={`${name} groß lesen`}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      className="fixed inset-0 z-40 m-0 flex h-full max-h-none w-full max-w-none flex-col border-0 bg-canvas p-0 text-fg"
    >
      <header className="flex h-(--bar-height) shrink-0 items-center gap-3 border-b border-line px-4">
        <span className="min-w-0 flex-1 truncate font-medium">{name}</span>
        <PageTools page={page} pages={pages} zoom={reader.zoom} onPage={goTo} onZoom={reader.zoomTo} />
        <Button kind="primary" onClick={onClose}>
          Schließen
        </Button>
      </header>
      <div className="flex min-h-0 flex-1">
        {pages > 1 && (
          <nav ref={nav} aria-label="Seiten" className="flex w-36 shrink-0 flex-col gap-2 overflow-y-auto border-r border-line p-3">
            {Array.from({ length: pages }, (_, at) => at + 1).map((number) => (
              <button key={number} type="button" aria-label={`Seite ${number}`} aria-current={number === page ? "page" : undefined} onClick={() => goTo(number)} className={cn("rounded-[4px] p-0.5", number === page ? "ring-2 ring-accent" : "hover:bg-hover")}>
                <PageImage document={document} page={number} width={160} label={`Seite ${number}`} className="rounded-[3px] shadow-panel" />
              </button>
            ))}
          </nav>
        )}
        <Pages reader={reader} document={document} name={name} pages={pages} className="flex-1 p-6" />
      </div>
    </dialog>
  );
}
