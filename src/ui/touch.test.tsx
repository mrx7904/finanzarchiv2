import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { barAt } from "./Charts";
import { RollingFigure } from "./Rolling";
import { Stamp, stampDay } from "./Stamp";
import { playStamp, soundsOn } from "./sound";

describe("the rolling figure", () => {
  const html = renderToStaticMarkup(<RollingFigure value="-1.204,50 €" />);

  it("keeps the figure as the text of the page", () => {
    expect(html.replace(/<[^>]+>/g, "")).toBe("-1.204,50 €");
  });

  it("gives a drum to each digit and to nothing else", () => {
    expect([...html.matchAll(/--digit:(\d)/g)].map((match) => match[1]).join("")).toBe("120450");
  });
});

describe("the stamp", () => {
  it("writes the day as an office does", () => {
    expect(stampDay("2026-03-01")).toBe("1. MÄRZ 2026");
    expect(stampDay("2026-12-22")).toBe("22. DEZ. 2026");
  });

  it("is drawn for the eye only, the answer itself is told elsewhere", () => {
    const html = renderToStaticMarkup(<Stamp kind="deleted" day="2026-03-01" />);
    expect(html).toContain('aria-hidden="true"');
    expect(html).toContain("GELÖSCHT");
  });
});

describe("the sounds", () => {
  it("are off until the owner turns them on, and then no audio is opened", () => {
    const opened = vi.fn();
    vi.stubGlobal("AudioContext", opened);
    expect(soundsOn()).toBe(false);
    playStamp();
    expect(opened).not.toHaveBeenCalled();
    vi.unstubAllGlobals();
  });
});

describe("a rising bar", () => {
  it("knows its place in the row and the line it rises from", () => {
    expect(barAt(3, 0.25)).toEqual({ "--at": 3, "--axis": "25%" });
  });
});
