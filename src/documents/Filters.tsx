import type { DocumentRow_Serialize as DocumentRow } from "../bindings";
import { Failure, SelectField, TextField, cn } from "../ui";
import { RANGE, SORT_LABELS, SORT_ORDERS, hasState, kindLabel, kindsOf, periodOptions } from "./describe";
import type { FilterState } from "./useDocuments";

/** The states the filter "Zustand" offers, each with the count of rows that have it. */
const STATE_FILTERS = ["prüfen", "bestätigt", "läuft", "offen", "überfällig"];

/** The search and the filters above the list: kind, state, period and order, from M on in one row. */
export function Filters({ filters, rows, wide, searchFailure }: { filters: FilterState; rows: DocumentRow[] | null; wide: boolean; searchFailure: string | null }) {
  const { search, setSearch, kind, setKind, state, setState, period, setPeriod, rangeFrom, setRangeFrom, rangeTo, setRangeTo, order, setOrder } = filters;
  return (
    <>
      <TextField label="Suchen" value={search} onChange={setSearch} icon="search" clearable placeholder="Text, Absender, Nummer, Betrag" data-search />
      <Failure text={searchFailure} />
      <div className={cn("grid gap-2", wide ? "grid-cols-4" : "grid-cols-2")}>
        <SelectField label="Art" value={kind} onChange={setKind} options={[{ value: "", label: "Jede Art" }, ...kindsOf(rows ?? []).map((value) => ({ value, label: kindLabel(value) }))]} />
        <SelectField
          label="Zustand"
          value={state}
          onChange={setState}
          options={[
            { value: "", label: "Jeder Zustand" },
            ...STATE_FILTERS.map((value) => ({ value, label: value, count: (rows ?? []).filter((row) => hasState(row, value)).length })),
            { divider: true },
            { value: "hide", label: state === "hide" ? "Ausgeblendet" : "Zustand ausblenden" },
          ]}
        />
        <SelectField label="Zeitraum" value={period} onChange={setPeriod} options={[{ value: "", label: "Jede Zeit" }, { value: RANGE, label: "Von … bis …" }, { divider: true }, ...periodOptions(rows ?? [])]} />
        <SelectField label="Reihenfolge" value={order} onChange={setOrder} options={SORT_ORDERS.map((value) => ({ value, label: SORT_LABELS[value] }))} />
        {period === RANGE && (
          <>
            <TextField label="Von" type="date" value={rangeFrom} onChange={setRangeFrom} />
            <TextField label="Bis" type="date" value={rangeTo} onChange={setRangeTo} />
          </>
        )}
      </div>
    </>
  );
}
