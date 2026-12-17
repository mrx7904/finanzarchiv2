import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { Button } from "./Button";
import { nextOption, Segmented, Switch } from "./Toggle";
import { Consequences, focusFirst } from "./Dialog";
import { DenseRow, FilterMark, GroupHead } from "./List";
import { LoadingRows } from "./Loading";
import { type Active, type Choice, type ChoiceOption, LIST_MOST, choices, edge, moved, place, reveals, step, typed } from "./chooseLogic";
import { ChooseField } from "./Choose";
import { ValueRow } from "./Values";
import { Failure } from "./Failure";
import { TextField } from "./Field";
import { NOTHING_CHANGED } from "../bindings";

describe("the switch and the segmented choice", () => {
  it("name themselves and say their state for a screen reader", () => {
    const on = renderToStaticMarkup(<Switch label="Nachdenken" checked onChange={() => undefined} />);
    expect(on).toContain('role="switch"');
    expect(on).toContain('aria-checked="true"');
    expect(on).toMatch(/<label for="[^"]+"[^>]*>Nachdenken<\/label>/);
    const segments = renderToStaticMarkup(
      <Segmented label="Größe" value="m" onChange={() => undefined} options={[{ value: "s", label: "Klein" }, { value: "m", label: "Mittel" }, { value: "l", label: "Groß" }]} />,
    );
    expect(segments).toContain('role="radiogroup" aria-label="Größe"');
    expect(segments.match(/aria-checked="true"/g)).toHaveLength(1);
    expect(segments.match(/tabindex="0"/g)).toHaveLength(1);
  });

  it("move with the arrow keys around the ends", () => {
    const options = [{ value: "s" }, { value: "m" }, { value: "l" }];
    expect(nextOption(options, "m", "ArrowRight")?.value).toBe("l");
    expect(nextOption(options, "l", "ArrowRight")?.value).toBe("s");
    expect(nextOption(options, "s", "ArrowLeft")?.value).toBe("l");
    expect(nextOption(options, "s", "Enter")).toBeUndefined();
  });
});

