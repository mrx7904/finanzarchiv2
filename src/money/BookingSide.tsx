import { type BookingRow, type CategoryRow, type FileType, commands } from "../bindings";
import { PageOrMail } from "../documents/MailText";
import { PageImage } from "../documents/PageImage";
import { Button, Failure, SelectField, atLeast, type Step } from "../ui";
import { BookingDetail } from "./BookingDetail";
import { bookingsWord, categoryOptions } from "./describe";
import type { BookingChoice } from "./useBookings";

/** The detail at L holds the page of the document whole, at XL the document small with its data. */
export const DETAIL_WITH_PAGE = 1040;
export const DETAIL_SMALL = 400;
/** The padding of the detail on both sides of the page. */
const DETAIL_PADDING_PX = 32;
const SMALL_PAGE_PX = 96;

type SideProps = {
  choice: BookingChoice;
  selected: BookingRow | null;
  categories: CategoryRow[];
  step: Step;
  /** The bookings loaded, among which those of the chosen party are counted from M on. */
  rows: BookingRow[] | null;
  onChanged: () => void;
  onCategory: (row: BookingRow, value: string) => void;
  onCategoryForParty: (row: BookingRow, value: string) => void;
  onSeveral: (value: string) => void;
  onOpenDocument: (document: number) => void;
};

/**
 * What stands in the detail: several chosen, one booking, a booking just removed, or none. The four are called as
 * functions, so an element they share stays the one React keeps.
 */
export function BookingSide({ choice, selected, ...side }: SideProps) {
  if (choice.picked.length > 1) return several(choice, side.categories, side.onSeveral);
  if (selected) return chosen({ choice, selected, ...side });
  if (choice.undoRemoval) return removed(choice, side.onChanged);
  return <p className="text-fg-muted">{choice.missing ? "Die Buchung gibt es nicht mehr" : "Keine Buchung gewählt"}</p>;
}

function several(choice: BookingChoice, categories: CategoryRow[], onSeveral: (value: string) => void) {
  return (
    <div className="flex flex-col gap-3">
      <span className="text-title font-semibold tabular-nums">{choice.picked.length} Buchungen</span>
      <SelectField
        label="Kategorie für alle"
        value={choice.forSeveral}
        onChange={(value) => {
          choice.setForSeveral(value);
          onSeveral(value);
        }}
        options={[{ value: "", label: "Wählen" }, { value: "none", label: "Keine" }, { divider: true }, ...categoryOptions(categories)]}
      />
      <Failure text={choice.categoryFailure} />
    </div>
  );
}

function chosen({ choice, selected, categories, step, rows, onChanged, onCategory, onCategoryForParty, onOpenDocument }: Omit<SideProps, "onSeveral"> & { selected: BookingRow }) {
  const wide = atLeast(step, "M");
  const partyCount = wide ? (rows?.filter((row) => row.party !== null && row.party === selected.party).length ?? 0) : 0;
  return (
    <>
      {wide && selected.party !== null && (
        <p className="text-small text-fg-muted">
          {partyCount} {bookingsWord(partyCount)} von {selected.party} in diesen Monaten
        </p>
      )}
      {atLeast(step, "L") && selected.documents[0] && <BookingPage step={step} document={selected.documents[0]} />}
      <BookingDetail
        key={selected.id}
        booking={selected.id}
        listed={selected}
        categories={categories}
        category={selected.category ?? null}
        categoryByParty={selected.categoryByParty}
        onCategory={(value) => onCategory(selected, value)}
        onCategoryForParty={(value) => onCategoryForParty(selected, value)}
        onChanged={onChanged}
        failure={choice.categoryFailure}
        onOpenDocument={onOpenDocument}
        onRemoved={(change) => {
          choice.setUndoRemoval({ change, booking: selected.id });
          // The removed booking is chosen no more, also not among several.
          choice.setPicked([]);
          onChanged();
        }}
      />
    </>
  );
}

function removed(choice: BookingChoice, onChanged: () => void) {
  const undo = (removal: { change: number; booking: number }) =>
    void commands.undoHandChange(removal.change).then((result) => {
      if (result.status === "error") {
        choice.setCategoryFailure(result.error.message);
        return;
      }
      choice.setUndoRemoval(null);
      choice.chooseOnly(removal.booking);
      onChanged();
    });
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <span>Buchung gelöscht.</span>
        <Button size="small" kind="plain" onClick={() => choice.undoRemoval && undo(choice.undoRemoval)}>
          Rückgängig
        </Button>
      </div>
      {/* A "Rückgängig" refused says why where it was asked. */}
      <Failure text={choice.categoryFailure} />
    </div>
  );
}

/** The page whole at L, small with its name at XL. */
function BookingPage({ step, document }: { step: Step; document: { document: number; name: string; fileType?: FileType | null } }) {
  return step === "L" ? (
    <PageOrMail document={document.document} fileType={document.fileType ?? null} large className="rounded-control">
      <PageImage document={document.document} page={1} width={DETAIL_WITH_PAGE - DETAIL_PADDING_PX} label={`Seite 1 von ${document.name}`} className="rounded-control" />
    </PageOrMail>
  ) : (
    <div className="flex items-start gap-3">
      <PageOrMail document={document.document} fileType={document.fileType ?? null} large={false} className="h-32 w-24 shrink-0 rounded-[4px]">
        <PageImage document={document.document} page={1} width={SMALL_PAGE_PX} label={`Seite 1 von ${document.name}`} className="w-24 shrink-0 rounded-[4px]" />
      </PageOrMail>
      <span className="min-w-0 text-small">
        <span className="block truncate font-medium">{document.name}</span>
      </span>
    </div>
  );
}
