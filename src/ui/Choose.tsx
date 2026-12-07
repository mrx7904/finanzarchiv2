// A field that chooses from a list, drawn by the design system and not by the system. The closed field is the box of a
// text field with the chosen entry; the opened list is a native popover in the top layer, with the surface, the
// corners, the shadow and the type of the menu (`Menu.tsx`, the look "Menü" of knowledge/decision-ui-libraries.md). It
// is a "Select-Only Combobox" of the ARIA Authoring Practices: the focus stays on the field, the list follows with
// `aria-activedescendant`.
import { useEffect, useId, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { type Active, type Choice, type ChoiceOption, choices, edge, isChoice, moved, place, reveals, step, typed } from "./chooseLogic";
import { Icon } from "./icons";
import { cn } from "./motion";

type ChooseFieldProps = {
  label: string;
  value: string;
  onChange: (value: string) => void;
  options: ChoiceOption[];
  hint?: string;
  error?: string;
  className?: string;
  disabled?: boolean;
  /** The label only for a screen reader, where a row names the field already or it stands in the top bar. */
  hideLabel?: boolean;
};

const box = "flex h-(--control-height) w-full items-center gap-2 rounded-control bg-field px-3 text-left text-body text-fg shadow-[inset_0_0_0_1px_var(--line)] transition-quick outline-none hover:shadow-[inset_0_0_0_1px_var(--line-strong)] focus-visible:shadow-[inset_0_0_0_2px_var(--fg)] disabled:opacity-50";
/** Letters typed within half a second are one word, as in a native field. */
const TYPED_WORD_MS = 500;
/** The rows PageUp and PageDown move by. */
const PAGE_ROWS = 8;

export function ChooseField({ label, value, onChange, options, hint, error, className, disabled = false, hideLabel = false }: ChooseFieldProps) {
  const id = useId();
  const field = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const entries = choices(options);
  const chosenAt = Math.max(0, entries.findIndex((entry) => entry.value === value));
  const open = usePopoverOpen(list);
  const [tinted, setTinted] = useState<Active>({ at: chosenAt, by: "keys" });
  const activeAt = tinted.at;
  const setActive = (at: number) => setTinted((before) => moved(before, at, "keys"));
  const hover = (at: number) => setTinted((before) => moved(before, at, "pointer"));
  const typedWord = useRef({ text: "", at: 0 });
  usePlacedList(open, entries.length, field, list);
  useRevealed(open, tinted, list);

  const show = (at: number) => {
    setActive(at < 0 ? edge(entries, "first") : at);
    list.current?.showPopover();
  };
  const hide = () => list.current?.hidePopover();
  const take = (at: number) => {
    const entry = entries[at];
    hide();
    field.current?.focus();
    if (entry && !entry.disabled && entry.value !== value) onChange(entry.value);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => keyOfField(event, { entries, open, chosenAt, activeAt, typedWord, setActive, show, hide, take, field });

  const chosenEntry = entries[chosenAt];
  return (
    <div className={cn("flex min-w-0 flex-col gap-1", className)}>
      <span id={`${id}-label`} className={cn("text-small font-medium text-fg-muted", hideLabel && "sr-only")}>
        {label}
      </span>
      <button
        ref={field}
        type="button"
        role="combobox"
        aria-labelledby={`${id}-label`}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={`${id}-list`}
        aria-activedescendant={open ? `${id}-${activeAt}` : undefined}
        aria-describedby={error || hint ? `${id}-note` : undefined}
        disabled={disabled}
        onClick={() => (open ? hide() : show(chosenAt))}
        onKeyDown={onKeyDown}
        className={box}
      >
        <span className="min-w-0 flex-1 truncate">{chosenEntry?.label ?? ""}</span>
        <Icon name="upDown" size={14} className="shrink-0 text-fg-muted" />
      </button>
      <FieldNote id={`${id}-note`} hint={hint} error={error} />
      <div ref={list} id={`${id}-list`} popover="auto" role="listbox" aria-labelledby={`${id}-label`} className="fa-menu fixed inset-auto m-0 overflow-y-auto overscroll-contain rounded-panel bg-raised p-1 text-fg shadow-raised">
        <ChoiceRows id={id} options={options} value={value} activeAt={open ? activeAt : -1} onHover={hover} onTake={take} />
      </div>
    </div>
  );
}

function FieldNote({ id, hint, error }: { id: string; hint?: string; error?: string }) {
  return error || hint ? (
    <span id={id} className={cn("text-small", error ? "text-danger" : "text-fg-muted")}>
      {error ?? hint}
    </span>
  ) : null;
}

function usePopoverOpen(list: RefObject<HTMLDivElement | null>): boolean {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const element = list.current;
    if (!element) return;
    const onToggle = (event: Event) => setOpen((event as ToggleEvent).newState === "open");
    element.addEventListener("toggle", onToggle);
    return () => element.removeEventListener("toggle", onToggle);
  }, [list]);
  return open;
}

/**
 * Where the list stands, measured when it opens, when its entries change and when the window changes its size, never
 * when the tinted row changes. Measuring lets the list grow to its full height for a moment, which drops the place
 * scrolled to, so that place is put back.
 */
