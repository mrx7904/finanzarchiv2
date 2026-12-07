// A menu that opens under its button, such as "Importieren" with its sources or the actions of a row. It is a native
// popover, so it lies in the top layer above everything and closes on Escape and on a click beside it. The arrow keys
// move between the entries, Home and End jump, and the focus returns to the button.
// The highlight that glides from entry to entry under the pointer and the focus is adapted from Beautiful UI "Glide
// Menu" (github.com/slev12397/beautiful-ui, components/primitives/GlideMenu.tsx, MIT, Copyright (c) 2026 Shane
// Levine): one layer measured against the row under the pointer, its timing taken from the duration tokens.
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { Icon, type IconName } from "./icons";
import { cn } from "./motion";

export type MenuEntry = { label: string; icon?: IconName; danger?: boolean; onSelect: () => void };

type MenuProps = {
  entries: MenuEntry[];
  trigger: (props: { popoverTarget: string; "aria-haspopup": "menu"; "aria-expanded": boolean; ref: (node: HTMLButtonElement | null) => void }) => ReactNode;
  align?: "start" | "end";
};

/** The room between the button and its menu, in pixels. */
const BUTTON_GAP = 4;
/** The room between the menu and the edge of the window, in pixels. */
const WINDOW_MARGIN = 8;

export function Menu({ entries, trigger, align = "start" }: MenuProps) {
  const id = useId();
  const menuRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const { open, glide, setGlide } = useOpened(menuRef, triggerRef, align);

  const moveGlideTo = (target: EventTarget | null) => {
    const menu = menuRef.current;
    const row = target instanceof Element ? target.closest("[role='menuitem']") : null;
    if (!menu || !(row instanceof HTMLElement)) return;
    setGlide({ top: row.offsetTop, height: row.offsetHeight });
  };

  const choose = (entry: MenuEntry) => {
    menuRef.current?.hidePopover();
    triggerRef.current?.focus();
    entry.onSelect();
  };

  return (
    <>
      {trigger({
        popoverTarget: id,
        "aria-haspopup": "menu",
        "aria-expanded": open,
        ref: (node) => {
          triggerRef.current = node;
        },
      })}
      <div
        ref={menuRef}
        id={id}
        popover="auto"
        role="menu"
        onKeyDown={(event) => moveFocus(event, menuRef.current)}
        onMouseOver={(event) => moveGlideTo(event.target)}
        onFocus={(event) => moveGlideTo(event.target)}
        onMouseLeave={() => {
          if (!menuRef.current?.contains(document.activeElement)) setGlide(null);
        }}
        className="fa-menu fixed m-0 overflow-hidden w-max max-w-[min(90vw,26rem)] min-w-48 rounded-panel bg-raised p-1 text-fg shadow-raised"
      >
        <span
          aria-hidden
          className="pointer-events-none absolute inset-x-1 rounded-row bg-selected transition-[top,height,opacity] duration-(--duration-move) ease-(--ease-out)"
          style={{ top: glide?.top ?? 0, height: glide?.height ?? 0, opacity: glide ? 1 : 0 }}
        />
        {entries.map((entry) => (
          <EntryButton key={entry.label} entry={entry} onChoose={() => choose(entry)} />
        ))}
      </div>
    </>
  );
}

/** Whether the menu is open, and the glide under its row. It opens under its button, inside the window. */
function useOpened(menuRef: RefObject<HTMLDivElement | null>, triggerRef: RefObject<HTMLButtonElement | null>, align: "start" | "end") {
  const [open, setOpen] = useState(false);
  const [glide, setGlide] = useState<{ top: number; height: number } | null>(null);
  useEffect(() => {
    const menu = menuRef.current;
    if (!menu) return;
    const onToggle = (event: Event) => {
      const opened = (event as ToggleEvent).newState === "open";
      setOpen(opened);
      if (!opened) {
        setGlide(null);
        return;
      }
      const anchor = triggerRef.current?.getBoundingClientRect();
      if (anchor) {
        menu.style.top = `${anchor.bottom + BUTTON_GAP}px`;
        const wanted = align === "start" ? anchor.left : anchor.right - menu.offsetWidth;
        menu.style.left = `${Math.max(WINDOW_MARGIN, Math.min(wanted, window.innerWidth - menu.offsetWidth - WINDOW_MARGIN))}px`;
      }
      menu.querySelector<HTMLElement>("[role='menuitem']")?.focus();
    };
    menu.addEventListener("toggle", onToggle);
    return () => menu.removeEventListener("toggle", onToggle);
  }, [menuRef, triggerRef, align]);
  return { open, glide, setGlide };
}

function moveFocus(event: KeyboardEvent, menu: HTMLDivElement | null) {
  const items = [...(menu?.querySelectorAll<HTMLElement>("[role='menuitem']") ?? [])];
  const at = items.indexOf(document.activeElement as HTMLElement);
  const next = { ArrowDown: (at + 1) % items.length, ArrowUp: (at - 1 + items.length) % items.length, Home: 0, End: items.length - 1 }[event.key];
  if (next === undefined) return;
  event.preventDefault();
  items[next]?.focus();
}

function EntryButton({ entry, onChoose }: { entry: MenuEntry; onChoose: () => void }) {
  return (
    <button
      type="button"
      role="menuitem"
      tabIndex={-1}
      onClick={onChoose}
      className={cn(
        "relative z-10 flex h-8 w-full items-center gap-2 rounded-row pr-3 pl-2 text-left text-body whitespace-nowrap outline-none",
        entry.danger ? "text-danger" : "text-fg",
      )}
    >
      {entry.icon && <Icon name={entry.icon} size={15} className={entry.danger ? undefined : "text-fg-muted"} />}
      <span className="min-w-0 truncate">{entry.label}</span>
    </button>
  );
}
