// The logic of a field that chooses from a list (#74), pure for its tests: which entry the keys move to, which entry
// typed letters find, and where the opened list stands.

/** An entry of the list: a choice, a dividing line, or the title of a group. */
export type ChoiceOption = { value: string; label: string; disabled?: boolean; count?: number | string } | { divider: true } | { group: string };

export type Choice = Extract<ChoiceOption, { value: string }>;

export function isChoice(option: ChoiceOption): option is Choice {
  return "value" in option;
}

/** The entries that can be chosen, in their order, with their place among all entries. */
export function choices(options: readonly ChoiceOption[]): Choice[] {
  return options.filter(isChoice);
}

/** The next entry that is not disabled, from `at` in the direction `step`, stopping at the ends. */
export function step(list: readonly Choice[], at: number, delta: 1 | -1): number {
  for (let next = at + delta; next >= 0 && next < list.length; next += delta) if (!list[next]?.disabled) return next;
  return at;
}

/** The first or the last entry that is not disabled. */
export function edge(list: readonly Choice[], end: "first" | "last"): number {
  const order = end === "first" ? list.map((_, at) => at) : list.map((_, at) => list.length - 1 - at);
  return order.find((at) => !list[at]?.disabled) ?? -1;
}

const fold = (text: string) =>
  text
    .toLocaleLowerCase("de-DE")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "");

/**
 * The entry whose label begins with what was typed, searched after the current one and then from the top, as a native
 * field does. A letter typed again and again steps through the entries that begin with it.
 */
export function typed(list: readonly Choice[], at: number, text: string): number {
  if (!text) return at;
  const wanted = fold(text);
  const repeated = [...wanted].every((letter) => letter === wanted[0]);
  const search = repeated ? wanted.slice(0, 1) : wanted;
  const start = repeated || wanted.length === 1 ? at + 1 : at;
  for (let offset = 0; offset < list.length; offset += 1) {
    const index = (start + offset) % list.length;
    const entry = list[index];
    if (entry && !entry.disabled && fold(entry.label).startsWith(search)) return index;
  }
  return at;
}

export type Placement = { top: number; left: number; width: number; maxHeight: number; up: boolean };

/** The most the list is high before it scrolls inside. */
export const LIST_MOST = 320;
const GAP = 4;
const EDGE = 8;

/**
 * Where the opened list stands: under its field and at least as wide, turned upward when there is not room below for
 * it and there is more above, never outside the window.
 */
export function place(field: { top: number; bottom: number; left: number; width: number }, list: { width: number; height: number }, window: { width: number; height: number }): Placement {
  const wanted = Math.min(list.height, LIST_MOST);
  const below = window.height - field.bottom - GAP - EDGE;
  const above = field.top - GAP - EDGE;
  const up = below < wanted && above > below;
  const room = Math.max(0, up ? above : below);
  const maxHeight = Math.min(LIST_MOST, room);
  const height = Math.min(wanted, maxHeight);
  const width = Math.min(Math.max(field.width, list.width), window.width - 2 * EDGE);
  const left = Math.max(EDGE, Math.min(field.left, window.width - width - EDGE));
  const top = up ? field.top - GAP - height : field.bottom + GAP;
  return { top, left, width, maxHeight, up };
}

/** What moved the tinted row of the opened list: the keys, opening included, or the pointer on a row. */
export type Mover = "keys" | "pointer";
export type Active = { at: number; by: Mover };

/**
 * The tinted row after a move. The pointer on the row it tints already changes nothing, so the field is not drawn again
 * for every move of the mouse over one row. A key always counts, even at an end, so a list scrolled away by the wheel
 * comes back to the row the keys stand on.
 */
export function moved(before: Active, at: number, by: Mover): Active {
  return by === "pointer" && before.by === "pointer" && before.at === at ? before : { at, by };
}

/**
 * Whether the opened list scrolls to show the tinted row. Only the keys scroll it (#96): the pointer rests on a row that
 * is seen already, and while the wheel scrolls the list every row passing under the pointer is tinted, so scrolling to
 * it pulled the list back to where the wheel started.
 */
export function reveals(active: Active): boolean {
  return active.by === "keys" && active.at >= 0;
}
