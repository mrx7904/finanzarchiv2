import { type ReactNode, useCallback, useEffect, useState } from "react";
import { type DocumentDetail_Serialize as DocumentDetail, type DocumentRow_Serialize as DocumentRow, type TaxBesideRow_Serialize as TaxBesideRow, type TaxCategoryRow, type TaxEntryRow_Serialize as TaxEntryRow, type TaxProfileRow, type TaxSectionRow_Serialize as TaxSectionRow, type TaxYearRow_Serialize as TaxYearRow, commands } from "../bindings";
import { PageImage } from "../documents/PageImage";
import { PageOrMail } from "../documents/MailText";
import { useExport } from "../export/useExport";
import { Axis, BarActions, Button, Dialog, EmptyState, Failure, LoadingRows, Segmented, SelectField, Switch, TextField, atLeast, axisTicks, cn, rampColor, share, useViewStep } from "../ui";
import { MONTHS, MONTH_LETTERS, type ProfileTexts, aloneSentence, assignmentAmounts, commuteLine, day, homeofficeLine, monthsAxis, profileTexts, ratesLine, readProfile, reckoningLine, reckoningSentence } from "./steuern";
import { centsText } from "../money/hand";

// "Steuern" (#41, knowledge/decision-taxes.md) in four steps (#92, docs/entwurf-layout/Steuern*.dc.html): the year as
// the forms of the return, each section with what counts in it and why. S: the sections with their sums, the bar of
// "Werbungskosten" against the "Arbeitnehmer-Pauschbetrag", the chosen section entry by entry and "So zählt …" for the
// chosen entry. M: every section one below the other, the documents in the list, the page of the chosen document with
// its amount marked, the tax profile with the two lump sums written out, the months of payment and the notes. L: the
// sections in two columns, the same entries by the day paid and the year beside the next one. XL: five columns. The core
// gives every amount with its parts; the view writes them and computes no tax and no refund.

const key = (entry: TaxEntryRow) => `${entry.document ?? ""}-${entry.booking ?? ""}`;
const work = (section: TaxSectionRow | undefined) => section?.category.group === "Werbungskosten";
const documents = (count: number) => `${count} ${count === 1 ? "Beleg" : "Belege"}`;

function Block({ name, label, className, children }: { name: string; label: string; className?: string; children: ReactNode }) {
  return (
    <section data-block={name} aria-label={label} className={cn("flex min-h-0 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel", className)}>
      {children}
    </section>
  );
}

function Heading({ title, hint }: { title: string; hint?: string }) {
  return (
    <div className="flex flex-col">
      <span className="font-semibold">{title}</span>
      {hint && <span className="text-small text-fg-muted">{hint}</span>}
    </div>
  );
}

