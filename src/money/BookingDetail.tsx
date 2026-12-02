import { useEffect, useState } from "react";
import { type AccountRow, type BookingDetail as Detail, type CategoryRow, type DocumentCard, commands } from "../bindings";
import { MailMark } from "../documents/MailText";
import { Together } from "../joined/Together";
import { PageImage } from "../documents/PageImage";
import { StatementTable } from "../documents/StatementTable";
import { kindLabel } from "../documents/describe";
import { AssignTax } from "../taxes/Taxes";
import { Button, Failure, SelectField } from "../ui";
import { HandBooking, MoveTo } from "./HandDialogs";
import { cardLine, formatIsoDay, partyYearLine } from "./describe";

// An opened booking of "Umsätze" (#26, the owner's word of 2026-11-26): the booking itself, the
// document that paid it as a card, the party over the year, the other half of a move, and the
// statement only as a reference that opens on demand.
export function BookingDetail({
  booking,
  categories,
  category,
  categoryByParty,
  onCategory,
  onChanged,
  onOpenDocument,
  onRemoved,
  failure: outside = null,
}: {
  booking: number;
  categories: CategoryRow[];
  category: number | null;
  categoryByParty: boolean;
  onCategory: (value: string, forParty: boolean) => void;
  onChanged: () => void;
  onOpenDocument: (document: number) => void;
  /** A booking by hand was removed (#130): the list keeps its "Rückgängig", as the booking leaves it. */
  onRemoved: (change: number) => void;
  /** A failure of what the list did for this booking, such as choosing its category (#59). */
  failure?: string | null;
}) {
  const [detail, setDetail] = useState<Detail | null>(null);
  const [page, setPage] = useState(false);
  const [taxing, setTaxing] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  // A booking by hand (#68): its change, its removal and the "Rückgängig" of the last one; the accounts without
  // statements a booking of a statement can move money into.
  const [editing, setEditing] = useState(false);
  const [lastChange, setLastChange] = useState<{ id: number; words: string } | null>(null);
  const [handAccounts, setHandAccounts] = useState<AccountRow[]>([]);
  const [moving, setMoving] = useState(false);
  useEffect(() => {
    // failure: without the list no "Umbuchung nach …" is offered, the booking itself stands.
    void commands.listAccounts().then((result) => setHandAccounts(result.status === "ok" ? result.data.filter((row) => row.byHand) : []));
  }, []);

  useEffect(() => {
    // The detail of a booking chosen before never stands under the one chosen now (#59).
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
  }, [booking]);

  if (!detail || detail.id !== booking) return failure ? <Failure text={failure} /> : <div className="h-32 rounded-control bg-field" aria-busy="true" />;

  const reload = (next: Detail) => {
    setDetail(next);
    onChanged();
  };
  /** Shows the new detail, or the failure where the owner acted. */
  const settle = (result: Awaited<ReturnType<typeof commands.bookingDetail>>) => {
    if (result.status === "ok") {
      setFailure(null);
      reload(result.data);
    } else setFailure(result.error.message);
  };
  const undoLink = async (link: number) => {
    const undone = await commands.undoLink(link);
    if (undone.status === "error") {
      setFailure(undone.error.message);
      return;
    }
    settle(await commands.bookingDetail(booking));
  };
  const link = async (document: number) => settle(await commands.linkToBooking(booking, document));
  /** "Braucht keinen Beleg" (#63), for this booking or every booking of its party, and its undoing. */
  const needsNone = async (party: boolean, needs: boolean) => settle(await commands.setNeedsNoDocument(booking, party, needs));
  const spending = !detail.incoming && !detail.movement;
  const handStart = { id: detail.id, day: detail.day, cents: detail.cents, party: detail.otherSide ?? "", purpose: detail.purpose, category: detail.category ?? null };
  const removeIt = async () => {
    const removed = await commands.removeHandBooking(booking);
    if (removed.status === "error") {
      setFailure(removed.error.message);
      return;
    }
    onRemoved(removed.data);
  };
  const takeBack = async () => {
    if (!lastChange) return;
    const undone = await commands.undoHandChange(lastChange.id);
    if (undone.status === "error") {
      setFailure(undone.error.message);
      return;
    }
    setLastChange(null);
    settle(await commands.bookingDetail(booking));
  };
  const afterMove = async () => settle(await commands.bookingDetail(booking));
  const undoMove = async (pair: number) => {
    const undone = await commands.undoMove(pair);
    if (undone.status === "error") {
      setFailure(undone.error.message);
      return;
    }
    settle(await commands.bookingDetail(booking));
  };

  return (
    // The detail stands on its panel without a card of its own (#107): a second box inside the panel doubled the
    // padding and showed as a box in a box in dark.
    <div className="flex flex-col gap-4 text-small">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-0.5">
          <span className="text-body font-medium">{detail.party ?? detail.otherSide ?? detail.kind}</span>
          {detail.otherSide && detail.otherSide !== detail.party ? <span className="text-fg-muted">{detail.otherSide}</span> : null}
          <span className="text-fg-muted">
            {detail.kind} · {formatIsoDay(detail.day)}
            {detail.valueDay && detail.valueDay !== detail.day ? `, Wert ${formatIsoDay(detail.valueDay)}` : ""} · {detail.account}
          </span>
        </div>
        <span className="text-title font-semibold text-fg tabular-nums">
          {detail.incoming ? "+" : ""}
          {detail.amount}
        </span>
      </div>

      <Failure text={failure ?? outside} />
      {detail.purpose ? <p className="whitespace-pre-wrap break-words text-fg">{detail.purpose}</p> : null}

      <div className="flex flex-wrap items-end gap-2">
        <SelectField
          label={categoryByParty ? "Kategorie (von der Partei)" : "Kategorie"}
          value={category === null ? "" : String(category)}
          onChange={(value) => onCategory(value, false)}
          options={[{ value: "", label: "Keine" }, ...categories.map((row) => ({ value: String(row.id), label: row.name }))]}
        />
        {detail.party && category !== null ? (
          <Button size="small" kind="plain" onClick={() => onCategory(String(category), true)}>
            Für alle von {detail.party}
          </Button>
        ) : null}
      </div>
      {/* The actions of the booking stand on a line of their own, the text of the first flush with the labels above. */}
      <div className="-mx-2 flex flex-wrap items-center gap-1">
        <Button size="small" kind="plain" onClick={() => setTaxing(true)}>
          Für die Steuer …
        </Button>
        <AssignTax open={taxing} booking={detail.id} onClose={() => setTaxing(false)} />
        {/* A move whose other account the archive does not know (#171) can still be moved into an account by hand. */}
        {detail.statement && (!detail.movement || detail.movement.other === null) && handAccounts.length > 0 ? (
          <>
            <Button size="small" kind="plain" onClick={() => setMoving(true)}>
              Umbuchung nach …
            </Button>
            {/* "Künftig immer" may have moved other bookings of the list too (#160), so the list loads again. */}
            <MoveTo
              open={moving}
              booking={booking}
              accounts={handAccounts}
              onClose={() => setMoving(false)}
              onMoved={() => void afterMove()}
            />
          </>
        ) : null}
      </div>

      {detail.byHand ? (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-fg-muted">Von Hand gebucht, von dir</span>
          <Button size="small" onClick={() => setEditing(true)}>
            Ändern …
          </Button>
          <Button size="small" kind="plain" onClick={() => void removeIt()}>
            Löschen
          </Button>
          <HandBooking
            open={editing}
            account={null}
            start={handStart}
            categories={categories}
            onClose={() => setEditing(false)}
            onSaved={(change) => {
              if (change !== null) setLastChange({ id: change, words: "Buchung geändert." });
              // failure: `settle` shows the failure where the owner acted.
              void commands.bookingDetail(booking).then(settle);
            }}
          />
        </div>
      ) : null}
      {lastChange ? (
        <div className="flex items-center gap-2">
          <span>{lastChange.words}</span>
          <Button size="small" kind="plain" onClick={() => void takeBack()}>
            Rückgängig
          </Button>
        </div>
      ) : null}

      <section className="flex flex-col gap-2" aria-label="Beleg">
        <h3 className="font-medium text-fg-muted">Beleg</h3>
        {detail.documents.length === 0 && detail.candidates.length === 0 ? (
          <p className="text-fg-muted">{detail.partyNeedsNoDocument ? `Kein Beleg nötig für ${detail.party ?? "die Partei"}` : detail.needsNoDocument ? "Kein Beleg nötig" : "Kein Beleg verknüpft"}</p>
        ) : null}
        {spending && detail.documents.length === 0 ? (
          <div className="flex flex-wrap gap-1">
            {detail.partyNeedsNoDocument ? null : (
              <Button size="small" kind="plain" onClick={() => void needsNone(false, !detail.needsNoDocument)}>
                {detail.needsNoDocument ? "Braucht einen Beleg" : "Braucht keinen Beleg"}
              </Button>
            )}
            {detail.party ? (
              <Button size="small" kind="plain" onClick={() => void needsNone(true, !detail.partyNeedsNoDocument)}>
                {detail.partyNeedsNoDocument ? `${detail.party} braucht Belege` : `Kein Beleg nötig für ${detail.party}`}
              </Button>
            ) : null}
          </div>
        ) : null}
        {detail.documents.map((card) => (
          <Card key={card.link} card={card} onOpen={onOpenDocument}>
            <Button size="small" kind="plain" onClick={() => void undoLink(card.link)}>
              Rückgängig
            </Button>
          </Card>
        ))}
        {detail.candidates.length > 0 ? <p className="text-fg-muted">Vielleicht gehört dazu:</p> : null}
        {detail.candidates.map((card) => (
          <Card key={card.document} card={card} onOpen={onOpenDocument}>
            <Button size="small" kind="secondary" onClick={() => void link(card.document)}>
              Das ist der Beleg
            </Button>
          </Card>
        ))}
      </section>

      {detail.movement ? (
        <section className="flex flex-col gap-1" aria-label="Umbuchung">
          <h3 className="font-medium text-fg-muted">Umbuchung</h3>
          <p>
            {detail.movement.why}
            {detail.movement.made ? " Die Gegenbuchung hat das Archiv angelegt." : ""}
          </p>
          {detail.counterpart ? (
            <p className="text-fg-muted tabular-nums">
              Gegenbuchung: {formatIsoDay(detail.counterpart.day)} auf {detail.counterpart.account}, {detail.counterpart.amount}
            </p>
          ) : null}
          <div>
            <Button size="small" kind="plain" onClick={() => void undoMove(detail.movement?.pair ?? 0)}>
              Keine Umbuchung
            </Button>
          </div>
        </section>
      ) : null}

      {detail.partyYear ? (
        <section className="flex flex-col gap-1" aria-label="Verlauf">
          <h3 className="font-medium text-fg-muted">{partyYearLine(detail.partyYear)}</h3>
          <ul className="flex flex-col">
            {detail.partyYear.latest.map((brief) => (
              <li key={brief.id} className="flex justify-between gap-3 tabular-nums">
                <span className="text-fg-muted">
                  {formatIsoDay(brief.day)} · {brief.account}
                </span>
                <span className="text-fg tabular-nums">
                  {brief.incoming ? "+" : ""}
                  {brief.amount}
                </span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}

      <Together of={{ booking: detail.id }} onChanged={onChanged} />

      {detail.statement ? (
        <section className="flex flex-col gap-2" aria-label="Kontoauszug">
          <div className="flex flex-wrap items-center justify-between gap-2 text-fg-muted">
            <span>
              Aus {detail.statement.name}
              {detail.statement.page && detail.statement.fileType !== "csv" ? `, Seite ${detail.statement.page}` : ""}
            </span>
            <span className="-mx-2 flex gap-1">
              <Button size="small" kind="plain" onClick={() => setPage(!page)}>
                {detail.statement.fileType === "csv" ? (page ? "Auszug ausblenden" : "Auszug zeigen") : page ? "Seite ausblenden" : "Seite zeigen"}
              </Button>
              <Button size="small" kind="plain" onClick={() => onOpenDocument(detail.statement?.document ?? 0)}>
                In Dokumente öffnen
              </Button>
            </span>
          </div>
          {page ? (
            detail.statement.fileType === "csv" ? (
              // A CSV export has no page: its table, this booking's row marked (#102).
              <div className="flex max-h-96 rounded-control bg-surface pt-3 shadow-panel">
                <StatementTable document={detail.statement.document} marked={detail.id} />
              </div>
            ) : (
              <PageImage document={detail.statement.document} page={detail.statement.page ?? 1} width={640} label="Seite des Kontoauszugs" className="max-w-md rounded-control" />
            )
          ) : null}
        </section>
      ) : null}
    </div>
  );
}

function Card({ card, onOpen, children }: { card: DocumentCard; onOpen: (document: number) => void; children: React.ReactNode }) {
  return (
    <div className="flex items-center gap-3 rounded-control bg-surface p-2 shadow-panel">
      <button type="button" className="shrink-0" onClick={() => onOpen(card.document)} aria-label={`${card.name} öffnen`}>
        {card.fileType === "mail" ? (
          <MailMark className="h-14 w-11 rounded-[3px]" />
        ) : (
          <PageImage document={card.document} width={160} label={`Erste Seite von ${card.name}`} className="h-14 w-11 rounded-[3px]" />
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