describe("the dense row and the head of a group", () => {
  it("is 40 px high, keeps its height with its actions, and the head stays at the top", () => {
    const row = renderToStaticMarkup(
      <DenseRow lead="03.11." title="Beispiel Markt" detail="Lebensmittel" figure="34,12 €" onSelect={() => undefined} actions={<Button kind="plain" size="small" icon="more" label="Mehr" />} />,
    );
    expect(row).toContain("h-(--dense-height)");
    expect(row).toContain('role="option"');
    expect(row).toMatch(/opacity-0[^"]*group-hover:opacity-100/);
    expect(renderToStaticMarkup(<GroupHead title="November 2026" figures="+2.594,40 €" />)).toContain("sticky top-0");
  });
});

describe("loading", () => {
  it("shows nothing within the first 200 ms", () => {
    expect(renderToStaticMarkup(<LoadingRows loading />)).toBe("");
  });
});

describe("a read value, a filter mark and what a dialog removes", () => {
  it("say where a value stands, how a filter goes, and what goes and stays", () => {
    const value = renderToStaticMarkup(<ValueRow name="Brutto" value="119,00 €" source="checked" amount />);
    expect(value).toContain("stimmt");
    expect(value).toContain("tabular-nums");
    expect(renderToStaticMarkup(<FilterMark label="Beispiel Markt" onClear={() => undefined} />)).toContain('aria-label="Filter „Beispiel Markt“ entfernen"');
    const listed = renderToStaticMarkup(<Consequences goes={["Das Dokument"]} stays={["Die Buchung"]} />);
    expect(listed).toContain("Geht");
    expect(listed).toContain("Bleibt");
  });
});

describe("the focus of a dialog", () => {
  function fake(nodes: { field?: boolean; buttons: string[] }) {
    const focus = vi.fn();
    const buttons = nodes.buttons.map((kind) => ({ dataset: { kind }, focus: () => focus(kind) }));
    const dialog = {
      querySelector: () => (nodes.field ? { focus: () => focus("field") } : null),
      querySelectorAll: () => buttons,
    };
    focusFirst(dialog as unknown as HTMLElement);
    return focus;
  }

  it("goes to the field, else to the safe action, never to the close button", () => {
    expect(fake({ field: true, buttons: ["secondary", "primary"] })).toHaveBeenCalledWith("field");
    expect(fake({ buttons: ["secondary", "danger"] })).toHaveBeenCalledWith("secondary");
    expect(fake({ buttons: ["primary"] })).toHaveBeenCalledWith("primary");
  });

  it("lets a Button be the trigger of a Menu", () => {
    const button = renderToStaticMarkup(<Button ref={() => undefined} popoverTarget="m" aria-haspopup="menu" kind="secondary">Importieren</Button>);
    expect(button.toLowerCase()).toContain('popovertarget="m"');
    expect(button).toContain('data-kind="secondary"');
  });
});

describe("the field that chooses from a list", () => {
  const list: Choice[] = [
    { value: "", label: "Jeder Zustand" },
    { value: "p", label: "prüfen", count: 12 },
    { value: "d", label: "doppelt?" },
    { value: "l", label: "läuft", disabled: true },
    { value: "g", label: "gelesen" },
    { value: "b", label: "bestätigt" },
  ];

  it("moves with the arrows past a disabled entry and stops at the ends", () => {
    expect(step(list, 2, 1)).toBe(4);
    expect(step(list, 4, -1)).toBe(2);
    expect(step(list, 5, 1)).toBe(5);
    expect(step(list, 0, -1)).toBe(0);
    expect(edge(list, "first")).toBe(0);
    expect(edge([{ value: "x", label: "x", disabled: true }, { value: "y", label: "y" }], "first")).toBe(1);
    expect(edge(list, "last")).toBe(5);
  });

  it("finds the entry that begins with what was typed, after the current one, without a disabled one", () => {
    expect(typed(list, 0, "g")).toBe(4);
    expect(typed(list, 0, "PRÜ")).toBe(1);
    expect(typed(list, 0, "pru")).toBe(1);
    expect(typed(list, 0, "l")).toBe(0);
    expect(typed(list, 0, "x")).toBe(0);
    const twice: Choice[] = [{ value: "1", label: "Gas" }, { value: "2", label: "Garten" }, { value: "3", label: "Geld" }];
    expect(typed(twice, 0, "g")).toBe(1);
    expect(typed(twice, 1, "gg")).toBe(2);
    expect(typed(twice, 2, "ggg")).toBe(0);
  });

  it("keeps the dividing lines and group titles out of the choices", () => {
    const options: ChoiceOption[] = [{ value: "", label: "Alle" }, { divider: true }, { group: "Ausgaben" }, { value: "m", label: "Miete" }];
    expect(choices(options).map((one) => one.value)).toEqual(["", "m"]);
  });

  it("opens under its field, at least as wide, turns upward without room below and never leaves the window", () => {
    const window = { width: 1440, height: 900 };
    const field = { top: 100, bottom: 134, left: 40, width: 180 };
    const under = place(field, { width: 120, height: 200 }, window);
    expect(under).toEqual({ top: 138, left: 40, width: 180, maxHeight: LIST_MOST, up: false });
    const low = { top: 800, bottom: 834, left: 1380, width: 180 };
    const upward = place(low, { width: 240, height: 400 }, window);
    expect(upward.up).toBe(true);
    expect(upward.top).toBe(800 - 4 - LIST_MOST);
    expect(upward.left + upward.width).toBeLessThanOrEqual(1440 - 8);
    const long = place(field, { width: 200, height: 2000 }, window);
    expect(long.maxHeight).toBe(LIST_MOST);
  });

  it("scrolls to the row the keys moved to, never to the row under the pointer", () => {
    const opened: Active = { at: 3, by: "keys" };
    expect(reveals(opened)).toBe(true);
    // The wheel scrolls the list under a resting pointer: each row passing under it is tinted and nothing scrolls.
    const passed = [14, 15, 16].reduce((before, at) => moved(before, at, "pointer"), opened);
    expect(passed).toEqual({ at: 16, by: "pointer" });
    expect(reveals(passed)).toBe(false);
    expect(moved(passed, 16, "pointer")).toBe(passed);
    const keyed = moved(passed, 16, "keys");
    expect(keyed).toEqual({ at: 16, by: "keys" });
    expect(reveals(keyed)).toBe(true);
    expect(moved(keyed, 16, "keys")).not.toBe(keyed);
    expect(reveals({ at: -1, by: "keys" })).toBe(false);
  });
});

describe("the closed field that chooses", () => {
  it("is a combobox with its list, named by its label, and shows the chosen entry", () => {
    const html = renderToStaticMarkup(<ChooseField label="Zustand" value="p" onChange={() => undefined} options={[{ value: "", label: "Jeder Zustand" }, { value: "p", label: "prüfen", count: 12 }]} />);
    expect(html).toContain('role="combobox"');
    expect(html).toContain('aria-haspopup="listbox"');
    expect(html).toContain('aria-expanded="false"');
    expect(html).toContain('role="listbox"');
    expect(html).toMatch(/aria-selected="true"[^>]*>.*prüfen/);
    expect(html).not.toContain("<select");
  });
});

describe("the failure where the owner acted", () => {
  it("says that nothing changed as a quiet notice, and a refusal as an alert", () => {
    const notice = renderToStaticMarkup(<Failure text={NOTHING_CHANGED} />);
    expect(notice).toContain('role="status"');
    expect(notice).not.toContain("text-danger");
    const refused = renderToStaticMarkup(<Failure text="Die Kategorie gibt es schon." />);
    expect(refused).toContain('role="alert"');
    expect(refused).toContain("text-danger");
    expect(renderToStaticMarkup(<Failure text={null} />)).toBe("");
  });
});

describe("the note under a field", () => {
  it("says that nothing changed as a quiet notice, never as a fault of the value", () => {
    const notice = renderToStaticMarkup(<TextField label="Name" value="Probe" onChange={() => undefined} error={NOTHING_CHANGED} />);
    expect(notice).toContain('role="status"');
    expect(notice).not.toContain("text-danger");
    expect(notice).not.toContain("aria-invalid");
    const refused = renderToStaticMarkup(<TextField label="Name" value="" onChange={() => undefined} error="Der Name fehlt." />);
    expect(refused).toContain("text-danger");
    expect(refused).toContain('aria-invalid="true"');
  });
});
