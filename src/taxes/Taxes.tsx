// "Steuern" (knowledge/decision-taxes.md, knowledge/decision-views.md "Steuern in four steps"): the year as the forms of
// the return, each section with what counts in it and why. The core gives every amount with its parts, the view writes
// them and computes no tax and no refund.
import { useState } from "react";
import { type TaxEntryRow_Serialize as TaxEntryRow, type TaxYearRow_Serialize as TaxYearRow, commands } from "../bindings";
import { useExport } from "../export/useExport";
import { BarActions, Button, Dialog, LoadingRows, Segmented, type Step, atLeast, useViewStep } from "../ui";
import { AssignTax, PickDocument } from "./AssignTax";
import { ProfileForm } from "./ProfileForm";
import { TaxRulesAction } from "./TaxRules";
import { monthOf } from "./steuern";
import { Block, Heading, type TaxView } from "./TaxBlock";
import { countsOf, documentBlock } from "./TaxEntry";
import { Beside, Notes, monthsBlock } from "./TaxMonths";
import { chosenBlock, sectionsBlock } from "./TaxSections";
import { PauschBar, byDayBlock, yearBlock } from "./TaxYear";
import { chosenOfYear, initialYear, useEntryDetail, useTaxChoice, useTaxYear } from "./useTaxes";

type Jumps = { onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void };

export function Taxes({ onOpenDocument, onOpenBooking }: Jumps) {
  const step = useViewStep();
  const wide = atLeast(step, "M");
  const large = atLeast(step, "L");
  const [year, setYear] = useState<number>(initialYear);
  const [picking, setPicking] = useState(false);
  const [changing, setChanging] = useState<TaxEntryRow | null>(null);
  const [assigning, setAssigning] = useState<number | null>(null);
  const [profileOpen, setProfileOpen] = useState(false);
  const exporting = useExport();
  // failure: both answers go to `useExport`, which shows a failure above the view.
  const exportYear = () => exporting.run(() => commands.exportTaxYear(year), () => commands.exportTaxYearAnyway(year));
  const { years, row, beside, failure, reload } = useTaxYear(year, large);
  const choice = useTaxChoice(year);
  const chosen = chosenOfYear(row, choice.chosenSection, choice.chosenEntry);
  const detail = useEntryDetail(wide, chosen.entry?.document);
  const onMonth = (month: number) => {
    const again = month === choice.paidMonth;
    choice.setPaidMonth(again ? null : month);
    const first = row?.byDay.find((one) => monthOf(one.day) === month);
    if (first && !again) choice.choose(first);
  };
  const view: TaxView = { year, row, beside, failure, wide, large, ...chosen, detail, paidMonth: choice.paidMonth, choose: choice.choose, chooseSection: choice.chooseSection, onMonth, allMonths: () => choice.setPaidMonth(null), openProfile: () => setProfileOpen(true), pick: () => setPicking(true), change: setChanging, reload, onOpenDocument, onOpenBooking };
  return (
    <>
      {years && (
        <BarActions>
          <Segmented label="Steuerjahr" value={String(year)} onChange={(value) => setYear(Number(value))} options={years.map((one) => ({ value: String(one), label: String(one) }))} />
          <TaxRulesAction onChanged={reload} />
          <Button kind="plain" icon="download" busy={exporting.busy} onClick={() => void exportYear()}>
            Exportieren …
          </Button>
        </BarActions>
      )}
      <div data-taxes className="flex min-h-0 flex-1 flex-col gap-3 px-6 pt-4 pb-6">
        {notice(row, year)}
        {exporting.element}
        {layoutOf(step, view)}
      </div>
      <PickDocument open={picking} onClose={() => setPicking(false)} onPick={(document) => {
        setPicking(false);
        setAssigning(document);
      }} />
      <AssignTax open={assigning !== null} document={assigning ?? undefined} onClose={() => {
        setAssigning(null);
        reload();
      }} />
      <AssignTax open={changing !== null} document={changing?.document ?? undefined} booking={changing?.booking ?? undefined} onClose={() => {
        setChanging(null);
        reload();
      }} />
      {row && (
        <Dialog open={profileOpen && !wide} onClose={() => setProfileOpen(false)} title={`Steuerprofil ${year}`} actions={<Button onClick={() => setProfileOpen(false)}>Schließen</Button>}>
          <ProfileForm row={row} year={year} onSaved={reload} />
        </Dialog>
      )}
    </>
  );
}

