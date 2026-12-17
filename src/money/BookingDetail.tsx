import { useEffect, useState } from "react";
import { type AccountRow, type BookingDetail as Detail, type BookingRow, type CategoryRow, type DocumentCard, commands } from "../bindings";
import { LastChange } from "../changes/LastChange";
import { MailMark } from "../documents/MailText";
import { Together } from "../joined/Together";
import { PageImage } from "../documents/PageImage";
import { StatementTable } from "../documents/StatementTable";
import { kindLabel } from "../documents/describe";
import { AssignTax } from "../taxes/AssignTax";
import { Button, Failure, SelectField } from "../ui";
import { type HandBookingStart, HandBooking, MoveTo } from "./HandDialogs";
import { cardLine, categoryOptions, FOLLOW_PARTY, formatIsoDay, partyYearLine, signedAmount } from "./describe";

// An opened booking of "Umsätze" (knowledge/decision-views.md, "What a booking shows when it is opened").

type DetailProps = {
  booking: number;
  /** Its row of the list, loaded anew after every change made there, such as its category: the detail loads anew with
   * it, so its "Warum?" names that change. */
  listed: BookingRow;
  categories: CategoryRow[];
  category: number | null;
  categoryByParty: boolean;
  onCategory: (value: string) => void;
  onCategoryForParty: (value: string) => void;
  onChanged: () => void;
  onOpenDocument: (document: number) => void;
  /** A booking by hand was removed: the list keeps its "Rückgängig", as the booking leaves it. */
  onRemoved: (change: number) => void;
  /** A failure of what the list did for this booking, such as choosing its category. */
  failure?: string | null;
};

const STATEMENT_PAGE_PX = 640;
const CARD_PAGE_PX = 160;

type Answer = Awaited<ReturnType<typeof commands.bookingDetail>>;

export function BookingDetail({ booking, listed, categories, category, categoryByParty, onCategory, onCategoryForParty, onChanged, onOpenDocument, onRemoved, failure: outside = null }: DetailProps) {
  const loaded = useBookingDetail(booking, listed);
  const { detail, failure } = loaded;
  if (!detail || detail.id !== booking) return failure ? <Failure text={failure} /> : <div className="h-32 rounded-control bg-field" aria-busy="true" />;
  const actions = detailActions(booking, loaded, onChanged, onRemoved);
  return (
    // The detail stands on its panel without a card of its own: a second box inside the panel doubled the padding and
    // showed as a box in a box in dark.
    <div className="flex flex-col gap-4 text-small">
      <DetailHead detail={detail} />
      <Failure text={failure ?? outside} />
      {detail.purpose ? <p className="whitespace-pre-wrap break-words text-fg">{detail.purpose}</p> : null}
      <CategoryLine detail={detail} categories={categories} category={category} categoryByParty={categoryByParty} onCategory={onCategory} onCategoryForParty={onCategoryForParty} />
      <DetailActions detail={detail} handAccounts={loaded.handAccounts} onChanged={() => void actions.reloadDetail()} />
      <LastChange key={detail.lastChange?.change ?? 0} last={detail.lastChange ?? null} onUndone={() => void actions.reloadDetail()} />
      <ByHand detail={detail} categories={categories} actions={actions} handChange={loaded.handChange} setHandChange={loaded.setHandChange} />
      <Documents detail={detail} actions={actions} onOpenDocument={onOpenDocument} />
      {detail.movement ? <Move detail={detail} movement={detail.movement} onUndo={(pair) => void actions.undoMove(pair)} /> : null}
      {detail.partyYear ? <PartyYear year={detail.partyYear} /> : null}
      <Together of={{ booking: detail.id }} onChanged={onChanged} />
      {detail.statement ? <Statement detail={detail} statement={detail.statement} onOpenDocument={onOpenDocument} /> : null}
    </div>
  );
}

