import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { Button, Icon, cn } from "../ui";
import { PageImage } from "./PageImage";
import { KEYS, isMac, keyLabel } from "../keys";
import { MOST_ZOOM, type Zoom, pageStep, requestWidth, screenRatio, zoomLabel, zoomStep, zoomWidth } from "./pages";
import { GAP, useReader } from "./useReader";

// The page of a document with its tools under it: the page and the count with back and forward, smaller and larger from
// "Ganze Seite", and "Groß lesen". A document of one page shows no paging. The page is asked from the core at the
// width it is shown, so it stays sharp at 200 %. The column keeps the room of its scroll bar, so a page that grows
// higher than its box does not narrow it and ask again. `overlay` draws on the image of a page, such as the marked
// place of a question in Prüfen, and is asked per page, so a mark shows only on its own page.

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

/** One fitted page at "Ganze Seite", else all pages under each other, each asked only near the view. */
function Pages({ reader, document, name, pages, overlay, className }: { reader: ReturnType<typeof useReader>; document: number; name: string; pages: number; overlay?: (page: number) => ReactNode; className?: string }) {
  const { view, zoom, page, column, dragging, handlers } = reader;
  const request = column === null ? 0 : requestWidth(column, zoom, screenRatio());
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

function PageTools({ page, pages, zoom, onPage, onZoom, onLarge }: { page: number; pages: number; zoom: Zoom; onPage: (page: number) => void; onZoom: (zoom: Zoom) => void; onLarge?: () => void }) {
  const toolClass = "flex size-7 items-center justify-center rounded-[6px] text-fg-muted transition-quick hover:bg-hover hover:text-fg disabled:opacity-40";
  return (
    <div className="flex h-9 shrink-0 items-center gap-0.5 rounded-row bg-raised px-1 text-small whitespace-nowrap shadow-raised">
      {pages > 1 && (
        <>
          <button type="button" aria-label="Vorige Seite" disabled={page <= 1} onClick={() => onPage(pageStep(page, pages, -1))} className={toolClass}>
            <Icon name="back" size={15} />
          </button>
          <span className="px-1.5 font-medium tabular-nums">
            {page} von {pages}
          </span>
          <button type="button" aria-label="Nächste Seite" disabled={page >= pages} onClick={() => onPage(pageStep(page, pages, 1))} className={toolClass}>
            <Icon name="chevronRight" size={15} />
          </button>
          <span aria-hidden className="mx-1 h-4 w-px bg-line-strong" />
        </>
      )}
      <button type="button" aria-label="Kleiner" disabled={zoom === "fit"} onClick={() => onZoom(zoomStep(zoom, -1))} className={toolClass}>
        <span aria-hidden className="text-[16px] leading-none">−</span>
      </button>
      <button type="button" onClick={() => onZoom("fit")} className="min-w-22 px-1 text-center font-medium tabular-nums">
        {zoomLabel(zoom)}
      </button>
      <button type="button" aria-label="Größer" disabled={zoom === MOST_ZOOM} onClick={() => onZoom(zoomStep(zoom, 1))} className={toolClass}>
        <Icon name="plus" size={15} />
      </button>
      {onLarge && (
        <>
          <span aria-hidden className="mx-1 h-4 w-px bg-line-strong" />
          <button type="button" aria-label="Groß lesen" title={`Groß lesen (${keyLabel(KEYS.large, isMac)})`} onClick={onLarge} className={toolClass}>
            <Icon name="upDown" size={15} />
          </button>
        </>
      )}
    </div>
  );
}

/**
 * "Groß lesen": the document over the whole window without the sidebar, the pages as small images at the left, the
 * tools in a bar at the top. Esc and "Schließen" lead back, the arrow and page keys turn pages. The small image of the
 * current page stays in view while the pages scroll.
 */
export function ReadLarge({ document, name, pages, onClose }: { document: number; name: string; pages: number; onClose: () => void }) {
  const reader = useReader({ document, pages, start: 1, startZoom: "fit" });
  const { page, goTo } = reader;
  const nav = useRef<HTMLElement>(null);
  // A modal dialog of the system: it takes the focus and keeps it, so the arrows and Entf never reach the list behind it.
  const box = useRef<HTMLDialogElement>(null);
  // Closed before it leaves the page, so the focus goes back where it was and does not fall to the body.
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
