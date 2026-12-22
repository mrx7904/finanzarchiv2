// "Darstellung": the color scheme and the size of the view. Both belong to the computer, not to the archive.
import { useEffect, useState, type KeyboardEvent, type ReactNode } from "react";
import { Kbd, Switch, applySize, cn, isMac, nextOption, playStamp, readSize, setSounds, soundsOn, writeLayout, type Size } from "../ui";
import { Page, Panel, Row, Section } from "./Page";
import { revealTheme, storedTheme, type Theme } from "./theme";

export function LookPage() {
  const [theme, setTheme] = useState<Theme>(storedTheme());
  const [size, setSize] = useState<Size>(readSize());
  const [sounds, setSoundsHere] = useState(soundsOn());
  useEffect(() => {
    const follow = () => setSize(readSize());
    window.addEventListener("finanzarchiv:size", follow);
    return () => window.removeEventListener("finanzarchiv:size", follow);
  }, []);
  return (
    <Page
      id="darstellung"
      sections={{
        farbschema: themeSection(theme, (value, origin) => {
          setTheme(value);
          revealTheme(value, origin);
        }),
        groesse: sizeSection(size, (value) => {
          setSize(value);
          writeLayout("size", value === "mittel" ? null : value);
          void applySize(value);
        }),
        toene: soundSection(sounds, (on) => {
          setSoundsHere(on);
          setSounds(on);
          playStamp();
        }),
      }}
    />
  );
}

type Origin = { x: number; y: number };

function themeSection(theme: Theme, onChange: (theme: Theme, origin: Origin) => void) {
  return (
    <Section title="Farbschema">
      <Panel>
        <Tiles
          label="Farbschema"
          value={theme}
          onChange={onChange}
          options={[
            {
              value: "system",
              label: "Wie das System",
              picture: schemePicture(
                <>
                  <SchemePicture of="light" />
                  <SchemePicture of="dark" rightHalf />
                </>,
              ),
            },
            { value: "light", label: "Hell", picture: schemePicture(<SchemePicture of="light" />) },
            { value: "dark", label: "Dunkel", picture: schemePicture(<SchemePicture of="dark" />) },
          ]}
        />
      </Panel>
    </Section>
  );
}

function sizeSection(size: Size, onChange: (size: Size) => void) {
  const modKey = isMac ? "⌘" : "Strg";
  return (
    <Section
      title="Größe"
      actions={
        <span className="mr-2 flex items-center gap-1.5">
          {["+", "−", "0"].map((key) => (
            <Kbd key={key}>{`${modKey} ${key}`}</Kbd>
          ))}
        </span>
      }
    >
      <Panel>
        <Tiles
          label="Größe"
          value={size}
          onChange={onChange}
          options={[
            { value: "klein", label: "Klein", picture: lettersPicture("13px") },
            { value: "mittel", label: "Mittel", picture: lettersPicture("16px") },
            { value: "gross", label: "Groß", picture: lettersPicture("20px") },
          ]}
        />
      </Panel>
    </Section>
  );
}

function soundSection(on: boolean, onChange: (on: boolean) => void) {
  return (
    <Section title="Töne">
      <Panel>
        <Row name="Töne beim Prüfen" info="Der Stempel und das Ende, wenn nichts mehr wartet">
          <Switch label="Töne beim Prüfen" hideLabel checked={on} onChange={onChange} />
        </Row>
      </Panel>
    </Section>
  );
}

type Tile<T extends string> = { value: T; label: string; picture: ReactNode };

function middleOf(element: HTMLElement): Origin {
  const box = element.getBoundingClientRect();
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}

/** A choice of one as tiles with a small picture of what each gives, the arrow keys moving the choice as in the segments. */
function Tiles<T extends string>({ label, value, onChange, options }: { label: string; value: T; /** `origin` is the middle of the tile chosen, in the window. */ onChange: (value: T, origin: Origin) => void; options: Tile<T>[] }) {
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = nextOption(options, value, event.key);
    if (!next) return;
    event.preventDefault();
    const tile = event.currentTarget.querySelectorAll<HTMLElement>("[role='radio']")[options.findIndex((option) => option.value === next.value)];
    if (tile) onChange(next.value, middleOf(tile));
    tile?.focus();
  };
  return (
    <div role="radiogroup" aria-label={label} onKeyDown={onKeyDown} className="flex gap-5 py-5">
      {options.map((option) => {
        const on = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={(event) => onChange(option.value, middleOf(event.currentTarget))}
            className={cn("flex max-w-50 min-w-0 flex-1 flex-col items-center gap-2.5 rounded-control text-small outline-offset-4 transition-quick", on ? "text-fg" : "text-fg-muted hover:text-fg")}
          >
            <span className={cn("relative block w-full overflow-hidden rounded-control", on ? "shadow-[0_0_0_2px_var(--fg)]" : "shadow-[0_0_0_1px_var(--line-strong)]")}>{option.picture}</span>
            <span className="max-w-full truncate">{option.label}</span>
          </button>
        );
      })}
    </div>
  );
}

/** A small window drawn from the tokens of its scheme: the sidebar, a title and three lines. */
function SchemePicture({ of, rightHalf = false }: { of: "light" | "dark"; rightHalf?: boolean }) {
  return (
    <span data-theme={of} aria-hidden className="absolute inset-0 bg-canvas" style={rightHalf ? { clipPath: "inset(0 0 0 50%)" } : undefined}>
      <span className="absolute inset-y-0 left-0 w-[30%] bg-surface shadow-[1px_0_0_var(--line)]" />
      <span className="absolute top-[14%] left-[36%] h-[8%] w-[30%] rounded-[3px] bg-line-strong" />
      <span className="absolute top-[34%] left-[36%] h-[7%] w-[54%] rounded-[3px] bg-line-strong opacity-70" />
      <span className="absolute top-[50%] left-[36%] h-[7%] w-[40%] rounded-[3px] bg-line-strong opacity-70" />
      <span className="absolute top-[66%] left-[36%] h-[7%] w-[54%] rounded-[3px] bg-line-strong opacity-70" />
    </span>
  );
}

const schemePicture = (picture: ReactNode) => <span className="block aspect-[16/10] w-full">{picture}</span>;
const lettersPicture = (size: string) => (
  <span aria-hidden className="flex aspect-[2/1] w-full items-center justify-center bg-field leading-none text-fg" style={{ fontSize: size }}>
    Aa
  </span>
);