/** What the owner does with the booking: each change shows the detail anew, or its failure where the owner acted. */
function detailActions(booking: number, loaded: ReturnType<typeof useBookingDetail>, onChanged: () => void, onRemoved: (change: number) => void) {
  const { setDetail, setFailure, handChange, setHandChange } = loaded;
  const settle = (result: Answer) => {
    if (result.status === "ok") {
      setFailure(null);
      setDetail(result.data);
      onChanged();
    } else setFailure(result.error.message);
  };
  const reloadDetail = async () => settle(await commands.bookingDetail(booking));
  const undoLink = async (link: number) => {
    const undone = await commands.undoLink(link);
    if (undone.status === "error") return setFailure(undone.error.message);
    await reloadDetail();
  };
  const undoMove = async (pair: number) => {
    const undone = await commands.undoMove(pair);
    if (undone.status === "error") return setFailure(undone.error.message);
    await reloadDetail();
  };
  const takeBack = async () => {
    if (!handChange) return;
    const undone = await commands.undoHandChange(handChange.id);
    if (undone.status === "error") return setFailure(undone.error.message);
    setHandChange(null);
    await reloadDetail();
  };
  const removeIt = async () => {
    const removed = await commands.removeHandBooking(booking);
    if (removed.status === "error") return setFailure(removed.error.message);
    onRemoved(removed.data);
  };
  const link = async (document: number) => settle(await commands.linkToBooking(booking, document));
  /** "Braucht keinen Beleg" and its undoing, for this booking or every booking of its party. */
  const needsNoDocument = async (needs: boolean) => settle(await commands.setNeedsNoDocument(booking, "booking", needs));
  const partyNeedsNoDocument = async (needs: boolean) => settle(await commands.setNeedsNoDocument(booking, "party", needs));
  return { settle, reloadDetail, undoLink, undoMove, takeBack, removeIt, link, needsNoDocument, partyNeedsNoDocument };
}
type Actions = ReturnType<typeof detailActions>;

