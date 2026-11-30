// Choosing rows of a list (#72): a click chooses one, Strg+click (⌘ on the Mac) adds or takes away one, Umschalt+click
// chooses every row from the last one clicked to this one, in the order the list shows them.

export type Picked = { chosen: number | null; picked: number[]; anchor: number | null };

export const nothingPicked: Picked = { chosen: null, picked: [], anchor: null };

export function pick(state: Picked, id: number, mods: { toggle: boolean; range: boolean }, order: number[]): Picked {
  if (mods.range && state.anchor !== null) {
    const from = order.indexOf(state.anchor);
    const to = order.indexOf(id);
    if (from >= 0 && to >= 0) {
      const range = order.slice(Math.min(from, to), Math.max(from, to) + 1);
      return { chosen: id, picked: range, anchor: state.anchor };
    }
  }
  if (mods.toggle) {
    const has = state.picked.includes(id);
    const picked = has ? state.picked.filter((one) => one !== id) : [...state.picked, id];
    return { chosen: has ? (picked.at(-1) ?? null) : id, picked, anchor: id };
  }
  return { chosen: id, picked: [id], anchor: id };
}

/** The rows still there after a reload, the chosen one kept when it is. */
export function keepPicked(state: Picked, present: Set<number>): Picked {
  const picked = state.picked.filter((id) => present.has(id));
  const chosen = state.chosen !== null && present.has(state.chosen) ? state.chosen : (picked.at(-1) ?? null);
  return { chosen, picked, anchor: state.anchor !== null && present.has(state.anchor) ? state.anchor : chosen };
}