function usePlacedList(open: boolean, count: number, field: RefObject<HTMLButtonElement | null>, list: RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    const element = list.current;
    if (!open || !element) return;
    const measure = () => {
      const anchor = field.current?.getBoundingClientRect();
      if (!anchor) return;
      const scrolled = element.scrollTop;
      element.style.maxHeight = "none";
      const at = place(anchor, { width: element.scrollWidth, height: element.scrollHeight }, { width: window.innerWidth, height: window.innerHeight });
      Object.assign(element.style, { top: `${at.top}px`, left: `${at.left}px`, minWidth: `${anchor.width}px`, maxWidth: `${at.width}px`, maxHeight: `${at.maxHeight}px` });
      element.scrollTop = scrolled;
    };
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [open, count, field, list]);
}

function useRevealed(open: boolean, tinted: Active, list: RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    if (!open || !reveals(tinted)) return;
    list.current?.querySelector(`[data-index="${tinted.at}"]`)?.scrollIntoView({ block: "nearest" });
  }, [open, tinted, list]);
}

type FieldState = {
  entries: Choice[];
  open: boolean;
  chosenAt: number;
  activeAt: number;
  typedWord: RefObject<{ text: string; at: number }>;
  setActive: (at: number) => void;
  show: (at: number) => void;
  hide: () => void;
  take: (at: number) => void;
  field: RefObject<HTMLButtonElement | null>;
};

function keyOfField(event: KeyboardEvent<HTMLButtonElement>, state: FieldState) {
  const { entries, open, chosenAt, activeAt, typedWord, setActive, show, hide, take, field } = state;
  const key = event.key;
  if (key === "Tab") {
    if (open) hide();
    return;
  }
  if (key.length === 1 && key !== " " && !event.ctrlKey && !event.metaKey && !event.altKey) {
    const now = event.timeStamp;
    typedWord.current = { text: now - typedWord.current.at < TYPED_WORD_MS ? typedWord.current.text + key : key, at: now };
    const found = typed(entries, open ? activeAt : chosenAt, typedWord.current.text);
    if (open) setActive(found);
    else show(found);
    event.preventDefault();
    return;
  }
  if (!open) {
    if (key === "Enter" || key === " " || key === "ArrowDown" || key === "ArrowUp") {
      event.preventDefault();
      show(chosenAt);
    }
    return;
  }
  const byKey: Record<string, () => number> = {
    ArrowDown: () => step(entries, activeAt, 1),
    ArrowUp: () => step(entries, activeAt, -1),
    Home: () => edge(entries, "first"),
    End: () => edge(entries, "last"),
    PageDown: () => Math.min(entries.length - 1, activeAt + PAGE_ROWS),
    PageUp: () => Math.max(0, activeAt - PAGE_ROWS),
  };
  const move = byKey[key];
  if (move) {
    event.preventDefault();
    setActive(move());
  } else if (key === "Enter" || key === " ") {
    event.preventDefault();
    take(activeAt);
  } else if (key === "Escape") {
    event.preventDefault();
    hide();
    field.current?.focus();
  }
}

/** The rows of the opened list, also drawn in place by the showcase. */
export function ChoiceRows({ id, options, value, activeAt, onHover, onTake }: { id: string; options: ChoiceOption[]; value: string; activeAt: number; onHover?: (at: number) => void; onTake?: (at: number) => void }) {
  let index = -1;
  return (
    <>
      {options.map((option, at) => {
        if (!isChoice(option)) {
          return "divider" in option ? (
            <div key={`line-${at}`} role="separator" className="mx-2 my-1 h-px bg-line" />
          ) : (
            <div key={`group-${at}`} role="presentation" className="px-2 pt-2 pb-1 text-small font-medium text-fg-muted">
              {option.group}
            </div>
          );
        }
        index += 1;
        const mine = index;
        return <Row key={option.value} id={`${id}-${mine}`} index={mine} entry={option} chosen={option.value === value} active={activeAt === mine} onHover={onHover} onTake={onTake} />;
      })}
    </>
  );
}

function Row({ id, index, entry, chosen, active, onHover, onTake }: { id: string; index: number; entry: Choice; chosen: boolean; active: boolean; onHover?: (at: number) => void; onTake?: (at: number) => void }) {
  return (
    <div
      id={id}
      data-index={index}
      role="option"
      aria-selected={chosen}
      aria-disabled={entry.disabled || undefined}
      onMouseMove={() => !entry.disabled && onHover?.(index)}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => !entry.disabled && onTake?.(index)}
      className={cn(
        "flex w-full cursor-default items-center gap-2 rounded-row text-body whitespace-nowrap select-none",
        "h-8 pr-3 pl-2",
        entry.disabled ? "text-fg-muted opacity-50" : "text-fg",
        active && !entry.disabled && "bg-selected",
      )}
    >
      <span className="flex w-4 shrink-0 justify-center">{chosen ? <Icon name="check" size={14} /> : null}</span>
      <span className="min-w-0 flex-1 truncate">{entry.label}</span>
      {entry.count !== undefined && <span className="shrink-0 pl-4 text-small text-fg-muted tabular-nums">{typeof entry.count === "number" ? entry.count.toLocaleString("de-DE") : entry.count}</span>}
    </div>
  );
}
