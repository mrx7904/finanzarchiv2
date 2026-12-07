import { describe, expect, it } from "vitest";
import { errorsOf, keptOf, unkept } from "./check-thresholds.mjs";

const decision = [
  "# Decision",
  "",
  "## What stays over a threshold",
  "",
  "| File | Function | Measure | Count | Reason |",
  "|---|---|---|---|---|",
  "| `src/wide.ts` | `wide` | arguments | 6 | K-test |",
  "| `src-tauri/src/long/tests.rs` | the file | lines | 1 182 | K-test |",
  "",
  "## The next part",
  "",
  "| `src/later.ts` | `later` | lines | 70 | stands under another heading |",
].join("\n");

const finding = (file, name, measure, value) => ({ file, line: 3, name, test: false, measure, value });

describe("the step that keeps the thresholds", () => {
  it("reads the rows of the list and no row under another heading", () => {
    expect(keptOf(decision)).toEqual([
      { file: "src/wide.ts", name: "wide", measure: "arguments", most: 6 },
      { file: "src-tauri/src/long/tests.rs", name: null, measure: "lines", most: 1182 },
    ]);
  });

  it("lets a function pass that its row keeps, at its count or under it", () => {
    const kept = keptOf(decision).slice(0, 1);

    expect(unkept([finding("src/wide.ts", "wide", "arguments", 5)], kept)).toEqual({ refused: [], stale: [] });
  });

  it("refuses a function over a threshold that no row keeps", () => {
    const planted = finding("src/check-probe.ts", "probe", "arguments", 5);

    expect(errorsOf([planted], [])).toEqual([
      "src/check-probe.ts:3  probe: arguments 5, over 4 and not kept in knowledge/decision-clean-code.md",
    ]);
  });

  it("refuses a kept function that grew over the count of its row", () => {
    const grown = finding("src/wide.ts", "wide", "arguments", 7);

    expect(unkept([grown], keptOf(decision).slice(0, 1)).refused).toEqual([grown]);
  });

  it("names a row that keeps nothing any more", () => {
    expect(errorsOf([], keptOf(decision).slice(1))).toEqual([
      "src-tauri/src/long/tests.rs  the file: its row in knowledge/decision-clean-code.md keeps lines 1182, and nothing of that name is over its threshold by at most that",
    ]);
  });
});
