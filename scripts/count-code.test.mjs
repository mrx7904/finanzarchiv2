import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { countFile, filesOf, missingOf, sample, summarize, THRESHOLDS } from "./count-code.mjs";

const root = mkdtempSync(path.join(tmpdir(), "count-code-"));
afterAll(() => rmSync(root, { recursive: true, force: true }));

function written(name, text) {
  mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
  writeFileSync(path.join(root, name), text);
  return countFile(path.join(root, name), name);
}

const statements = (count) => Array.from({ length: count }, (_, at) => `    let step_${at} = ${at};`).join("\n");

describe("the count of clean code", () => {
  it("reports a function over the threshold with its file and line, and none under it", () => {
    const long = THRESHOLDS.code.lines + 1;
    const counted = written("src/long.rs", `fn short() {\n    let one = 1;\n}\n\nfn long_one() {\n${statements(long - 2)}\n}\n`);

    expect(counted.functions.map((one) => [one.name, one.line, one.lines])).toEqual([
      ["short", 1, 3],
      ["long_one", 5, long],
    ]);
    expect(summarize([counted]).over).toEqual({ lines: 1, arguments: 0, depth: 0 });
  });

  it("leaves empty lines and lines of comment out of the length of a function", () => {
    const counted = written("src/spaced.rs", "fn spaced() {\n    // why\n\n    let one = 1;\n}\n");

    expect(counted.functions[0].lines).toBe(3);
  });

  it("counts a line of comment, and no // inside a string", () => {
    const rust = written("src/told.rs", '// a reason\nconst ADDRESS: &str = "http://example.invalid"; // beside\nconst RAW: &str = r#"// no comment"#;\n');
    const script = written("src/told.ts", "/** A doc. */\nconst address = `// ${'// none'} //`;\nconst pattern = /\\/\\/ none/;\n");

    expect(summarize([rust])).toMatchObject({ lines: 3, commentLines: 1, docLines: 0, comments: 2 });
    expect(summarize([script])).toMatchObject({ lines: 3, commentLines: 1, docLines: 1, comments: 1 });
  });

  it("counts the comments of a style sheet, a configuration and a page", () => {
    const counted = [
      written("a.css", "/* why */\n.a { content: '/* none */'; }\n"),
      written("a.toml", '# why\nname = "# none"\n'),
      written("a.html", "<!-- why -->\n<p>text</p>\n"),
    ];

    expect(counted.map((one) => summarize([one]).commentLines)).toEqual([1, 1, 1]);
  });

  it("counts arguments without self and depth by branches, never by a struct or a closure", () => {
    const counted = written(
      "src/deep.rs",
      "impl A {\n    fn deep(&self, a: Map<u8, u8>, b: u8) -> B {\n        for x in a {\n            if x > b {\n                while go() { step(|y| { y }); }\n            }\n        }\n        B { a: 1 }\n    }\n}\n",
    );

    expect(counted.functions[0]).toMatchObject({ name: "deep", arguments: 2, depth: 3 });
  });

  it("finds the functions of the window: named, arrows and those given to a call", () => {
    const counted = written(
      "src/View.tsx",
      "export function View({ a, b }: Props) {\n  const sum = (x: number, y: number): number => {\n    if (x) {\n      return y;\n    }\n    return x;\n  };\n  useEffect(() => {\n    load();\n  }, []);\n  return <p title=\"a\" />;\n}\n",
    );

    expect(counted.functions.map((one) => [one.name, one.line, one.arguments, one.depth])).toEqual([
      ["View", 1, 1, 0],
      ["sum", 2, 2, 1],
      ["(given to useEffect)", 8, 0, 0],
    ]);
    expect(counted.balanced).toBe(true);
  });

  it("leaves the branches of a closure out of the depth of the function it stands in", () => {
    const rust = written("src/closure.rs", "fn outer(items: &[u8]) {\n    let check = |x: &u8| {\n        if *x > 1 {\n            go();\n        }\n    };\n    items.iter().for_each(|x| match x {\n        1 => go(),\n        _ => {}\n    });\n}\n");
    const script = written("src/closure.ts", "export function outer(items: number[]): void {\n  items.forEach((x) => {\n    if (x) {\n      go();\n    }\n  });\n}\n");

    expect(rust.functions.map((one) => [one.name, one.depth])).toEqual([["outer", 0]]);
    expect(script.functions.map((one) => [one.name, one.depth])).toEqual([["outer", 0], ["(given to items.forEach)", 1]]);
  });

  it("finds a method with a return type and an arrow whose return type stands in brackets", () => {
    const counted = written("src/typed.ts", "export const store = {\n  load(id: number, at: string): Promise<{ id: number }> {\n    return fetch(id, at);\n  },\n};\n\nexport const pick = (a: number, b: number): (string | null) => {\n  return null;\n};\n");

    expect(counted.functions.map((one) => [one.name, one.line, one.arguments])).toEqual([
      ["load", 2, 2],
      ["pick", 7, 2],
    ]);
  });

  it("takes no word in the text of an element for a branch", () => {
    const counted = written("src/Hint.tsx", "export function Hint({ name }: Props) {\n  return <p>Wait for {name} if you can</p>;\n}\n");

    expect(counted.functions[0].depth).toBe(0);
  });

  it("keeps a block comment with an empty line in it one comment", () => {
    const counted = written("src/spaced.ts", "/*\n * why\n\n * and why\n */\nexport const one = 1;\n");

    expect(summarize([counted])).toMatchObject({ comments: 1, commentLines: 5 });
  });

  it("names a path that does not exist", () => {
    written("src/there.ts", "export const one = 1;\n");

    expect(missingOf(["src/there.ts", "src/nowhere.ts"], root)).toEqual(["src/nowhere.ts"]);
  });

  it("holds a test to the thresholds of tests: a test file, a module under cfg(test), and never a describe", () => {
    const inFile = written("src/own.rs", "fn code() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn proves() {}\n}\n");
    written("src/lib.rs", "#[cfg(test)]\nmod helper;\n");
    const declared = written("src/helper.rs", "pub fn helps() {}\n");
    const window = written("src/a.test.ts", 'describe("a", () => {\n  it("b", () => {\n    expect(1).toBe(1);\n  });\n});\n');

    expect(inFile.functions.map((one) => one.test)).toEqual([false, true]);
    expect(inFile.testLines).toBe(4);
    expect(declared.functions[0].test).toBe(true);
    expect(window.functions.map((one) => one.name)).toEqual(["(given to it)"]);
  });

  it("names a file whose braces do not close", () => {
    expect(written("src/open.ts", "function open() {\n").balanced).toBe(false);
  });

  it("counts the same twice and draws the same comments for one seed", () => {
    for (let at = 0; at < 30; at += 1) written(`many/f${at}.rs`, `// comment ${at}\nfn f${at}() {}\n`);
    const count = () => filesOf(["many"], root).map((name) => countFile(path.join(root, name), name));
    const drawn = (seed) => sample(count(), 5, seed).map((one) => one.text);

    expect(summarize(count())).toEqual(summarize(count()));
    expect(drawn(7)).toEqual(drawn(7));
    expect(drawn(7)).toHaveLength(5);
    expect(drawn(7)).not.toEqual(drawn(8));
  });

  it("never reads what is generated", () => {
    written("src/bindings.ts", "// generated\n");
    written("src/kept.ts", "// kept\n");

    expect(filesOf(["src/bindings.ts", "src/kept.ts"], root)).toEqual(["src/kept.ts"]);
  });

  it("holds the thresholds the decision names", () => {
    const decision = readFileSync(path.join(import.meta.dirname, "..", "knowledge", "decision-clean-code.md"), "utf8");
    const row = (name) => new RegExp(`\\| ${name} \\| (\\d[\\d ]*) \\| (\\d[\\d ]*) \\|`).exec(decision)?.slice(1, 3).map((cell) => Number(cell.replace(/ /g, "")));

    expect(row("Lines of a function")).toEqual([THRESHOLDS.code.lines, THRESHOLDS.tests.lines]);
    expect(row("Arguments of a function")).toEqual([THRESHOLDS.code.arguments, THRESHOLDS.tests.arguments]);
    expect(row("Depth of a function")).toEqual([THRESHOLDS.code.depth, THRESHOLDS.tests.depth]);
    expect(row("Lines of a file")).toEqual([THRESHOLDS.code.file, THRESHOLDS.tests.file]);
  });
});
