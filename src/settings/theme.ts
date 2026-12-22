// Light, dark or as the system. It belongs to the computer, not to the archive, so it is kept in
// the webview's storage and set on the root element before the first paint (main.tsx).
export type Theme = "system" | "light" | "dark";

const KEY = "finanzarchiv.theme";

export function storedTheme(storage: Pick<Storage, "getItem"> = window.localStorage): Theme {
  const value = storage.getItem(KEY);
  return value === "light" || value === "dark" ? value : "system";
}

export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement): void {
  if (theme === "system") delete root.dataset.theme;
  else root.dataset.theme = theme;
}

/** Changes the look as a circle that opens from `origin`, where the webview can and the system allows motion. */
export function revealTheme(theme: Theme, origin: { x: number; y: number }): void {
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (still || typeof document.startViewTransition !== "function") {
    chooseTheme(theme);
    return;
  }
  document.documentElement.style.setProperty("--reveal-x", `${origin.x}px`);
  document.documentElement.style.setProperty("--reveal-y", `${origin.y}px`);
  passClicksThrough(document.startViewTransition(() => chooseTheme(theme)));
}

/**
 * While the circle opens the webview gives every click to the root element, whatever lies under the pointer. So a click
 * ends the circle and is given to what it was meant for.
 */
function passClicksThrough(opening: ViewTransition): void {
  const onClick = (event: MouseEvent) => {
    if (event.target !== document.documentElement) return;
    opening.skipTransition();
    void opening.finished.then(() => {
      const meant = document.elementFromPoint(event.clientX, event.clientY);
      if (meant instanceof HTMLElement) meant.click();
    });
  };
  window.addEventListener("click", onClick);
  void opening.finished.finally(() => window.removeEventListener("click", onClick));
}

export function chooseTheme(theme: Theme, storage: Pick<Storage, "setItem" | "removeItem"> = window.localStorage): void {
  if (theme === "system") storage.removeItem(KEY);
  else storage.setItem(KEY, theme);
  applyTheme(theme);
}
