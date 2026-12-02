import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { heatText } from "./chartGeometry";
import { colorIn, contrast, luminance, readBlock, type Scheme, type Tokens } from "./contrast";

// Where each text color stands. A new text or surface token gets its pairs here, the last test refuses one without.
const SURFACES = ["--canvas", "--sidebar", "--surface", "--raised", "--field", "--hover", "--selected"];
const PAIRS: [text: string, backgrounds: string[]][] = [
  ["--fg", SURFACES],
  ["--fg-muted", SURFACES],
  ["--fg-accent", ["--canvas", "--sidebar", "--surface", "--raised", "--hover"]],
  ["--on-accent", ["--accent", "--accent-hover"]],
  ["--on-window-close", ["--window-close"]],
  ["--ok", ["--surface", "--raised"]],
  ["--warn", ["--surface", "--raised"]],
  ["--danger", ["--danger-soft", "--surface", "--raised", "--hover", "--selected"]],
];
const TEXT_TOKENS = PAIRS.map(([text]) => text);
const BACKGROUND_TOKENS = [...new Set(PAIRS.flatMap(([, backgrounds]) => backgrounds))];
const SCHEMES: Scheme[] = ["light", "dark"];

const tokensCss = readFileSync("src/ui/tokens.css", "utf8");
const root = readBlock(tokensCss, ":root");

describe("contrast", () => {
  it("computes the ratio of WCAG", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 5);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
    expect(luminance("#fff")).toBe(1);
  });

  it("reads the right half of light-dark()", () => {
    const tokens: Tokens = new Map([["--x", "light-dark(#111111, #eeeeee)"]]);
    expect(colorIn(tokens, "--x", "light")).toBe("#111111");
    expect(colorIn(tokens, "--x", "dark")).toBe("#eeeeee");
  });
});

describe("the text of tokens.css", () => {
  for (const scheme of SCHEMES) {
    for (const [text, backgrounds] of PAIRS) {
      for (const background of backgrounds) {
        it(`${text} on ${background} in ${scheme} reaches 4.5 to 1`, () => {
          const ratio = contrast(colorIn(root, text, scheme), colorIn(root, background, scheme));
          expect(ratio, `${ratio.toFixed(2)} to 1`).toBeGreaterThanOrEqual(4.5);
        });
      }
    }
  }
});

describe("the ramp of the categories (#84)", () => {
  const ramp = [1, 2, 3, 4, 5, 6].map((at) => `--cat-${at}`);
  for (const scheme of SCHEMES) {
    it(`stands apart from the panel and from its neighbor in a stack in ${scheme}`, () => {
      const panel = colorIn(root, "--surface", scheme);
      const colors = ramp.map((name) => colorIn(root, name, scheme));
      for (const color of colors) expect(contrast(color, panel), `${color} on the panel`).toBeGreaterThanOrEqual(1.5);
      colors.slice(1).forEach((color, at) => expect(contrast(color, colors[at] ?? color), `${color} beside its neighbor`).toBeGreaterThanOrEqual(1.4));
      // The strongest first: each step is weaker against the panel than the one before.
      const against = colors.map((color) => contrast(color, panel));
      expect([...against].sort((a, b) => b - a)).toEqual(against);
    });

    // The figures in a cell of the grid of category by month stand on the gray of its step (chartGeometry.heatText).
    it(`carries the figures of the grid on each gray in ${scheme}`, () => {
      ramp.forEach((name, at) => {
        const text = heatText(at + 1).slice("var(".length, -1);
        const ratio = contrast(colorIn(root, text, scheme), colorIn(root, name, scheme));
        expect(ratio, `${text} on ${name}: ${ratio.toFixed(2)} to 1`).toBeGreaterThanOrEqual(4.5);
      });
    });
  }
});

describe("the token file", () => {
  it("declares every color of the pairs as an opaque hex color in both schemes", () => {
    for (const name of [...TEXT_TOKENS, ...BACKGROUND_TOKENS]) {
      for (const scheme of SCHEMES) expect(colorIn(root, name, scheme)).toMatch(/^#[0-9a-f]{6}$/i);
    }
  });

  it("pairs every text color and every surface it declares", () => {
    const colorTokens = [...tokensCss.matchAll(/--color-([\w-]+):\s*var\((--[\w-]+)\)/g)].map((m) => m[2] ?? "");
    const unpaired = colorTokens.filter(
      (name) =>
        (/^--(fg|on-|ok$|warn$|danger$)/.test(name) && !TEXT_TOKENS.includes(name)) ||
        (/^--(canvas|sidebar|surface|raised|field|hover|selected)$/.test(name) && !BACKGROUND_TOKENS.includes(name)),
    );
    expect(unpaired).toEqual([]);
  });
});

describe("a subtree with a scheme of its own", () => {
  // The build lowers light-dark() into custom properties that a token resolves where it is declared, so the tokens must
  // be declared again on every element with data-theme, or "Hell" in Darstellung shows dark in the installed app.
  it("declares the tokens on [data-theme] as well as on the root", () => {
    const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
    const block = css.slice(css.search(/:root,\s*\[data-theme\]\s*\{/));
    expect(css).toMatch(/:root,\s*\[data-theme\]\s*\{/);
    expect(block.slice(0, block.indexOf("\n}"))).toContain("--canvas: light-dark(");
  });
});
