import type { BookingMonths, CategoryRow } from "../bindings";
import type { BookingJump } from "../navigation";
import { Button, FilterMark, SelectField, TextField, cn } from "../ui";
import { DIRECTIONS, DOCUMENT_CHOICES, chosenDirection, categoryOptions, monthsLine, periodChoices, periodLabel } from "./describe";
import type { BookingFilters } from "./useBookings";

export type Mark = { key: string; label: string; clear: () => void };

type Jumped = { text?: string; filter?: BookingJump; onClearText?: () => void; onClearFilter?: () => void };

/**
 * Every filter set is a mark with "×" above the list (rule 9 of knowledge/decision-views.md), with what a jump set; all
 * of them and the search are cleared at once.
 */
export function filterMarks(filters: BookingFilters, categories: CategoryRow[], jumped: Jumped): { marks: Mark[]; clearAll: () => void } {
  const marks = markList(filters, categories, jumped);
  const clearAll = () => {
    for (const mark of marks) mark.clear();
    filters.clearSearch();
  };
  return { marks, clearAll };
}

function markList(filters: BookingFilters, categories: CategoryRow[], { text, filter: jump, onClearText, onClearFilter }: Jumped): Mark[] {
  const { period, rangeFrom, rangeTo, direction, withDocument, category } = filters;
  const categoryName = category === "none" ? "Ohne Kategorie" : categories.find((row) => String(row.id) === category)?.name;
  return [
    text ? { key: "text", label: text, clear: () => onClearText?.() } : null,
    jump ? { key: "jump", label: jump.label, clear: () => onClearFilter?.() } : null,
    period ? { key: "period", label: periodLabel(period, rangeFrom, rangeTo), clear: () => filters.setPeriod("") } : null,
    direction ? { key: "direction", label: DIRECTIONS.find((one) => one.value === direction)?.label ?? direction, clear: () => filters.setDirection("") } : null,
    withDocument ? { key: "document", label: DOCUMENT_CHOICES.find((one) => one.value === withDocument)?.label ?? withDocument, clear: () => filters.setWithDocument("") } : null,
    category ? { key: "category", label: categoryName ?? "Kategorie", clear: () => filters.setCategory("") } : null,
  ].filter((mark) => mark !== null);
}

type HeadProps = { filters: BookingFilters; categories: CategoryRow[]; years: number[]; marks: Mark[]; onClearAll: () => void; loaded: BookingMonths | null; wide: boolean };

/**
 * The filters fold by the width of the list, not of the window: all in one line where it holds them, the search above the
 * four choices where the list is narrow, as on a small window beside a wide detail. Their left edge is the one of the
 * rows below.
 */
export function FilterHead({ filters, categories, years, marks, onClearAll, loaded, wide }: HeadProps) {
  const { period, setPeriod, rangeFrom, setRangeFrom, rangeTo, setRangeTo, direction, setDirection, withDocument, setWithDocument, category, setCategory } = filters;
  return (
    <div className={cn("@container flex flex-col gap-2 border-b border-line py-3", wide ? "px-4.5" : "px-3.5")}>
      <div className="grid grid-cols-2 gap-2 @xl:grid-cols-[minmax(0,1fr)_180px_140px] @5xl:grid-cols-[minmax(0,28rem)_180px_140px_180px_140px] @5xl:justify-start">
        <TextField
          className="col-span-2 @xl:col-span-1"
          label="Suchen"
          value={filters.typed}
          onChange={filters.typeOverJump}
          icon="search"
          clearable
          placeholder="Partner oder Zweck"
          data-search
        />
        <SelectField
          label="Kategorie"
          value={category}
          onChange={setCategory}
          options={[{ value: "", label: "Jede Kategorie" }, { value: "none", label: "Ohne Kategorie" }, { divider: true }, ...categoryOptions(categories)]}
        />
        <SelectField label="Zeitraum" value={period} onChange={setPeriod} options={periodChoices(years, period)} />
        <SelectField className="@xl:col-start-2 @5xl:col-start-auto" label="Richtung" value={direction} onChange={(value) => setDirection(chosenDirection(value))} options={DIRECTIONS} />
        <SelectField label="Beleg" value={withDocument} onChange={setWithDocument} options={DOCUMENT_CHOICES} />
      </div>
      {period === "range" && (
        <div className="grid max-w-md grid-cols-2 gap-2">
          <TextField label="Von" type="date" value={rangeFrom} onChange={setRangeFrom} />
          <TextField label="Bis" type="date" value={rangeTo} onChange={setRangeTo} />
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {marks.map((mark) => (
          <FilterMark key={mark.key} label={mark.label} onClear={mark.clear} />
        ))}
        {marks.length >= 2 && (
          <Button size="small" kind="plain" onClick={onClearAll}>
            Alle Filter löschen
          </Button>
        )}
        <span className="text-small text-fg-muted tabular-nums">{loaded && loaded.total > 0 ? monthsLine(loaded.total, loaded.monthsWithHits) : ""}</span>
      </div>
    </div>
  );
}
