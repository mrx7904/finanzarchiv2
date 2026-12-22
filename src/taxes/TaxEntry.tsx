import { type ReactNode, useState } from "react";
import { type DocumentDetail_Serialize as DocumentDetail, type TaxEntryRow_Serialize as TaxEntryRow, type TaxSectionRow_Serialize as TaxSectionRow, commands } from "../bindings";
import { PageImage } from "../documents/PageImage";
import { PageOrMail } from "../documents/MailText";
import { formatIsoDay } from "../money/describe";
import { Button, Failure, cn } from "../ui";
import { reckoningSentence } from "./steuern";
import { Block, Heading, type TaxView, openEntry } from "./TaxBlock";
import { isWorkSection } from "./useTaxes";

/** The document of the chosen entry from M on: its page with the amount marked, and how it counts. */
export function documentBlock(view: TaxView) {
  const { entry, detail } = view;
  return (
    <Block name="document" label="Beleg zur gewählten Zeile">
      {entry ? (
        <>
          <div className="flex items-baseline justify-between gap-3">
            <Heading title={entry.label} hint="Beleg zur gewählten Zeile" />
            <Button size="small" kind="plain" onClick={() => openEntry(view, entry)}>
              {entry.document !== null ? "In „Dokumente“ öffnen ›" : "Buchung öffnen ›"}
            </Button>
          </div>
          {entry.document !== null && <MarkedPage document={entry.document} label={entry.label} detail={detail} />}
          {countsOf(view)}
        </>
      ) : (
        <p className="text-small text-fg-muted">Kein Beleg gewählt.</p>
      )}
    </Block>
  );
}

/** "So zählt …" of the chosen entry, nothing while none is chosen. The booking that paid it shows from L on. */
export function countsOf(view: TaxView) {
  const { entry, entrySection, year, large, detail, wide } = view;
  return entry && entrySection && <Counts entry={entry} section={entrySection} year={year} detail={large ? (detail ?? null) : null} onOpenBooking={view.onOpenBooking} onOpenEntry={() => openEntry(view, entry)} onChange={() => view.change(entry)} onUndoRule={view.reload} wide={wide} />;
}

type CountsLine = { label: string; value: ReactNode; counts?: boolean };

type CountsProps = { entry: TaxEntryRow; section: TaxSectionRow; year: number; detail: DocumentDetail | null; onOpenBooking: (booking: number) => void; onOpenEntry: () => void; onChange: () => void; onUndoRule: () => void; wide: boolean };

function Counts(props: CountsProps) {
  const { entry, section, onOpenEntry, onChange, onUndoRule, wide } = props;
  const lines = countsLines(props);
  const [failure, setFailure] = useState<string | null>(null);
  const undoRule = async () => {
    const result = await commands.unassignTax(entry.document, entry.booking);
    setFailure(result.status === "error" ? result.error.message : null);
    if (result.status === "ok") onUndoRule();
  };
  return (
    <div className="flex min-h-0 flex-col gap-1" aria-label={reckoningSentence(entry.label, entry.reckoning, entry.counted.text, isWorkSection(section))}>
      <span className="font-medium">So zählt {entry.label}</span>
      <div className="flex flex-col text-small">
        {lines.map(({ label, value, counts }, at) => (
          <div key={`${label}-${at}`} className={cn("flex justify-between gap-3 border-t border-line py-1 tabular-nums", counts && "font-semibold")}>
            <span className="text-fg-muted">{label}</span>
            <span className="truncate">{value}</span>
          </div>
        ))}
      </div>
      <div className="flex gap-2 pt-1">
        <Button size="small" onClick={onChange}>
          Zuordnung ändern …
        </Button>
        {entry.rule && (
          <Button size="small" kind="plain" onClick={() => void undoRule()}>
            Rückgängig
          </Button>
        )}
        {!wide && (
          <Button size="small" kind="plain" onClick={onOpenEntry}>
            Beleg öffnen ›
          </Button>
        )}
      </div>
      <Failure text={failure} />
    </div>
  );
}

function countsLines({ entry, section, year, detail, onOpenBooking }: CountsProps): CountsLine[] {
  const paid = detail?.paidBy[0];
  const { reckoning } = entry;
  return [
    { label: "Kategorie", value: section.category.label },
    { label: "Betrag, brutto", value: reckoning.gross.text },
    ...(reckoning.labour ? [{ label: "Lohnanteil", value: reckoning.labour.text }] : []),
    { label: "Erstattet", value: reckoning.refunded.text },
    { label: isWorkSection(section) ? "Anteil beruflich" : "Anteil", value: `${reckoning.sharePercent} %` },
    { label: "Zählt", value: entry.counted.text, counts: true },
    { label: "Steuerjahr", value: `${year}, bezahlt am ${formatIsoDay(entry.day)}` },
    ...(paid
      ? [
          {
            label: "Bezahlt mit",
            value: (
              <button key="paid" type="button" onClick={() => onOpenBooking(paid.booking)} className="text-right underline-offset-2 hover:underline">
                {paid.accountName}, Buchung vom {formatIsoDay(paid.day)} ›
              </button>
            ),
          },
        ]
      : []),
    ...(entry.rule ? [{ label: "Warum?", value: <span title={entry.rule.why}>{entry.rule.why}</span> }] : []),
    ...(detail ? [{ label: "Zugeordnet oder zuletzt geändert", value: formatIsoDay(entry.madeAt) }] : []),
    ...entry.notes.map((note) => ({ label: "Hinweis", value: note })),
  ];
}

/** The page of the chosen document at the width it is shown, the place of its amount marked where the archive stored it. */
function MarkedPage({ document, label, detail }: { document: number; label: string; detail: DocumentDetail | null | undefined }) {
  const gross = detail?.values.find((value) => value.theAmount);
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
          overlay={mark ? <span aria-hidden data-mark data-theme="light" className="absolute rounded-[2px] bg-accent/20 shadow-[0_0_0_2px_var(--accent)]" style={{ left: `${(mark[0] ?? 0) * 100}%`, top: `${(mark[1] ?? 0) * 100}%`, width: `${(mark[2] ?? 0) * 100}%`, height: `${(mark[3] ?? 0) * 100}%` }} /> : undefined}
        />
      </PageOrMail>
    </div>
  );
}