/** The detail, the accounts without statements a booking of a statement can move money into, and the last change by hand. */
function useBookingDetail(booking: number, listed: BookingRow) {
  const [detail, setDetail] = useState<Detail | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [handChange, setHandChange] = useState<{ id: number; words: string } | null>(null);
  const [handAccounts, setHandAccounts] = useState<AccountRow[]>([]);
  useEffect(() => {
    // failure: without the list no "Umbuchung nach …" is offered, the booking itself stands.
    void commands.listAccounts().then((result) => setHandAccounts(result.status === "ok" ? result.data.filter((row) => row.byHand) : []));
  }, []);
  useEffect(() => {
    // The detail of a booking chosen before never stands under the one chosen now.
    let current = true;
    setFailure(null);
    void commands.bookingDetail(booking).then((result) => {
      if (!current) return;
      if (result.status === "ok") setDetail(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [booking, listed]);
  return { detail, setDetail, failure, setFailure, handChange, setHandChange, handAccounts };
}

function DetailHead({ detail }: { detail: Detail }) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-4">
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="text-body font-medium">{detail.party ?? detail.otherSide ?? detail.kind}</span>
        {detail.otherSide && detail.otherSide !== detail.party ? <span className="text-fg-muted">{detail.otherSide}</span> : null}
        <span className="text-fg-muted">
          {detail.kind} · {formatIsoDay(detail.day)}
          {detail.valueDay && detail.valueDay !== detail.day ? `, Wert ${formatIsoDay(detail.valueDay)}` : ""} · {detail.account}
        </span>
      </div>
      <span className="text-title font-semibold text-fg tabular-nums">{signedAmount(detail)}</span>
    </div>
  );
}

type CategoryProps = { detail: Detail; categories: CategoryRow[]; category: number | null; categoryByParty: boolean; onCategory: (value: string) => void; onCategoryForParty: (value: string) => void };

function CategoryLine({ detail, categories, category, categoryByParty, onCategory, onCategoryForParty }: CategoryProps) {
  return (
    <div className="flex flex-wrap items-end gap-2">
      <SelectField label={categoryByParty ? "Kategorie (von der Partei)" : "Kategorie"} value={category === null ? "" : String(category)} onChange={onCategory} options={[{ value: "", label: "Keine" }, ...(detail.party && !categoryByParty ? [{ value: FOLLOW_PARTY, label: "Wie der Partner" }] : []), ...categoryOptions(categories)]} />
      {detail.party && category !== null ? (
        <Button size="small" kind="plain" onClick={() => onCategoryForParty(String(category))}>
          Für alle von {detail.party}
        </Button>
      ) : null}
    </div>
  );
}

/**
 * The actions of the booking stand on a line of their own, the text of the first flush with the labels above. After
 * "Für die Steuer …" and "Umbuchung nach …" the detail loads anew, so its "Warum?" names the change.
 */
function DetailActions({ detail, handAccounts, onChanged }: { detail: Detail; handAccounts: AccountRow[]; onChanged: () => void }) {
  const [taxing, setTaxing] = useState(false);
  const [moving, setMoving] = useState(false);
  return (
    <div className="-mx-2 flex flex-wrap items-center gap-1">
      <Button size="small" kind="plain" onClick={() => setTaxing(true)}>
        Für die Steuer …
      </Button>
      <AssignTax
        open={taxing}
        booking={detail.id}
        onClose={() => {
          setTaxing(false);
          onChanged();
        }}
      />
      {/* A move whose other account the archive does not know can still be moved into an account by hand. */}
      {detail.offersMove && handAccounts.length > 0 ? (
        <>
          <Button size="small" kind="plain" onClick={() => setMoving(true)}>
            Umbuchung nach …
          </Button>
          {/* "Künftig immer" may have moved other bookings of the list too, so the list loads again. */}
          <MoveTo open={moving} booking={detail.id} accounts={handAccounts} onClose={() => setMoving(false)} onMoved={onChanged} />
        </>
      ) : null}
    </div>
  );
}

type ByHandProps = { detail: Detail; categories: CategoryRow[]; actions: Actions; handChange: { id: number; words: string } | null; setHandChange: (change: { id: number; words: string } | null) => void };

/** A booking by hand: its change, its removal and the "Rückgängig" of the last change. */
function ByHand({ detail, categories, actions, handChange, setHandChange }: ByHandProps) {
  const [editing, setEditing] = useState(false);
  const start: HandBookingStart = { id: detail.id, day: detail.day, cents: detail.cents, party: detail.otherSide ?? "", purpose: detail.purpose, category: detail.category ?? null };
  return (
    <>
      {detail.byHand ? (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-fg-muted">Von Hand gebucht, von dir</span>
          <Button size="small" onClick={() => setEditing(true)}>
            Ändern …
          </Button>
          <Button size="small" kind="plain" onClick={() => void actions.removeIt()}>
            Löschen
          </Button>
          <HandBooking
            open={editing}
            account={null}
            start={start}
            categories={categories}
            onClose={() => setEditing(false)}
            onSaved={(change) => {
              if (change !== null) setHandChange({ id: change, words: "Buchung geändert." });
              // failure: `settle` shows the failure where the owner acted.
              void commands.bookingDetail(detail.id).then(actions.settle);
            }}
          />
        </div>
      ) : null}
      {handChange ? (
        <div className="flex items-center gap-2">
          <span>{handChange.words}</span>
          <Button size="small" kind="plain" onClick={() => void actions.takeBack()}>
            Rückgängig
          </Button>
        </div>
      ) : null}
    </>
  );
}

function Documents({ detail, actions, onOpenDocument }: { detail: Detail; actions: Actions; onOpenDocument: (document: number) => void }) {
  return (
    <section className="flex flex-col gap-2" aria-label="Beleg">
      <h3 className="font-medium text-fg-muted">Beleg</h3>
      {detail.documents.length === 0 && detail.candidates.length === 0 ? (
        <p className="text-fg-muted">{detail.partyNeedsNoDocument ? `Kein Beleg nötig für ${detail.party ?? "die Partei"}` : detail.needsNoDocument ? "Kein Beleg nötig" : "Kein Beleg verknüpft"}</p>
      ) : null}
      {detail.spending && detail.documents.length === 0 ? (
        <div className="flex flex-wrap gap-1">
          {detail.partyNeedsNoDocument ? null : (
            <Button size="small" kind="plain" onClick={() => void actions.needsNoDocument(!detail.needsNoDocument)}>
              {detail.needsNoDocument ? "Braucht einen Beleg" : "Braucht keinen Beleg"}
            </Button>
          )}
          {detail.party ? (
            <Button size="small" kind="plain" onClick={() => void actions.partyNeedsNoDocument(!detail.partyNeedsNoDocument)}>
              {detail.partyNeedsNoDocument ? `${detail.party} braucht Belege` : `Kein Beleg nötig für ${detail.party}`}
            </Button>
          ) : null}
        </div>
      ) : null}
      {detail.documents.map((card) => {
        const link = card.link ?? null;
        return link === null ? null : (
          <Card key={link} card={card} onOpen={onOpenDocument}>
            <Button size="small" kind="plain" onClick={() => void actions.undoLink(link)}>
              Rückgängig
            </Button>
          </Card>
        );
      })}
      {detail.candidates.length > 0 ? <p className="text-fg-muted">Vielleicht gehört dazu:</p> : null}
      {detail.candidates.map((card) => (
        <Card key={card.document} card={card} onOpen={onOpenDocument}>
          <Button size="small" kind="secondary" onClick={() => void actions.link(card.document)}>
            Das ist der Beleg
          </Button>
        </Card>
      ))}
    </section>
  );
}

function Move({ detail, movement, onUndo }: { detail: Detail; movement: NonNullable<Detail["movement"]>; onUndo: (pair: number) => void }) {
  return (
    <section className="flex flex-col gap-1" aria-label="Umbuchung">
      <h3 className="font-medium text-fg-muted">Umbuchung</h3>
      <p>
        {movement.why}
        {movement.made ? " Die Gegenbuchung hat das Archiv angelegt." : ""}
      </p>
      {detail.counterpart ? (
        <p className="text-fg-muted tabular-nums">
          Gegenbuchung: {formatIsoDay(detail.counterpart.day)} auf {detail.counterpart.account}, {detail.counterpart.amount}
        </p>
      ) : null}
      <div>
        <Button size="small" kind="plain" onClick={() => onUndo(movement.pair)}>
          Keine Umbuchung
        </Button>
      </div>
    </section>
  );
}

function PartyYear({ year }: { year: NonNullable<Detail["partyYear"]> }) {
  return (
    <section className="flex flex-col gap-1" aria-label="Verlauf">
      <h3 className="font-medium text-fg-muted">{partyYearLine(year)}</h3>
      <ul className="flex flex-col">
        {year.latest.map((brief) => (
          <li key={brief.id} className="flex justify-between gap-3 tabular-nums">
            <span className="text-fg-muted">
              {formatIsoDay(brief.day)} · {brief.account}
            </span>
            <span className="text-fg tabular-nums">{signedAmount(brief)}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The statement the booking was read from, as a reference that opens on demand. */
function Statement({ detail, statement, onOpenDocument }: { detail: Detail; statement: NonNullable<Detail["statement"]>; onOpenDocument: (document: number) => void }) {
  const [pageShown, setPageShown] = useState(false);
  const csv = statement.fileType === "csv";
  return (
    <section className="flex flex-col gap-2" aria-label="Kontoauszug">
      <div className="flex flex-wrap items-center justify-between gap-2 text-fg-muted">
        <span>
          Aus {statement.name}
          {statement.page && !csv ? `, Seite ${statement.page}` : ""}
        </span>
        <span className="-mx-2 flex gap-1">
          <Button size="small" kind="plain" onClick={() => setPageShown(!pageShown)}>
            {csv ? (pageShown ? "Auszug ausblenden" : "Auszug zeigen") : pageShown ? "Seite ausblenden" : "Seite zeigen"}
          </Button>
          <Button size="small" kind="plain" onClick={() => onOpenDocument(statement.document)}>
            In Dokumente öffnen
          </Button>
        </span>
      </div>
      {pageShown ? (
        csv ? (
          // A CSV export has no page: its table, this booking's row marked.
          <div className="flex max-h-96 rounded-control bg-surface pt-3 shadow-panel">
            <StatementTable document={statement.document} marked={detail.id} />
          </div>
        ) : (
          <PageImage document={statement.document} page={statement.page ?? 1} width={STATEMENT_PAGE_PX} label="Seite des Kontoauszugs" className="max-w-md rounded-control" />
        )
      ) : null}
    </section>
  );
}

function Card({ card, onOpen, children }: { card: DocumentCard; onOpen: (document: number) => void; children: React.ReactNode }) {
  return (
    <div className="flex items-center gap-3 rounded-control bg-surface p-2 shadow-panel">
      <button type="button" className="shrink-0" onClick={() => onOpen(card.document)} aria-label={`${card.name} öffnen`}>
        {card.fileType === "mail" ? (
          <MailMark className="h-14 w-11 rounded-[3px]" />
        ) : (
          <PageImage document={card.document} width={CARD_PAGE_PX} label={`Erste Seite von ${card.name}`} className="h-14 w-11 rounded-[3px]" />
        )}
      </button>
      <button type="button" className="flex min-w-0 flex-1 flex-col text-left" onClick={() => onOpen(card.document)}>
        <span className="truncate text-body">{card.sender ?? card.name}</span>
        <span className="truncate text-fg-muted">{cardLine(kindLabel(card.kind), card.number, card.day, card.amount)}</span>
        {card.why ? <span className="truncate text-fg-muted">Warum? {card.why}</span> : null}
      </button>
      <span className="shrink-0">{children}</span>
    </div>
  );
}