export function Taxes({ onOpenDocument, onOpenBooking }: { onOpenDocument: (document: number) => void; onOpenBooking: (booking: number) => void }) {
  const step = useViewStep();
  const wide = atLeast(step, "M");
  const large = atLeast(step, "L");
  const [years, setYears] = useState<number[] | null>(null);
  const [year, setYear] = useState<number>(() => (import.meta.env.DEV && new URLSearchParams(window.location.search).has("year") ? Number(new URLSearchParams(window.location.search).get("year")) : new Date().getFullYear()));
  const [row, setRow] = useState<TaxYearRow | null>(null);
  const [beside, setBeside] = useState<TaxBesideRow | null>(null);
  const [chosenSection, setChosenSection] = useState<string | null>(null);
  const [chosenEntry, setChosenEntry] = useState<string | null>(null);
  // undefined while the detail of the chosen document loads, null when there is none (#158).
  const [detail, setDetail] = useState<DocumentDetail | null | undefined>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const [changing, setChanging] = useState<TaxEntryRow | null>(null);
  const [assigning, setAssigning] = useState<number | null>(null);
  const [profileOpen, setProfileOpen] = useState(false);
  // A month of "Wann bezahlt wurde" chosen: its entries are marked in the year and alone in the table by day (#92).
  const [paidMonth, setPaidMonth] = useState<number | null>(null);
  const exporting = useExport();
  // failure: both answers go to `useExport`, which shows a failure above the view.
  const exportYear = () => exporting.run(() => commands.exportTaxYear(year), () => commands.exportTaxYearAnyway(year));

  const load = useCallback(async (which: number) => {
    const result = await commands.taxYear(which);
    if (result.status === "ok") setRow(result.data);
    setFailure(result.status === "error" ? result.error.message : null);
  }, []);
  useEffect(() => {
    void commands.taxYears().then((result) => {
      // A failure leaves the running year and the one before, the year itself says what failed.
      if (result.status === "error") setFailure(result.error.message);
      const listed = result.status === "ok" ? result.data : [];
      const now = new Date().getFullYear();
      setYears([...new Set([now, now - 1, ...listed, year])].sort((a, b) => b - a).slice(0, 5));
    });
  }, [year]);
  useEffect(() => {
    setRow(null);
    setChosenSection(null);
    setChosenEntry(null);
    setPaidMonth(null);
    void load(year);
  }, [year, load]);
  useEffect(() => {
    if (!large) return;
    // failure: the year beside the next one says it could not be shown, the rest of the view stands.
    void commands.taxBeside(year).then((result) => setBeside(result.status === "ok" ? result.data : null));
  }, [year, large, row]);

  const sections = row?.sections ?? [];
  const section = sections.find((one) => one.category.key === chosenSection) ?? sections[0];
  const entries = sections.flatMap((one) => one.entries);
  const entry = section?.entries.find((one) => key(one) === chosenEntry) ?? entries.find((one) => key(one) === chosenEntry) ?? section?.entries[0];
  const entrySection = sections.find((one) => one.entries.some((other) => entry && key(other) === key(entry)));
  useEffect(() => {
    if (!wide || entry?.document == null) {
      setDetail(null);
      return;
    }
    let current = true;
    setDetail(undefined);
    // failure: the page and "Bezahlt mit" stay away, what counts stands from the year itself.
    void commands.documentDetail(entry.document).then((result) => current && setDetail(result.status === "ok" ? result.data : null));
    return () => {
      current = false;
    };
  }, [wide, entry?.document]);
  const choose = (one: TaxEntryRow) => {
    setChosenEntry(key(one));
    setChosenSection(one.category);
  };
  const reload = () => void load(year);

  const bar = years && (
    <BarActions>
      <Segmented label="Steuerjahr" value={String(year)} onChange={(value) => setYear(Number(value))} options={years.map((one) => ({ value: String(one), label: String(one) }))} />
      <Button kind="plain" icon="upload" busy={exporting.busy} onClick={() => void exportYear()}>
        Exportieren …
      </Button>
    </BarActions>
  );
  const notice = (
    <p data-notice className="text-small text-fg-muted">
      {row?.notice ?? "Keine Steuerberatung, bitte alles selbst prüfen."}
      {row && (row.valuesSource ? ` · Werte ${row.valuesSource}` : ` · Für ${year} sind keine Werte hinterlegt, Pauschalen fehlen.`)}
    </p>
  );
  const assignButton = (
    <Button size="small" className="self-start" onClick={() => setPicking(true)}>
      Beleg zuordnen …
    </Button>
  );

  const list = (
    <Block name="sections" label="Abschnitte">
      <Heading title={`Übersicht ${year}`} />
      <Failure text={failure} />
      {row === null ? (
        <LoadingRows loading={failure === null} />
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto">
          {row.groups.map((group) => (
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
                    <button key={label} type="button" onClick={() => setProfileOpen(true)} className="flex h-8 items-center justify-between gap-3 rounded-row pl-3 text-left text-small transition-quick hover:bg-hover">
                      <span className="truncate">
                        {label} <span className="text-fg-muted">· Profil</span>
                      </span>
                      <span className="tabular-nums">{value.text}</span>
                    </button>
                  ) : null,
                )}
              {sections
                .filter((one) => one.category.group === group.group)
                .map((one) => (
                  <div key={one.category.key} className="flex flex-col">
                    <button
                      type="button"
                      aria-pressed={one.category.key === section?.category.key}
                      aria-label={`${one.category.elster}, ${one.category.label}, ${one.counted.text}, ${documents(one.entries.length)}`}
                      onClick={() => {
                        setChosenSection(one.category.key);
                        setChosenEntry(one.entries[0] ? key(one.entries[0]) : null);
                      }}
                      className={cn("flex h-8 items-center justify-between gap-3 rounded-row pl-3 text-left text-small transition-quick hover:bg-hover", one.category.key === section?.category.key && !wide && "bg-selected")}
                    >
                      <span className="truncate">
                        {one.category.label} <span className="text-fg-muted">· {documents(one.entries.length)}</span>
                      </span>
                      <span className="tabular-nums">{one.counted.text}</span>
                    </button>
                    {wide &&
                      one.entries.map((other) => (
                        <button key={key(other)} type="button" aria-pressed={entry ? key(other) === key(entry) : false} onClick={() => choose(other)} className={cn("flex h-7 items-center justify-between gap-3 rounded-row pl-6 text-left text-small text-fg-muted transition-quick hover:bg-hover", entry && key(other) === key(entry) && "bg-selected text-fg")}>
                          <span className="truncate">{other.label}</span>
                          <span className="tabular-nums">{other.counted.text}</span>
                        </button>
                      ))}
                  </div>
                ))}
            </div>
          ))}
          {sections.length === 0 && <EmptyState icon="scale" title={`Für ${year} ist nichts zugeordnet`} hint="Ein Beleg kommt über „Beleg zuordnen …“ oder „Für die Steuer …“ an ihm hierher." />}
        </div>
      )}
      {assignButton}
    </Block>
  );

  const werbungskosten = row && <PauschBar row={row} year={year} />;

  const entryLine = (one: TaxEntryRow, owner: TaxSectionRow | undefined) => (
    <button key={key(one)} type="button" aria-label={reckoningSentence(one.label, one.reckoning, one.counted.text, work(owner))} aria-pressed={entry ? key(one) === key(entry) : false} onClick={() => choose(one)} className={cn("grid min-h-9 w-full grid-cols-[minmax(0,1fr)_6.5rem] items-center gap-3 rounded-row px-2 py-1 text-left text-small transition-quick hover:bg-hover", entry && key(one) === key(entry) && "bg-selected", paidMonth !== null && Number(one.day.slice(5, 7)) === paidMonth && "shadow-[inset_2px_0_0_var(--cat-1)]")}>
      <span className="flex min-w-0 flex-col">
        <span className="truncate">{one.label}</span>
        <span className="truncate text-fg-muted">
          {reckoningLine(one.reckoning, work(owner))} · bezahlt am {day(one.day)}
        </span>
      </span>
      <span className="text-right font-medium tabular-nums">{one.counted.text}</span>
    </button>
  );

  const chosenBlock = !wide && (
    <Block name="section" label={section ? `${section.category.elster}, ${section.counted.text}` : "Abschnitt"}>
      {section ? (
        <>
          <div className="flex items-baseline justify-between gap-3">
            <Heading title={section.category.label} hint={section.category.elster} />
            <span className="font-semibold tabular-nums">{section.counted.text}</span>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">{section.entries.map((one) => entryLine(one, section))}</div>
        </>
      ) : (
        <p className="text-small text-fg-muted">Für {year} ist nichts zugeordnet.</p>
      )}
    </Block>
  );

  const counts = entry && entrySection && (
    <Counts entry={entry} section={entrySection} year={year} detail={large ? (detail ?? null) : null} onOpenBooking={onOpenBooking} onOpenDocument={onOpenDocument} onChange={() => setChanging(entry)} wide={wide} />
  );

  const yearBlock = wide && row && (
    <Block name="year" label={`Das ganze Jahr ${year}`}>
      <Heading title={`Das ganze Jahr ${year}, Abschnitt für Abschnitt so, wie es in die Erklärung übertragen wird`} />
      {werbungskosten}
      <div className={cn("min-h-0 flex-1 overflow-y-auto", large && "columns-2 gap-6")}>
        {row.groups.map((group) => (
          <div key={group.group} className="mb-3 break-inside-avoid">
            <div className="flex h-9 items-center justify-between border-b border-line-strong font-semibold">
              <span>{group.heading}</span>
              <span className="tabular-nums">{group.counted.text}</span>
            </div>
            {group.group === "Werbungskosten" && row.commute && row.commute.result.cents > 0 && <LumpLine title="Entfernungspauschale" heading="Anlage N · Werbungskosten · Entfernungspauschale" amount={row.commute.result.text} line={commuteLine(row.commute)} onOpen={() => setProfileOpen(true)} />}
            {group.group === "Werbungskosten" && row.homeofficeParts && row.homeofficeParts.result.cents > 0 && <LumpLine title="Homeoffice-Pauschale" heading="Anlage N · Werbungskosten · Homeoffice-Pauschale" amount={row.homeofficeParts.result.text} line={homeofficeLine(row.homeofficeParts)} onOpen={() => setProfileOpen(true)} />}
            {sections
              .filter((one) => one.category.group === group.group)
              .map((one) => (
                <div key={one.category.key} role="group" aria-label={`${one.category.elster}, ${one.category.label}, ${one.counted.text}, ${documents(one.entries.length)}`} className="flex flex-col border-b border-line py-1">
                  <div className="flex items-baseline justify-between gap-3 px-2">
                    <span className="flex min-w-0 flex-col">
                      <span className="truncate font-medium">{one.category.label}</span>
                      <span className="truncate text-small text-fg-muted">{one.category.elster}</span>
                    </span>
                    <span className="font-medium tabular-nums">{one.counted.text}</span>
                  </div>
                  {one.entries.map((other) => entryLine(other, one))}
                </div>
              ))}
            {group.group.startsWith("Haushaltsnahe") && row.haushaltReduction && row.haushaltReduction.cents > 0 && <p className="px-2 pt-1 text-small text-fg-muted">Ermäßigung nach § 35a: {row.haushaltReduction.text}</p>}
            {group.group.startsWith("Handwerker") && row.handwerkerReduction && row.handwerkerReduction.cents > 0 && <p className="px-2 pt-1 text-small text-fg-muted">Ermäßigung nach § 35a: {row.handwerkerReduction.text}</p>}
          </div>
        ))}
        {entries.length < 4 && (
          <div className="flex flex-col gap-2 py-2 break-inside-avoid">
            <p className="text-small text-fg-muted">{entries.length === 0 ? `Für ${year} ist nichts zugeordnet.` : `Für ${year} ist sonst nichts zugeordnet.`}</p>
            {assignButton}
          </div>
        )}
      </div>
    </Block>
  );

  const documentBlock = wide && (
    <Block name="document" label="Beleg zur gewählten Zeile">
      {entry ? (
        <>
          <div className="flex items-baseline justify-between gap-3">
            <Heading title={entry.label} hint="Beleg zur gewählten Zeile" />
            <Button size="small" kind="plain" onClick={() => (entry.document !== null ? onOpenDocument(entry.document) : entry.booking !== null && onOpenBooking(entry.booking))}>
              {entry.document !== null ? "In „Dokumente“ öffnen ›" : "Buchung öffnen ›"}
            </Button>
          </div>
          {entry.document !== null && <MarkedPage document={entry.document} label={entry.label} detail={detail} />}
          {counts}
        </>
      ) : (
        <p className="text-small text-fg-muted">Kein Beleg gewählt.</p>
      )}
    </Block>
  );

  const profileBlock = wide && row && (
    <Block name="profile" label={`Steuerprofil ${year}`}>
      <Heading title="Was kein Beleg zeigt" hint={`Das Steuerprofil ${year}. Daraus rechnet das Archiv die zwei Pauschalen.`} />
      <div className="min-h-0 flex-1 overflow-y-auto">
        <ProfileForm row={row} year={year} onSaved={reload} />
      </div>
    </Block>
  );

  const monthsBlock = wide && row && (
    <Block name="months" label="Wann bezahlt wurde">
      <Heading title="Wann bezahlt wurde" hint="Das Jahr der Zahlung entscheidet, nicht das der Rechnung" />
      <PaidMonths row={row} chosen={paidMonth} onMonth={(month) => {
        const again = month === paidMonth;
        setPaidMonth(again ? null : month);
        const first = row.byDay.find((one) => Number(one.day.slice(5, 7)) === month);
        if (first && !again) choose(first);
      }} />
    </Block>
  );

  const notesBlock = wide && row && <Notes row={row} onChoose={choose} />;

  const byDay = large && row && (
    <Block name="byday" label="Dieselben Belege nach dem Tag der Zahlung">
      <div className="flex items-start justify-between gap-3">
        <Heading title="Dieselben Belege, nach dem Tag der Zahlung" hint={paidMonth === null ? `${documents(row.byDay.length)} · jeder zählt in genau einem Abschnitt` : `nur ${MONTHS[paidMonth - 1]}, bezahlt in diesem Monat`} />
        {paidMonth !== null && (
          <Button size="small" kind="plain" onClick={() => setPaidMonth(null)}>
            Alle Monate
          </Button>
        )}
      </div>
      <div role="table" aria-label="Belege nach dem Tag der Zahlung" className="min-h-0 flex-1 overflow-y-auto text-small">
        <div role="row" className="grid h-8 grid-cols-[6rem_minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,1.6fr)_6.5rem] items-center gap-3 px-2 text-fg-muted">
          <span role="columnheader">Bezahlt</span>
          <span role="columnheader">Beleg</span>
          <span role="columnheader">Abschnitt</span>
          <span role="columnheader">Rechnung</span>
          <span role="columnheader" className="text-right">
            Zählt
          </span>
        </div>
        {row.byDay.filter((one) => paidMonth === null || Number(one.day.slice(5, 7)) === paidMonth).map((one) => {
          const owner = sections.find((other) => other.category.key === one.category);
          return (
            <button key={key(one)} type="button" role="row" onClick={() => choose(one)} className={cn("grid h-9 w-full grid-cols-[6rem_minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,1.6fr)_6.5rem] items-center gap-3 border-t border-line px-2 text-left tabular-nums transition-quick hover:bg-hover", entry && key(one) === key(entry) && "bg-selected")}>
              <span role="cell">{day(one.day)}</span>
              <span role="cell" className="truncate">
                {one.label}
              </span>
              <span role="cell" className="truncate text-fg-muted">
                {owner?.category.label}
              </span>
              <span role="cell" className="truncate text-fg-muted">
                {reckoningLine(one.reckoning, work(owner))}
              </span>
              <span role="cell" className="text-right font-medium">
                {one.counted.text}
              </span>
            </button>
          );
        })}
      </div>
    </Block>
  );

  const besideBlock = large && <Beside beside={beside} />;

  const steps = (() => {
    if (step === "XL")
      return (
        <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.8fr)_minmax(0,1.3fr)_minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,0.9fr)] gap-4">
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.4fr)_minmax(0,1fr)] gap-4">
            {list}
            {notesBlock}
          </div>
          <div data-column className="grid min-h-0">{yearBlock}</div>
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1fr)_minmax(0,1fr)] gap-4">
            {byDay}
            {besideBlock}
          </div>
          <div data-column className="grid min-h-0">{documentBlock}</div>
          <div data-column className="grid min-h-0 grid-rows-[auto_minmax(0,1fr)] gap-4">
            {profileBlock}
            {monthsBlock}
          </div>
        </div>
      );
    if (large)
      return (
        <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.75fr)_minmax(0,2fr)_minmax(0,1fr)] gap-4">
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.6fr)_minmax(0,1fr)] gap-4">
            {list}
            {notesBlock}
          </div>
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.25fr)_minmax(0,1fr)] gap-4">
            {yearBlock}
            <div className="grid min-h-0 grid-cols-2 gap-4">
              {byDay}
              {besideBlock}
            </div>
          </div>
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.3fr)_auto_minmax(0,1fr)] gap-4">
            {documentBlock}
            {profileBlock}
            {monthsBlock}
          </div>
        </div>
      );
    if (wide)
      return (
        <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.8fr)_minmax(0,1.4fr)_minmax(0,1fr)] gap-4">
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.5fr)_minmax(0,1fr)] gap-4">
            {list}
            {notesBlock}
          </div>
          <div data-column className="grid min-h-0">{yearBlock}</div>
          <div data-column className="grid min-h-0 grid-rows-[minmax(0,1.2fr)_auto_minmax(0,1fr)] gap-4">
            {documentBlock}
            {profileBlock}
            {monthsBlock}
          </div>
        </div>
      );
    return (
      <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,0.9fr)_minmax(0,1.1fr)] gap-4">
        <div data-column className="grid min-h-0">{list}</div>
        <div data-column className="grid min-h-0 grid-rows-[auto_minmax(0,1fr)_auto] gap-4">
          <Block name="bar" label={`Werbungskosten ${year}`}>
            {werbungskosten ?? <LoadingRows loading={failure === null} />}
          </Block>
          {chosenBlock}
          <Block name="counts" label="So zählt der Beleg">
            {counts ?? <p className="text-small text-fg-muted">Kein Beleg gewählt.</p>}
          </Block>
        </div>
      </div>
    );
  })();

  return (
    <>
      {bar}
      <div data-taxes className="flex min-h-0 flex-1 flex-col gap-3 px-6 pt-4 pb-6">
        {notice}
        {exporting.element}
        {steps}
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

/** "Werbungskosten" against the "Arbeitnehmer-Pauschbetrag": one bar of its parts in the ramp, the lump sum a line. */
function PauschBar({ row, year }: { row: TaxYearRow; year: number }) {
  const parts = [
    ...(row.entfernungspauschale && row.entfernungspauschale.cents > 0 ? [{ name: "Entfernung", cents: row.entfernungspauschale.cents }] : []),
    ...(row.homeoffice && row.homeoffice.cents > 0 ? [{ name: "Homeoffice", cents: row.homeoffice.cents }] : []),
    ...row.sections.filter((one) => one.category.group === "Werbungskosten" && one.counted.cents > 0).map((one) => ({ name: one.category.label, cents: one.counted.cents })),
  ];
  const most = Math.max(row.werbungskosten.cents, row.pauschbetrag?.cents ?? 0, 1);
  const words = row.pauschbetrag
    ? row.abovePauschbetrag && row.abovePauschbetrag.cents > 0
      ? `${row.abovePauschbetrag.text} über dem Pauschbetrag`
      : `noch ${row.belowPauschbetrag?.text ?? ""} bis zum Pauschbetrag`
    : `Für ${year} ist kein Pauschbetrag hinterlegt`;
  const sentence = `Werbungskosten ${year}: ${row.werbungskosten.text}${row.pauschbetrag ? `, Arbeitnehmer-Pauschbetrag ${row.pauschbetrag.text}, ${words}` : `, ${words}`}.`;
  return (
    <figure data-chart="pausch" aria-label={sentence} className="m-0 flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <span>
          <span className="text-[22px] leading-tight font-semibold tabular-nums">{row.werbungskosten.text}</span> <span className="text-small text-fg-muted">Werbungskosten {year}</span>
        </span>
        <span className={cn("text-small", row.abovePauschbetrag && row.abovePauschbetrag.cents > 0 ? "font-medium" : "text-fg-muted")}>{words}</span>
      </div>
      <div aria-hidden className="relative flex h-3.5 gap-px">
        {parts.map((part, at) => (
          <span key={part.name} title={part.name} className={cn("h-full", at === 0 && "rounded-l-[3px]", at === parts.length - 1 && "rounded-r-[3px]")} style={{ width: `${(part.cents / most) * 100}%`, background: rampColor(at + 1) }} />
        ))}
        {row.pauschbetrag && <span className="absolute -inset-y-1 w-0.5 rounded-full" style={{ left: `${(row.pauschbetrag.cents / most) * 100}%`, background: "var(--cat-1)" }} />}
      </div>
      <span aria-hidden className="text-small text-fg-muted">
        {parts.map((part) => part.name).join(" · ")}
        {row.pauschbetrag && ` · Strich: Arbeitnehmer-Pauschbetrag ${row.pauschbetrag.text}. Erst darüber wirkt ein Beleg.`}
      </span>
    </figure>
  );
}

function LumpLine({ title, heading, amount, line, onOpen }: { title: string; heading: string; amount: string; line: string; onOpen: () => void }) {
  return (
    <button type="button" aria-label={`${heading}, ${amount}: ${line}`} onClick={onOpen} className="flex w-full flex-col gap-0.5 border-b border-line px-2 py-1.5 text-left transition-quick hover:bg-hover">
      <span className="flex items-baseline justify-between gap-3">
        <span className="font-medium">
          {title} <span className="text-small font-normal text-fg-muted">· Profil</span>
        </span>
        <span className="font-medium tabular-nums">{amount}</span>
      </span>
      <span className="text-small text-fg-muted">{line}</span>
    </button>
  );
}

/** "So zählt …": the parts of what counts for the chosen entry, from L on with the booking that paid it. */
function Counts({ entry, section, year, detail, onOpenBooking, onOpenDocument, onChange, wide }: { entry: TaxEntryRow; section: TaxSectionRow; year: number; detail: DocumentDetail | null; onOpenBooking: (booking: number) => void; onOpenDocument: (document: number) => void; onChange: () => void; wide: boolean }) {
  const paid = detail?.paidBy[0];
  const lines: [string, ReactNode][] = [
    ["Kategorie", section.category.label],
    ["Betrag, brutto", entry.reckoning.gross.text],
    ...(entry.reckoning.labour ? ([["Lohnanteil", entry.reckoning.labour.text]] as [string, ReactNode][]) : []),
    ["Erstattet", entry.reckoning.refunded.text],
    [work(section) ? "Anteil beruflich" : "Anteil", `${entry.reckoning.sharePercent} %`],
    ["Zählt", entry.counted.text],
    ["Steuerjahr", `${year}, bezahlt am ${day(entry.day)}`],
    ...(paid
      ? ([
          [
            "Bezahlt mit",
            <button key="paid" type="button" onClick={() => onOpenBooking(paid.booking)} className="text-right underline-offset-2 hover:underline">
              {paid.accountName}, Buchung vom {day(paid.day)} ›
            </button>,
          ],
        ] as [string, ReactNode][])
      : []),
    ...(detail ? ([["Zugeordnet oder zuletzt geändert", day(entry.madeAt)]] as [string, ReactNode][]) : []),
    ...entry.notes.map((note) => ["Hinweis", note] as [string, ReactNode]),
  ];
  return (
    <div className="flex min-h-0 flex-col gap-1" aria-label={reckoningSentence(entry.label, entry.reckoning, entry.counted.text, work(section))}>
      <span className="font-medium">So zählt {entry.label}</span>
      <div className="flex flex-col text-small">
        {lines.map(([label, value], at) => (
          <div key={`${label}-${at}`} className={cn("flex justify-between gap-3 border-t border-line py-1 tabular-nums", label === "Zählt" && "font-semibold")}>
            <span className="text-fg-muted">{label}</span>
            <span className="truncate">{value}</span>
          </div>
        ))}
      </div>
      <div className="flex gap-2 pt-1">
        <Button size="small" onClick={onChange}>
          Zuordnung ändern …
        </Button>
        {!wide && (
          <Button size="small" kind="plain" onClick={() => (entry.document !== null ? onOpenDocument(entry.document) : entry.booking !== null && onOpenBooking(entry.booking))}>
            Beleg öffnen ›
          </Button>
        )}
      </div>
    </div>
  );
}

/** The page of the chosen document at the width it is shown, the place of its amount marked where the archive stored it. */
function MarkedPage({ document, label, detail }: { document: number; label: string; detail: DocumentDetail | null | undefined }) {
  const gross = detail?.values.find((value) => value.field === "gross" && value.page != null) ?? detail?.values.find((value) => value.amount && value.page != null);
  const page = gross?.page ?? 1;
  const mark = gross?.mark;
  return (
    <div className="relative min-h-0 flex-1 overflow-hidden rounded-[6px] bg-hover">
      <PageOrMail document={document} fileType={detail === undefined ? undefined : (detail?.fileType ?? null)} large className="h-full max-h-none">
        <PageImage
          document={document}
          page={page}
          fit
          label={`Seite ${page} von ${label}`}
          className="h-full"
          overlay={mark ? <span aria-hidden data-mark className="absolute rounded-[2px] bg-accent/20 shadow-[0_0_0_2px_var(--accent)]" style={{ left: `${(mark[0] ?? 0) * 100}%`, top: `${(mark[1] ?? 0) * 100}%`, width: `${(mark[2] ?? 0) * 100}%`, height: `${(mark[3] ?? 0) * 100}%` }} /> : undefined}
        />
      </PageOrMail>
    </div>
  );
}

/** "Wann bezahlt wurde": the months as a chart with its axis and as a table; a month far above the others cut and named. */
function PaidMonths({ row, chosen, onMonth }: { row: TaxYearRow; chosen: number | null; onMonth: (month: number) => void }) {
  const gross = row.months.map((month) => month.gross.cents);
  const { values, cut } = monthsAxis(gross);
  const axis = axisTicks(values, 3);
  const sentence = `Bezahlte Belege ${row.year} nach Monat: ${row.months.filter((month) => month.count > 0).map((month) => `${MONTHS[month.month - 1]} ${month.gross.text}`).join(", ") || "keine"}.`;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      <figure data-chart="stacked" aria-label={sentence} className="m-0 flex flex-col gap-1">
        <div className="h-28 pt-2">
          <Axis axis={axis}>
            <div className="flex h-full">
              {row.months.map((month, at) => (
                <button key={month.month} type="button" disabled={month.count === 0} aria-pressed={chosen === month.month} aria-label={`${MONTHS[at]}: ${documents(month.count)}, ${month.gross.text}`} title={`${MONTHS[at]}: ${month.gross.text}`} onClick={() => onMonth(month.month)} className={cn("relative block h-full min-w-0 flex-1 rounded-[4px] hover:bg-hover", chosen === month.month && "bg-selected")}>
                  <span className="absolute bottom-0 left-1/2 w-[55%] max-w-8 -translate-x-1/2 rounded-t-[3px]" style={{ height: `${Math.min(1, share(month.gross.cents, axis)) * 100}%`, background: rampColor(1) }} />
                  {at === cut && <span className="absolute top-0 left-1/2 h-1 w-[55%] max-w-8 -translate-x-1/2 bg-surface" style={{ boxShadow: "0 1px 0 var(--line-strong)" }} />}
                </button>
              ))}
            </div>
          </Axis>
        </div>
        <div aria-hidden className="flex pl-16 text-[11px] text-fg-muted">
          {MONTH_LETTERS.map((letter, at) => (
            <span key={`${letter}-${at}`} className="flex-1 text-center">
              {letter}
            </span>
          ))}
        </div>
      </figure>
      {cut !== null && <p className="text-small text-fg-muted">{MONTHS[cut]} ragt über die Achse: {row.months[cut]?.gross.text}.</p>}
      <div role="table" aria-label="Monate der Zahlung" className="min-h-0 flex-1 overflow-y-auto text-small tabular-nums">
        <div role="row" className="grid h-7 grid-cols-[minmax(0,1fr)_4rem_6.5rem] items-center gap-2 text-fg-muted">
          <span role="columnheader">Monat</span>
          <span role="columnheader" className="text-right">
            Belege
          </span>
          <span role="columnheader" className="text-right">
            Rechnungen
          </span>
        </div>
        {row.months.map((month, at) => (
          <div key={month.month} role="row" className="grid h-7 grid-cols-[minmax(0,1fr)_4rem_6.5rem] items-center gap-2 border-t border-line">
            <span role="cell">{MONTHS[at]}</span>
            <span role="cell" className="text-right">
              {month.count > 0 ? month.count : ""}
              {month.fromInvoice > 0 && <span className="text-fg-muted"> ({month.fromInvoice} nach Rechnung)</span>}
            </span>
            <span role="cell" className="text-right">
              {month.count > 0 ? month.gross.text : ""}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

/** "Hinweise": what the owner should look at, never blocking; each leads to the entry it is about. */
function Notes({ row, onChoose }: { row: TaxYearRow; onChoose: (entry: TaxEntryRow) => void }) {
  const noted = row.byDay.flatMap((entry) => entry.notes.map((note) => ({ entry, note })));
  const shares = row.byDay.filter((entry) => entry.reckoning.sharePercent < 100).map((entry) => ({ entry, note: `Anteil ${entry.reckoning.sharePercent} % von dir gesetzt, nicht aus dem Beleg` }));
  const refunds = row.byDay.filter((entry) => entry.reckoning.refunded.cents > 0).map((entry) => ({ entry, note: `${entry.reckoning.refunded.text} erstattet, es zählt der Rest` }));
  const all = [...noted, ...shares, ...refunds];
  return (
    <Block name="notes" label="Hinweise">
      <Heading title="Hinweise" hint="Sie halten nichts auf, sie sagen nur, wo du selbst hinsehen solltest." />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {all.map(({ entry, note }, at) => (
          <button key={`${key(entry)}-${at}`} type="button" onClick={() => onChoose(entry)} className="flex min-h-9 w-full items-center justify-between gap-3 border-t border-line px-1 text-left text-small transition-quick hover:bg-hover">
            <span className="flex min-w-0 flex-col">
              <span className="truncate">{entry.label}</span>
              <span className="truncate text-fg-muted">{note}</span>
            </span>
            <span aria-hidden>›</span>
          </button>
        ))}
        {row.valuesSource?.startsWith("Werte wie") && <p className="border-t border-line py-2 text-small text-fg-muted">{row.year} rechnet mit den {row.valuesSource.replace("Werte wie", "Werten von")} und sagt es.</p>}
        {all.length === 0 && <p className="py-2 text-small text-fg-muted">Keine Hinweise für {row.year}.</p>}
      </div>
    </Block>
  );
}

/** The year beside the next one, section by section with the difference; a running year with what it holds so far. */
function Beside({ beside }: { beside: TaxBesideRow | null }) {
  return (
    <Block name="beside" label={beside ? `${beside.earlier} neben ${beside.later}` : "Das Jahr neben dem nächsten"}>
      <Heading title={beside ? `${beside.earlier} neben ${beside.later}` : "Das Jahr neben dem nächsten"} hint={beside?.running ? `${beside.later} läuft noch, Stand ${day(beside.running).slice(0, 6)}` : undefined} />
      {beside === null ? (
        <p className="text-small text-fg-muted">Der Vergleich ließ sich nicht zeigen.</p>
      ) : (
        <div role="table" aria-label={`${beside.earlier} neben ${beside.later}`} className="min-h-0 flex-1 overflow-y-auto text-small tabular-nums">
          <div role="row" className="grid h-7 grid-cols-[minmax(0,1.6fr)_repeat(3,minmax(0,1fr))] items-center gap-2 text-fg-muted">
            <span role="columnheader">Abschnitt</span>
            <span role="columnheader" className="text-right">
              {beside.earlier}
            </span>
            <span role="columnheader" className="text-right">
              {beside.later}
              {beside.running ? " bisher" : ""}
            </span>
            <span role="columnheader" className="text-right">
              Unterschied
            </span>
          </div>
          {beside.lines.map((line, at) => (
            <div key={`${line.label}-${at}`} role="row" className={cn("grid h-7 grid-cols-[minmax(0,1.6fr)_repeat(3,minmax(0,1fr))] items-center gap-2 border-t", line.kind === "group" ? "border-line-strong font-medium" : "border-line")}>
              <span role="cell" className={cn("truncate", line.kind === "section" && "pl-3")}>
                {line.label}
              </span>
              <span role="cell" className="text-right">
                {line.earlier.text}
              </span>
              <span role="cell" className="text-right">
                {line.later.text}
              </span>
              <span role="cell" className="text-right text-fg-muted">
                {line.difference?.text ?? "gleich"}
              </span>
            </div>
          ))}
          {beside.alone.map((one) => (
            <p key={one.label} className="pt-2 text-fg-muted">
              {aloneSentence(one, beside.running !== null)}
            </p>
          ))}
        </div>
      )}
    </Block>
  );
}

/** The tax profile, what no document shows, with the two lump sums written out from it. */
function ProfileForm({ row, year, onSaved }: { row: TaxYearRow; year: number; onSaved: () => void }) {
  const [profile, setProfile] = useState<TaxProfileRow>(row.profile);
  // The numbers stay as typed until they are saved (#128): read on every key, "12,50" lost its comma.
  const [texts, setTexts] = useState<ProfileTexts>(() => profileTexts(row.profile));
  const [saved, setSaved] = useState(false);
  const [profileFailure, setProfileFailure] = useState<string | null>(null);
  useEffect(() => {
    setProfile(row.profile);
    setTexts(profileTexts(row.profile));
  }, [row.profile]);
  const number = (field: keyof ProfileTexts, label: string, euros = false) => (
    <TextField
      label={label}
      inputMode={euros ? "decimal" : "numeric"}
      suffix={euros ? "€" : undefined}
      value={texts[field]}
      onChange={(value) => {
        setTexts({ ...texts, [field]: value });
        setSaved(false);
      }}
    />
  );
  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        const read = readProfile(texts, profile);
        if ("error" in read) {
          setProfileFailure(read.error);
          return;
        }
        void commands.setTaxProfile(year, read.profile).then((result) => {
          if (result.status === "ok") {
            setSaved(true);
            setProfileFailure(null);
            onSaved();
          } else setProfileFailure(result.error.message);
        });
      }}
    >
      <div className="grid grid-cols-2 gap-3">
        {number("commuteKm", "Kilometer zur Arbeit")}
        {number("commuteDays", "Tage im Büro")}
        {number("homeofficeDays", "Tage zu Hause")}
        {number("employerCommuteCents", "Zuschuss Arbeitsweg", true)}
      </div>
      <Switch label="Eigenes Auto" checked={profile.ownCar} onChange={(ownCar) => setProfile({ ...profile, ownCar })} />
      {row.commute ? (
        <div className="flex flex-col gap-0.5 text-small">
          <span className="flex justify-between gap-3 font-medium">
            <span>Entfernungspauschale</span>
            <span className="tabular-nums">{row.commute.result.text}</span>
          </span>
          <span className="text-fg-muted">{commuteLine(row.commute)}</span>
          <span className="text-fg-muted">{ratesLine(row.commute, year)}</span>
        </div>
      ) : (
        <p className="text-small text-fg-muted">Für {year} sind keine Werte hinterlegt, deshalb rechnet das Archiv keine Pauschale.</p>
      )}
      {row.homeofficeParts && (
        <div className="flex flex-col gap-0.5 text-small">
          <span className="flex justify-between gap-3 font-medium">
            <span>Homeoffice-Pauschale</span>
            <span className="tabular-nums">{row.homeofficeParts.result.text}</span>
          </span>
          <span className="text-fg-muted">
            {homeofficeLine(row.homeofficeParts)}, höchstens {row.homeofficeParts.max.text} im Jahr
          </span>
        </div>
      )}
      <div className="flex items-center gap-3">
        <Button type="submit" kind="primary" size="small">
          Sichern
        </Button>
        {saved && <span className="text-small text-fg-muted">Gesichert</span>}
      </div>
      <Failure text={profileFailure} />
    </form>
  );
}

/** "Beleg zuordnen …": a document of the archive chosen by its name, then "Wofür zählt es bei der Steuer?". */
function PickDocument({ open, onClose, onPick }: { open: boolean; onClose: () => void; onPick: (document: number) => void }) {
  const [rows, setRows] = useState<DocumentRow[]>([]);
  const [text, setText] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    setText("");
    void commands.listDocuments().then((result) => {
      if (result.status === "ok") setRows(result.data);
      setFailure(result.status === "error" ? result.error.message : null);
    });
  }, [open]);
  const words = text.trim().toLowerCase();
  const shown = rows.filter((row) => row.kind !== "statement" && (words === "" || row.name.toLowerCase().includes(words))).slice(0, 8);
  return (
    <Dialog open={open} onClose={onClose} title="Beleg zuordnen" actions={<Button onClick={onClose}>Abbrechen</Button>}>
      <div className="flex flex-col gap-3">
        <TextField label="Beleg suchen" value={text} onChange={setText} />
        <Failure text={failure} />
        <div className="flex flex-col">
          {shown.map((row) => (
            <button key={row.id} type="button" onClick={() => onPick(row.id)} className="flex h-9 items-center justify-between gap-3 rounded-row border-t border-line px-2 text-left text-small transition-quick hover:bg-hover">
              <span className="truncate">{row.name}</span>
              <span className="text-fg-muted tabular-nums">{row.day ? day(row.day) : ""}</span>
            </button>
          ))}
          {shown.length === 0 && <p className="py-2 text-small text-fg-muted">Kein Beleg passt.</p>}
        </div>
      </div>
    </Dialog>
  );
}

