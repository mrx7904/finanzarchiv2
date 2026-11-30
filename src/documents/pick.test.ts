import { describe, expect, it } from "vitest";
import { keepPicked, nothingPicked, pick } from "./pick";

const order = [10, 11, 12, 13, 14];
const plain = { toggle: false, range: false };
const toggle = { toggle: true, range: false };
const range = { toggle: false, range: true };

describe("choosing several rows (#72)", () => {
  it("chooses one by a click, adds and takes away by Strg", () => {
    let state = pick(nothingPicked, 11, plain, order);
    expect(state).toEqual({ chosen: 11, picked: [11], anchor: 11 });
    state = pick(state, 13, toggle, order);
    expect(state.picked).toEqual([11, 13]);
    expect(state.chosen).toBe(13);
    state = pick(state, 13, toggle, order);
    expect(state.picked).toEqual([11]);
    expect(state.chosen).toBe(11);
    expect(pick(state, 14, plain, order).picked).toEqual([14]);
  });

  it("chooses a range by Umschalt from the last row clicked, either way", () => {
    let state = pick(nothingPicked, 11, plain, order);
    state = pick(state, 13, range, order);
    expect(state.picked).toEqual([11, 12, 13]);
    state = pick(state, 10, range, order);
    expect(state.picked).toEqual([10, 11]);
    expect(pick(nothingPicked, 12, range, order).picked).toEqual([12]);
  });

  it("keeps only the rows still there after a reload", () => {
    const state = { chosen: 13, picked: [11, 13], anchor: 11 };
    expect(keepPicked(state, new Set([11, 12]))).toEqual({ chosen: 11, picked: [11], anchor: 11 });
    expect(keepPicked(state, new Set())).toEqual({ chosen: null, picked: [], anchor: null });
  });
});
