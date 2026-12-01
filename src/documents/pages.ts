// Turning pages and zooming a document (#54): pure, for its tests.
import { PAGE_WIDTHS } from "../bindings";

/** "fit" is the whole page in its column; a number is percent of the column's width. */
export type Zoom = "fit" | number;

export const ZOOMS: Zoom[] = ["fit", 50, 75, 100, 125, 150, 200, 300];

/** How much a pinch of the trackpad must grow or shrink the page for one step of the zoom (#75). */
export const PINCH_STEP = 1.2;

/** The whole steps of the zoom a pinch has made since it began: its `scale` is 1 at the start, 2 at twice the size. */
export function pinchSteps(scale: number): number {
  if (!(scale > 0)) return 0;
  // A hair of tolerance, so exactly 1.2 is one step and not 0.9999.
  const steps = Math.log(scale) / Math.log(PINCH_STEP);
  return steps >= 0 ? Math.floor(steps + 1e-9) : Math.ceil(steps - 1e-9);
}

/** The next zoom smaller or larger, stopping at the ends. */
export function zoomStep(zoom: Zoom, delta: 1 | -1): Zoom {
  const at = Math.max(0, ZOOMS.indexOf(zoom));
  return ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, at + delta))] ?? "fit";
}

/** The page after a step, never before the first or after the last. */
export function pageStep(page: number, count: number, delta: number): number {
  return Math.min(Math.max(1, count), Math.max(1, page + delta));
}

export function zoomLabel(zoom: Zoom): string {
  return zoom === "fit" ? "Ganze Seite" : `${zoom} %`;
}

/**
 * The width in pixels to ask the core for, so the page stays sharp on the screen it is shown on. It is one of the
 * widths the core renders (`previews::WIDTHS`), so a column a few pixels narrower or wider asks nothing new (#55).
 */
export function requestWidth(column: number, zoom: Zoom, pixelRatio: number): number {
  const shown = zoom === "fit" ? column : (column * zoom) / 100;
  const wanted = Math.round(shown * Math.max(1, pixelRatio));
  return PAGE_WIDTHS.find((width) => width >= wanted) ?? PAGE_WIDTHS[PAGE_WIDTHS.length - 1] ?? wanted;
}

export type Rect = { left: number; top: number; width: number; height: number };

/**
 * Where an image of `image` pixels stands when it is fitted whole into a box of `box` pixels and centred, as
 * `object-fit: contain` places it. A mark is placed on this rectangle, not on the box, which is wider than a portrait
 * page and higher than a landscape one (#57).
 */
export function containedRect(box: { width: number; height: number }, image: { width: number; height: number }): Rect {
  if (box.width <= 0 || box.height <= 0 || image.width <= 0 || image.height <= 0) return { left: 0, top: 0, width: 0, height: 0 };
  const scale = Math.min(1, box.width / image.width, box.height / image.height);
  const width = image.width * scale;
  const height = image.height * scale;
  return { left: (box.width - width) / 2, top: (box.height - height) / 2, width, height };
}

/** A mark of fractions (left, top, width, height of the page) on the rectangle of the image, in pixels. */
export function markRect(image: Rect, mark: readonly (number | null)[]): Rect {
  const at = (index: number) => mark[index] ?? 0;
  return { left: image.left + at(0) * image.width, top: image.top + at(1) * image.height, width: at(2) * image.width, height: at(3) * image.height };
}

/**
 * The page that fills most of the view while the pages scroll under each other (#56). `boxes` are the pages' tops and
 * bottoms in the coordinates of the view. On a tie the earlier page counts, and with nothing in view the first.
 */
export function currentPage(boxes: readonly { page: number; top: number; bottom: number }[], viewTop: number, viewBottom: number): number {
  let best = boxes[0]?.page ?? 1;
  let most = 0;
  for (const box of boxes) {
    const shown = Math.min(box.bottom, viewBottom) - Math.max(box.top, viewTop);
    if (shown > most) {
      most = shown;
      best = box.page;
    }
  }
  return best;
}

/** What the wheel did at "Ganze Seite" so far: when the last page turn was, and when the wheel last moved. */
export type WheelState = { turnedAt: number; movedAt: number };
export const WHEEL_START: WheelState = { turnedAt: -Infinity, movedAt: -Infinity };

/**
 * One turn of the wheel at "Ganze Seite" is one page (#56). A notch of a mouse wheel turns at most every 250 ms; the
 * small steps of a touchpad, which keep coming while it glides, turn once per gesture, a gesture ending after 250 ms
 * without a step. Returns the page to show and the new state.
 */
export function wheelTurn(page: number, pages: number, deltaY: number, now: number, state: WheelState): { page: number; state: WheelState } {
  const gliding = Math.abs(deltaY) < 50;
  const quiet = gliding ? now - state.movedAt > 250 : now - state.turnedAt > 250;
  const moved = { ...state, movedAt: now };
  if (Math.abs(deltaY) < 1 || !quiet) return { page, state: moved };
  const next = pageStep(page, pages, deltaY > 0 ? 1 : -1);
  return { page: next, state: next === page ? moved : { turnedAt: now, movedAt: now } };
}

/**
 * Where the view scrolls to after a zoom from Strg with the wheel, so the point under the pointer stays (#56).
 * `scroll` and `pointer` are in pixels of the view, `ratio` is the new width of the pages over the old.
 */
export function zoomAnchor(scroll: { left: number; top: number }, pointer: { x: number; y: number }, ratio: number): { left: number; top: number } {
  return { left: Math.max(0, (scroll.left + pointer.x) * ratio - pointer.x), top: Math.max(0, (scroll.top + pointer.y) * ratio - pointer.y) };
}

/** A zoomed page moved by dragging: the scroll position under the pointer, never beyond the edges of the pages (#56). */
export function dragScroll(start: { left: number; top: number }, moved: { x: number; y: number }, most: { left: number; top: number }): { left: number; top: number } {
  const clamp = (value: number, top: number) => Math.min(Math.max(0, value), Math.max(0, top));
  return { left: clamp(start.left - moved.x, most.left), top: clamp(start.top - moved.y, most.top) };
}

/** The width of the pages at a zoom, for the ratio of `zoomAnchor`: "Ganze Seite" counts as the column's width. */
export function zoomWidth(column: number, zoom: Zoom): number {
  return zoom === "fit" ? column : (column * zoom) / 100;
}
