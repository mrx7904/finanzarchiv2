import type { TaxEntryRow_Serialize as TaxEntryRow, TaxSectionRow_Serialize as TaxSectionRow, TaxYearRow_Serialize as TaxYearRow } from "../bindings";
import { formatIsoDay } from "../money/describe";
import { EmptyState, Failure, LoadingRows, cn } from "../ui";
import { reckoningLine, reckoningSentence, monthOf } from "./steuern";
import { Block, Heading, type TaxView, assignButton } from "./TaxBlock";
import { documentsWord, entryKey, isWorkSection } from "./useTaxes";

type Group = TaxYearRow["groups"][number];

/** "Abschnitte": the groups with their sums, each section of them, and from M on its entries below it. */
export function sectionsBlock(view: TaxView) {
  const { row, year, failure, sections } = view;
  return (
    <Block name="sections" label="Abschnitte">
      <Heading title={`Übersicht ${year}`} />
      <Failure text={failure} />
      {row === null ? (
        <LoadingRows loading={failure === null} />
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto">
          {row.groups.map((group) => groupOfList(view, row, group))}
          {sections.length === 0 && <EmptyState icon="scale" title={`Für ${year} ist nichts zugeordnet`} hint="Ein Beleg kommt über „Beleg zuordnen …“ oder „Für die Steuer …“ an ihm hierher." />}
        </div>
      )}
      {assignButton(view)}
    </Block>
  );
}

function groupOfList(view: TaxView, row: TaxYearRow, group: Group) {
  return (
    <div key={group.group} className="flex flex-col border-t border-line py-1 first:border-t-0">
      <div className="flex h-8 items-center justify-between gap-3 font-medium">
        <span className="truncate">{group.heading}</span>
        <span className="tabular-nums">{group.counted.text}</span>
      </div>
      {group.group === "Werbungskosten" &&
        [
          { label: "Entfernungspauschale", value: row.entfernungspauschale },
          { label: "Homeoffice-Pauschale", value: row.homeoffice },
        ].map(({ label, value }) =>
          value && value.cents > 0 ? (
            <button key={label} type="button" onClick={view.openProfile} className="flex h-8 items-center justify-between gap-3 rounded-row pl-3 text-left text-small transition-quick hover:bg-hover">
              <span className="truncate">
                {label} <span className="text-fg-muted">· Profil</span>
              </span>
              <span className="tabular-nums">{value.text}</span>
            </button>
          ) : null,
        )}
      {sectionsOfGroup(view.sections, group).map((one) => sectionOfList(view, one))}
    </div>
  );
}

function sectionOfList(view: TaxView, one: TaxSectionRow) {
  const { section, entry, wide } = view;
  return (
    <div key={one.category.key} className="flex flex-col">
      <button
        type="button"
        aria-pressed={one.category.key === section?.category.key}
        aria-label={sectionLabel(one)}
        onClick={() => view.chooseSection(one)}
        className={cn("flex h-8 items-center justify-between gap-3 rounded-row pl-3 text-left text-small transition-quick hover:bg-hover", one.category.key === section?.category.key && !wide && "bg-selected")}
      >
        <span className="truncate">
          {one.category.label} <span className="text-fg-muted">· {documentsWord(one.entries.length)}</span>
        </span>
        <span className="tabular-nums">{one.counted.text}</span>
      </button>
      {wide &&
        one.entries.map((other) => (
          <button key={entryKey(other)} type="button" aria-pressed={entry ? entryKey(other) === entryKey(entry) : false} onClick={() => view.choose(other)} className={cn("flex h-7 items-center justify-between gap-3 rounded-row pl-6 text-left text-small text-fg-muted transition-quick hover:bg-hover", entry && entryKey(other) === entryKey(entry) && "bg-selected text-fg")}>
            <span className="truncate">{other.label}</span>
            <span className="tabular-nums">{other.counted.text}</span>
          </button>
        ))}
    </div>
  );
}

/** The chosen section entry by entry, at S only. */
export function chosenBlock(view: TaxView) {
  const { section, year } = view;
  return (
    <Block name="section" label={section ? `${section.category.elster}, ${section.counted.text}` : "Abschnitt"}>
      {section ? (
        <>
          <div className="flex items-baseline justify-between gap-3">
            <Heading title={section.category.label} hint={section.category.elster} />
            <span className="font-semibold tabular-nums">{section.counted.text}</span>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">{section.entries.map((one) => entryLine(view, one, section))}</div>
        </>
      ) : (
        <p className="text-small text-fg-muted">Für {year} ist nichts zugeordnet.</p>
      )}
    </Block>
  );
}

/** An entry with its reckoning in one line, marked while its month of payment is chosen. */
export function entryLine(view: TaxView, one: TaxEntryRow, ownSection: TaxSectionRow | undefined) {
  const { entry, paidMonth } = view;
  return (
    <button key={entryKey(one)} type="button" aria-label={reckoningSentence(one.label, one.reckoning, one.counted.text, isWorkSection(ownSection))} aria-pressed={entry ? entryKey(one) === entryKey(entry) : false} onClick={() => view.choose(one)} className={cn("grid min-h-9 w-full grid-cols-[minmax(0,1fr)_6.5rem] items-center gap-3 rounded-row px-2 py-1 text-left text-small transition-quick hover:bg-hover", entry && entryKey(one) === entryKey(entry) && "bg-selected", paidMonth !== null && monthOf(one.day) === paidMonth && "shadow-[inset_2px_0_0_var(--cat-1)]")}>
      <span className="flex min-w-0 flex-col">
        <span className="truncate">{one.label}</span>
        <span className="truncate text-fg-muted">
          {reckoningLine(one.reckoning, isWorkSection(ownSection))} · bezahlt am {formatIsoDay(one.day)}
        </span>
      </span>
      <span className="text-right font-medium tabular-nums">{one.counted.text}</span>
    </button>
  );
}

export function sectionsOfGroup(sections: TaxSectionRow[], group: Group): TaxSectionRow[] {
  return sections.filter((one) => one.category.group === group.group);
}

/** The words a screen reader gives a section: its line of the form, its name, its sum and its documents. */
export function sectionLabel(one: TaxSectionRow): string {
  return `${one.category.elster}, ${one.category.label}, ${one.counted.text}, ${documentsWord(one.entries.length)}`;
}