function notice(row: TaxYearRow | null, year: number) {
  return (
    <p data-notice className="text-small text-fg-muted">
      {row?.notice ?? "Keine Steuerberatung, bitte alles selbst prüfen."}
      {row && (row.valuesSource ? ` · Werte ${row.valuesSource}` : ` · Für ${year} sind keine Werte hinterlegt, Pauschalen fehlen.`)}
    </p>
  );
}

function blocksOf(view: TaxView) {
  const { wide, large, row } = view;
  return {
    sections: sectionsBlock(view),
    notes: wide && row && <Notes row={row} onChoose={view.choose} />,
    year: wide && row && yearBlock(view, row),
    byDay: large && row && byDayBlock(view, row),
    beside: large && <Beside beside={view.beside} />,
    document: wide && documentBlock(view),
    profile: wide && row && profileBlock(view, row),
    months: wide && row && monthsBlock(view, row),
  };
}

function profileBlock(view: TaxView, row: TaxYearRow) {
  return (
    <Block name="profile" label={`Steuerprofil ${view.year}`}>
      <Heading title="Was kein Beleg zeigt" hint={`Das Steuerprofil ${view.year}. Daraus rechnet das Archiv die zwei Pauschalen.`} />
      <div className="min-h-0 flex-1 overflow-y-auto">
        <ProfileForm row={row} year={view.year} onSaved={view.reload} />
      </div>
    </Block>
  );
}

function layoutOf(step: Step, view: TaxView) {
  if (step === "XL") return extraLargeLayout(blocksOf(view));
  if (view.large) return largeLayout(blocksOf(view));
  if (view.wide) return wideLayout(blocksOf(view));
  return smallLayout(view);
}

type Blocks = ReturnType<typeof blocksOf>;

function extraLargeLayout(blocks: Blocks) {
  return (
    <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.8fr)_minmax(0,1.3fr)_minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,0.9fr)] gap-4">
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.4fr)_minmax(0,1fr)] gap-4">
        {blocks.sections}
        {blocks.notes}
      </div>
      <div data-column className="grid min-h-0">{blocks.year}</div>
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1fr)_minmax(0,1fr)] gap-4">
        {blocks.byDay}
        {blocks.beside}
      </div>
      <div data-column className="grid min-h-0">{blocks.document}</div>
      <div data-column className="grid min-h-0 grid-rows-[auto_minmax(0,1fr)] gap-4">
        {blocks.profile}
        {blocks.months}
      </div>
    </div>
  );
}

function largeLayout(blocks: Blocks) {
  return (
    <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.75fr)_minmax(0,2fr)_minmax(0,1fr)] gap-4">
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.6fr)_minmax(0,1fr)] gap-4">
        {blocks.sections}
        {blocks.notes}
      </div>
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.25fr)_minmax(0,1fr)] gap-4">
        {blocks.year}
        <div className="grid min-h-0 grid-cols-2 gap-4">
          {blocks.byDay}
          {blocks.beside}
        </div>
      </div>
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.3fr)_auto_minmax(0,1fr)] gap-4">
        {blocks.document}
        {blocks.profile}
        {blocks.months}
      </div>
    </div>
  );
}

function wideLayout(blocks: Blocks) {
  return (
    <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.8fr)_minmax(0,1.4fr)_minmax(0,1fr)] gap-4">
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.5fr)_minmax(0,1fr)] gap-4">
        {blocks.sections}
        {blocks.notes}
      </div>
      <div data-column className="grid min-h-0">{blocks.year}</div>
      <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.2fr)_auto_minmax(0,1fr)] gap-4">
        {blocks.document}
        {blocks.profile}
        {blocks.months}
      </div>
    </div>
  );
}

/** At S: the sections, the bar of "Werbungskosten", the chosen section and "So zählt …" of the chosen entry. */
function smallLayout(view: TaxView) {
  const { row, year, failure } = view;
  return (
    <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.9fr)_minmax(0,1.1fr)] gap-4">
      <div data-column className="grid min-h-0">{sectionsBlock(view)}</div>
      <div data-column className="grid min-h-0 grid-rows-[auto_minmax(0,1fr)_auto] gap-4">
        <Block name="bar" label={`Werbungskosten ${year}`}>
          {(row && <PauschBar row={row} year={year} />) ?? <LoadingRows loading={failure === null} />}
        </Block>
        {chosenBlock(view)}
        <Block name="counts" label="So zählt der Beleg">
          {countsOf(view) ?? <p className="text-small text-fg-muted">Kein Beleg gewählt.</p>}
        </Block>
      </div>
    </div>
  );
}
