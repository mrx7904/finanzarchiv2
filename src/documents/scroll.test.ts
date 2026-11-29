// #56: the pages under each other, the wheel, Strg with the wheel and dragging a zoomed page.
import { describe, expect, it } from "vitest";
import { WHEEL_START, currentPage, dragScroll, wheelTurn, zoomAnchor } from "./pages";

const column = (count: number, height: number, gap = 12) => Array.from({ length: count }, (_, at) => ({ page: at + 1, top: at * (height + gap), bottom: at * (height + gap) + height }));

describe("the current page while scrolling (#56)", () => {
  it("is the page that fills most of the view", () => {
    const boxes = column(5, 1000);
    expect(currentPage(boxes, 0, 700)).toBe(1);
    expect(currentPage(boxes, 600, 1300)).toBe(1);
    expect(currentPage(boxes, 700, 1400)).toBe(2);
    expect(currentPage(boxes, 4048, 4748)).toBe(5);
  });

  it("takes the earlier page on a tie and the first with nothing in view", () => {
    expect(currentPage([{ page: 1, top: 0, bottom: 100 }, { page: 2, top: 100, bottom: 200 }], 50, 150)).toBe(1);
    expect(currentPage(column(3, 100), 5000, 5100)).toBe(1);
    expect(currentPage([], 0, 100)).toBe(1);
  });
});

describe("the wheel at Ganze Seite (#56)", () => {
  it("turns one page per notch of a mouse wheel and stops at the first and the last page", () => {
    let turn = wheelTurn(1, 3, 100, 0, WHEEL_START);
    expect(turn.page).toBe(2);
    expect(wheelTurn(turn.page, 3, 100, 100, turn.state).page).toBe(2);
    turn = wheelTurn(turn.page, 3, 100, 400, turn.state);
    expect(turn.page).toBe(3);
    expect(wheelTurn(3, 3, 100, 1000, turn.state).page).toBe(3);
    expect(wheelTurn(1, 3, -100, 0, WHEEL_START).page).toBe(1);
    expect(wheelTurn(2, 3, -100, 0, WHEEL_START).page).toBe(1);
  });

  it("turns once per gliding gesture of a touchpad", () => {
    let state = WHEEL_START;
    let page = 1;
    for (let now = 0; now < 1500; now += 16) ({ page, state } = wheelTurn(page, 10, 8, now, state));
    expect(page).toBe(2);
    ({ page, state } = wheelTurn(page, 10, 8, 1500 + 300, state));
    expect(page).toBe(3);
  });
});

describe("zooming and dragging (#56)", () => {
  it("keeps the point under the pointer where it is", () => {
    // The point 300 px into the pages, under the pointer at 100 px; twice as wide puts it at 600 px.
    expect(zoomAnchor({ left: 200, top: 0 }, { x: 100, y: 50 }, 2)).toEqual({ left: 500, top: 50 });
    expect(zoomAnchor({ left: 0, top: 0 }, { x: 100, y: 100 }, 0.5)).toEqual({ left: 0, top: 0 });
  });

  it("moves the view against the drag and ends at the edges of the pages", () => {
    const most = { left: 400, top: 3000 };
    expect(dragScroll({ left: 200, top: 1000 }, { x: 50, y: -100 }, most)).toEqual({ left: 150, top: 1100 });
    expect(dragScroll({ left: 200, top: 1000 }, { x: 500, y: 2000 }, most)).toEqual({ left: 0, top: 0 });
    expect(dragScroll({ left: 200, top: 1000 }, { x: -500, y: -5000 }, most)).toEqual({ left: 400, top: 3000 });
    expect(dragScroll({ left: 0, top: 0 }, { x: -50, y: -50 }, { left: -10, top: 0 })).toEqual({ left: 0, top: 0 });
  });
});