/** "Für die Steuer …" of a document or a booking, or of several documents at once (#72), each with the same assignment. */
export function AssignTax({ open, document, documents, booking, onClose }: { open: boolean; document?: number; documents?: number[]; booking?: number; onClose: () => void }) {
  const [categories, setCategories] = useState<TaxCategoryRow[]>([]);
  const [category, setCategory] = useState("");
  const [share, setShare] = useState("100");
  const [refunded, setRefunded] = useState("0");
  const [labour, setLabour] = useState("");
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setError(undefined);
    // failure: the command has no failure of its own, a fault of the bridge leaves the list empty and says so.
    void commands.taxCategories().then(setCategories, () => setError("Die Kategorien ließen sich nicht laden."));
    // "Zuordnung ändern …" starts from the assignment as it stands, so saving keeps what it does not change (#128).
    setCategory("");
    setShare("100");
    setRefunded("0");
    setLabour("");
    if (document === undefined && booking === undefined) return;
    let current = true;
    void commands.taxAssignment(document ?? null, booking ?? null).then((result) => {
      if (!current) return;
      if (result.status === "error") {
        setError(result.error.message);
        return;
      }
      const found = result.data;
      if (!found) return;
      setCategory(found.category);
      setShare(String(found.sharePercent));
      setRefunded(centsText(found.refundedCents));
      setLabour(found.labourCents === null ? "" : centsText(found.labourCents));
    });
    return () => {
      current = false;
    };
  }, [open, document, booking]);
  const chosen = categories.find((one) => one.key === category);
  const save = async () => {
    const amounts = assignmentAmounts(refunded, chosen?.key === "handwerker" ? labour : "");
    if ("error" in amounts) {
      setError(amounts.error);
      return;
    }
    const percent = /^\d+$/.test(share.trim()) ? Number(share.trim()) : NaN;
    if (!(percent >= 1 && percent <= 100)) {
      setError("Bitte den Anteil als ganze Zahl von 1 bis 100 eingeben.");
      return;
    }
    const targets = documents && documents.length > 0 ? documents.map((one) => ({ document: one, booking: null })) : [{ document: document ?? null, booking: booking ?? null }];
    for (const target of targets) {
      const result = await commands.assignTax({ ...target, category, sharePercent: percent, ...amounts });
      if (result.status === "error") {
        setError(result.error.message);
        return;
      }
    }
    onClose();
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Wofür zählt es bei der Steuer?"
      actions={
        <>
          {(document !== undefined || booking !== undefined) && (
            <Button
              kind="plain"
              onClick={() =>
                void commands.unassignTax(document ?? null, booking ?? null).then((result) => {
                  if (result.status === "ok") onClose();
                  else setError(result.error.message);
                })
              }
            >
              Keine Steuer
            </Button>
          )}
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={!category} onClick={() => void save()}>
            Zuordnen
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <SelectField label="Kategorie" value={category} onChange={setCategory} options={[{ value: "", label: "Wählen" }, ...categories.map((one) => ({ value: one.key, label: one.label }))]} />
        {chosen && <span className="text-small text-fg-muted">{chosen.elster}</span>}
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Anteil beruflich in %" inputMode="numeric" value={share} onChange={setShare} />
          <TextField label="Erstattet in €" inputMode="decimal" value={refunded} onChange={setRefunded} />
          {chosen?.key === "handwerker" && <TextField label="Lohnanteil in €" inputMode="decimal" value={labour} onChange={setLabour} />}
        </div>
        {error && <p className="text-small text-danger">{error}</p>}
        <p className="text-small text-fg-muted">Keine Steuerberatung, bitte selbst prüfen.</p>
      </div>
    </Dialog>
  );
}
