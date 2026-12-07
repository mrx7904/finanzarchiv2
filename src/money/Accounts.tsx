import { useCallback, useEffect, useState } from "react";
import { type AccountMonthsRow, type AccountRow, type PairRow, type StatementRow, commands } from "../bindings";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import type { BookingJump } from "../navigation";
import { BarActions, Button, EmptyState, Failure, LoadingRows, atLeast, cn, useViewStep, type Step } from "../ui";
import { MONTH_NAMES, accountState, amountText, formatIsoDay } from "./describe";
import { CreateAccount, DepotValue, RemoveAccount } from "./HandDialogs";
import { AccountKind } from "./KindDialog";
import { monthsFor, tableRows } from "./konten";
import { recurringSums } from "./recurrence";
import { useBox } from "./useBox";

// "Konten" in four steps (knowledge/decision-views.md, "Konten in four steps"): do the accounts agree with the bank, and
// are their statements complete. Every column reaches the lower edge, and the smallest step is the sharpest.

/** Each one of five; "none" is before the account began or the running month. */
const STATE_WORDS: Record<string, string> = { agrees: "stimmt", differs: "weicht ab", missing: "fehlt", without: "ohne Auszüge", none: "" };
/**
 * The line between two rows, drawn inside the row's own padding: a row that is chosen or under the pointer shows its tint
 * with room around its text, while its text and the line stay flush with the heading of the panel.
 */
const HAIRLINE = "relative before:absolute before:inset-x-2 before:top-0 before:h-px before:bg-line";
const TABLE_COLUMNS = "grid-cols-[minmax(0,1.4fr)_3.5rem_repeat(3,minmax(0,1fr))_6rem]";
/** What a row of an account keeps beside its fields: its name, its state and its balance. */
const BESIDE_FIELDS_PX = { wide: 420, narrow: 300 };
const TABLE_HEAD_PX = 32;

type AccountsProps = { onOpen: (account: AccountRow | null) => void; onBookings: (account: { id: number; name: string } | null, filter: BookingJump) => void; onRecurring?: () => void; onOpenDocument: (document: number) => void; onReview: () => void };

export function Accounts(props: AccountsProps) {
  const step = useViewStep();
  const wide = atLeast(step, "M");
  const [rowsBox, rowsSize] = useBox();
  const [tableBox, tableSize] = useBox();
  const count = monthsFor(step, Math.max(0, rowsSize.width - (wide ? BESIDE_FIELDS_PX.wide : BESIDE_FIELDS_PX.narrow)));
  const state = useAccounts(count, step);
  const { accounts, setCreating } = state;
  const [queued, setQueued] = useState<string | null>(null);
  /** What was queued, or why not, stands where it was asked: beside the sum, or under the empty state (rule 19 of knowledge/decision-views.md). */
  const importStatements = async () => {
    const result = await commands.importFiles();
    setQueued(result.status === "ok" ? `${result.data.files} im Eingang` : result.error.message);
  };
  const bar = <AccountsBar state={state} onImport={() => void importStatements()} onAll={() => props.onOpen(null)} />;
  if (accounts !== null && accounts.length === 0) return noAccounts(bar, queued, () => void importStatements(), () => setCreating(true));

  const chosenAccount = accounts?.find((account) => account.id === state.chosen) ?? null;
  const differing = state.statements.find((statement) => statement.difference !== null) ?? null;
  const blocks = { state, step, wide, chosenAccount, props };
  const accountRows = <AccountRows {...blocks} rowsBox={rowsBox} queued={queued} />;
  const statementTable = <StatementsBlock {...blocks} tableBox={tableBox} tableHeight={tableSize.height} />;
  const missingList = wide && <MissingBlock months={state.months} onImport={() => void importStatements()} onReview={props.onReview} />;
  const why = atLeast(step, "L") && differing && <WhyBlock statement={differing} onOpenDocument={props.onOpenDocument} />;
  const moves = atLeast(step, "L") && <MovesBlock pairs={state.pairs} year={state.year} onBookings={props.onBookings} />;
  return (
    <>
      {bar}
      <div data-steps className={cn("grid min-h-0 flex-1 gap-4 px-6 pt-4 pb-6", step === "XL" ? "grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)_minmax(0,0.8fr)_minmax(0,0.8fr)]" : wide ? "grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)]" : "grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]")}>
        {/* Every column reaches the lower edge: the check of the views measures each `data-column`. */}
        {step === "XL" ? (
          <>
            <div data-column className="grid min-h-0">{accountRows}</div>
            <div data-column className="grid min-h-0">{statementTable}</div>
            <div data-column className="grid min-h-0 grid-rows-[auto_minmax(0,1fr)] gap-4">
              {why || <span />}
              {missingList}
            </div>
            <div data-column className="grid min-h-0">{moves}</div>
          </>
        ) : (
          <>
            <div data-column className={cn("grid min-h-0 gap-4", wide ? "grid-rows-[minmax(0,1.3fr)_minmax(0,1fr)]" : "grid-rows-1")}>
              {accountRows}
              {missingList}
            </div>
            <div data-column className={cn("grid min-h-0 gap-4", atLeast(step, "L") ? (why ? "grid-rows-[minmax(0,1fr)_auto_minmax(0,0.7fr)]" : "grid-rows-[minmax(0,1fr)_minmax(0,0.7fr)]") : "grid-rows-1")}>
              {statementTable}
              {why}
              {moves}
            </div>
          </>
        )}
      </div>
    </>
  );
}

/** The accounts, their months, the statements of the chosen one and the moves of the year, loaded in this order. */
function useAccounts(count: number, step: Step) {
  const list = useAccountList();
  const parts = useAccountParts(count, list.chosen, list.version, step);
  return { ...list, ...parts, failure: list.failure ?? parts.partFailure, listFailure: list.failure };
}

function useAccountList() {
  const [recurring, setRecurring] = useState<{ count: number; month: number } | null>(null);
  const [accounts, setAccounts] = useState<AccountRow[] | null>(null);
  const [chosen, setChosen] = useState<number | null>(null);
  const [total, setTotal] = useState<{ text: string; day: string } | null>(null);
  const [creating, setCreating] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [version, setVersion] = useState(0);
  const reload = useCallback(async () => {
    setVersion((before) => before + 1);
    const [listed, balances, recurringRows] = await Promise.all([commands.listAccounts(), commands.balancesByMonth(), commands.listRecurring()]);
    if (listed.status === "ok") {
      setAccounts(listed.data);
      setChosen((before) => before ?? listed.data[0]?.id ?? null);
    }
    if (balances.status === "ok") {
      const last = balances.data.total.at(-1);
      setTotal(last ? { text: last.text, day: last.day } : null);
    }
    if (recurringRows.status === "ok") {
      const sums = recurringSums(recurringRows.data);
      setRecurring({ count: sums.running, month: sums.month });
    }
    setFailure(listed.status === "error" ? listed.error.message : balances.status === "error" ? balances.error.message : recurringRows.status === "error" ? recurringRows.error.message : null);
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);
  useIntakeChanged(() => void reload());
  return { recurring, accounts, chosen, setChosen, total, creating, setCreating, failure, reload, version };
}

/** The months and the statements fail apart from the list, each cleared by its own answer, and load again with it. */
function useAccountParts(count: number, chosen: number | null, version: number, step: Step) {
  const [months, setMonths] = useState<AccountMonthsRow[]>([]);
  const [statements, setStatements] = useState<StatementRow[]>([]);
  const [pairs, setPairs] = useState<PairRow[]>([]);
  const [monthsFailure, setMonthsFailure] = useState<string | null>(null);
  const [statementsFailure, setStatementsFailure] = useState<string | null>(null);
  useEffect(() => {
    if (count <= 0) return;
    let current = true;
    void commands.accountMonths(count).then((result) => {
      if (!current) return;
      if (result.status === "ok") {
        setMonths(result.data);
        setMonthsFailure(null);
      } else setMonthsFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [count, version]);
  useEffect(() => {
    if (chosen === null) return;
    let current = true;
    void commands.accountStatements(chosen).then((result) => {
      if (!current) return;
      if (result.status === "ok") {
        setStatements(result.data);
        setStatementsFailure(null);
      } else setStatementsFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [chosen, version]);
  const year = new Date().getFullYear();
  useEffect(() => {
    if (!atLeast(step, "L")) return;
    // failure: "Zwischen den eigenen Konten" says it has no moves, the rest of the view stands.
    void commands.accountPairs(year).then((result) => setPairs(result.status === "ok" ? result.data : []));
  }, [step, year]);
  return { months, statements, pairs, year, partFailure: monthsFailure ?? statementsFailure };
}
type AccountsState = ReturnType<typeof useAccounts>;

function monthWords(month: string): string {
  return `${MONTH_NAMES[Number(month.slice(5, 7)) - 1] ?? ""} ${month.slice(0, 4)}`;
}

function AccountsBar({ state, onImport, onAll }: { state: AccountsState; onImport: () => void; onAll: () => void }) {
  return (
    <BarActions>
      <Button onClick={onImport}>Kontoauszug importieren …</Button>
      <Button kind="plain" onClick={() => state.setCreating(true)}>
        Konto anlegen …
      </Button>
      <CreateAccount
        open={state.creating}
        onClose={() => state.setCreating(false)}
        onCreated={(account) => {
          state.setChosen(account);
          void state.reload();
        }}
      />
      <Button kind="primary" disabled={!state.accounts || state.accounts.length === 0} onClick={onAll}>
        Alle Umsätze
      </Button>
    </BarActions>
  );
}

/** Called as a function, so the element beside the bar stays the one React keeps when the first account comes. */
function noAccounts(bar: React.ReactNode, queued: string | null, onImport: () => void, onCreate: () => void) {
  return (
    <>
      {bar}
      <div className="flex flex-1 flex-col items-center justify-center gap-2">
        <EmptyState
          icon="card"
          title="Noch keine Konten"
          hint="Ein Konto entsteht mit seinem ersten Kontoauszug, Bargeld über „Konto anlegen …“."
          actions={
            <>
              <Button onClick={onImport}>Kontoauszug importieren …</Button>
              <Button kind="plain" onClick={onCreate}>
                Konto anlegen …
              </Button>
            </>
          }
        />
        {queued && (
          <p role="status" className="text-small text-fg-muted">
            {queued}
          </p>
        )}
      </div>
    </>
  );
}

type BlockProps = { state: AccountsState; step: Step; wide: boolean; chosenAccount: AccountRow | null; props: AccountsProps };

function AccountRows({ state, wide, props, rowsBox, queued }: BlockProps & { rowsBox: (element: HTMLElement | null) => void; queued: string | null }) {
  const { accounts, months, total, failure, listFailure, recurring } = state;
  const agreeing = accounts?.filter((account) => accountState(account).label === "stimmt").length ?? 0;
  return (
    <section data-block="accounts" aria-label="Konten" className="flex min-h-0 flex-col gap-3 rounded-panel bg-surface p-4 shadow-panel">
      <div className="flex items-baseline justify-between gap-3">
        <div className="flex flex-col">
          <span className="text-small text-fg-muted">Alle Konten{total ? ` · ${formatIsoDay(total.day)}` : ""}</span>
          {/* While the sum loads its place stays, so the rows below do not jump when it comes. */}
          <span className="min-h-[37.5px] text-[30px] leading-tight font-semibold tracking-tight tabular-nums">{total?.text}</span>
        </div>
        <span className="text-small text-fg-muted">
          {accounts ? `${agreeing} von ${accounts.length} ${accounts.length === 1 ? "stimmt" : "stimmen"} mit der Bank` : ""}
          {queued ? ` · ${queued}` : ""}
        </span>
      </div>
      {failure && (
        <div className="flex items-center gap-3">
          <Failure text={failure} />
          <Button size="small" onClick={() => void state.reload()}>
            Erneut versuchen
          </Button>
        </div>
      )}
      <div ref={rowsBox} className="-mx-2 flex min-h-0 flex-1 flex-col overflow-y-auto">
        {accounts === null && <LoadingRows loading={listFailure === null} density="dense" rows={4} label="Konten werden geladen" />}
        {(accounts ?? []).map((account) => (
          <AccountRowOf key={account.id} account={account} row={months.find((one) => one.id === account.id)} chosen={state.chosen === account.id} wide={wide} onChoose={() => state.setChosen(account.id)} props={props} />
        ))}
      </div>
      {accounts !== null && accounts.length > 0 && <Legend />}
      {props.onRecurring && recurring && recurring.count > 0 && accounts !== null && accounts.length > 0 && (
        <button type="button" onClick={props.onRecurring} className="relative -mx-2 flex h-10 shrink-0 items-center justify-between rounded-row px-2 text-left transition-quick before:absolute before:inset-x-2 before:top-0 before:h-px before:bg-line hover:bg-hover">
          <span>Wiederkehrend · {recurring.count} laufend</span>
          <span className="text-fg-muted tabular-nums">{amountText(recurring.month, false)} im Monat</span>
        </button>
      )}
    </section>
  );
}

type RowProps = { account: AccountRow; row: AccountMonthsRow | undefined; chosen: boolean; wide: boolean; onChoose: () => void; props: AccountsProps };

/** The whole row chooses its account; its fields lead to their statements and its balance to its bookings. */
function AccountRowOf({ account, row, chosen, wide, onChoose, props }: RowProps) {
  const shown = row?.months ?? [];
  const missing = shown.filter((month) => month.state === "missing").length;
  const differs = shown.filter((month) => month.state === "differs").length;
  const state = accountState(account);
  const sentence = `${account.name}: ${account.balance ?? "ohne Startsaldo"}, ${state.label}${missing ? `, ${missing} ${missing === 1 ? "Monat fehlt" : "Monate fehlen"}` : ""}${differs ? `, ${differs} ${differs === 1 ? "Monat weicht ab" : "Monate weichen ab"}` : ""}`;
  return (
    <div
      data-account
      data-chosen={chosen || undefined}
      aria-label={sentence}
      onClick={onChoose}
      className={cn(
        "grid min-h-12 shrink-0 items-center gap-3 rounded-row px-2 py-1.5 transition-quick first:before:hidden data-chosen:before:hidden [[data-chosen]+&]:before:hidden",
        HAIRLINE,
        wide ? "grid-cols-[minmax(0,11rem)_6.5rem_minmax(0,1fr)_7.5rem]" : "grid-cols-[minmax(0,8rem)_minmax(0,1fr)_6.5rem]",
        chosen ? "bg-selected" : "hover:bg-hover",
      )}
    >
      <button type="button" title={account.name} onClick={onChoose} className="flex min-w-0 items-center gap-2 text-left">
        {/* At S one state: a dot where it agrees, the words only where it does not. */}
        {state.label === "stimmt" ? <span aria-hidden className="size-2 shrink-0 rounded-full bg-ok" /> : null}
        <span className="truncate font-medium">{account.name}</span>
        {state.label !== "stimmt" && !wide && <span className="shrink-0 text-small text-warn">{state.label}</span>}
      </button>
      {wide && (
        <span className="flex flex-col text-small text-fg-muted">
          <span className={state.label === "stimmt" ? "text-fg-muted" : "text-warn"}>{state.label}</span>
          <span>{row?.rhythm ?? "ohne Auszüge"}</span>
        </span>
      )}
      <MonthFields row={row} onMonth={(document) => props.onOpenDocument(document)} />
      <button type="button" onClick={() => props.onOpen(account)} className="text-right font-medium tabular-nums transition-quick hover:underline">
        {account.balance ?? "ohne Startsaldo"}
      </button>
    </div>
  );
}

function StatementsBlock({ state, wide, chosenAccount, props, tableBox, tableHeight }: BlockProps & { tableBox: (element: HTMLElement | null) => void; tableHeight: number }) {
  const { accounts, statements } = state;
  const tableFit = tableRows(Math.max(0, tableHeight - TABLE_HEAD_PX), statements.length);
  const chosenMonths = state.months.find((account) => account.id === state.chosen);
  const open = (statement: StatementRow) => (statement.difference ? props.onReview() : chosenAccount && props.onBookings({ id: chosenAccount.id, name: chosenAccount.name }, { from: statement.from, to: statement.to, label: `Auszug ${formatIsoDay(statement.from)} bis ${formatIsoDay(statement.to)}` }));
  return (
    // A title that truncates still counts whole in the least width of its row: without `min-w-0` the panel would take that
    // width and run out of its column.
    <section data-block="statements" aria-label={`Auszüge ${chosenAccount?.name ?? ""}`} className="flex min-h-0 min-w-0 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel">
      {/* Nothing is named while the accounts load or failed: the panel beside says why. */}
      {(chosenAccount || (accounts !== null && accounts.length > 0)) && <ChosenHead state={state} chosenAccount={chosenAccount} />}
      {chosenAccount?.depot && <Depot account={chosenAccount} depot={chosenAccount.depot} onSaved={() => void state.reload()} />}
      <div ref={tableBox} className="-mx-2 min-h-0 flex-1 overflow-y-auto">
        {wide && (
          <div className={cn("grid h-8", TABLE_COLUMNS, "items-center gap-2 px-2 text-small text-fg-muted")}>
            <span>Zeitraum</span>
            <span className="text-right">Buch.</span>
            <span className="text-right">Anfang</span>
            <span className="text-right">Bank</span>
            <span className="text-right">Ende</span>
            <span className="text-right">gegen Bank</span>
          </div>
        )}
        {statements.slice(0, Math.max(tableFit.count, statements.length)).map((statement) => (
          <button key={statement.statement} type="button" onClick={() => open(statement)} style={{ height: tableFit.height }} className={cn("grid w-full items-center gap-2 rounded-row px-2 text-left text-small tabular-nums transition-quick hover:bg-hover", HAIRLINE, wide ? TABLE_COLUMNS : "grid-cols-[minmax(0,1fr)_auto_4.5rem]")}>
            <span className="truncate" title={`${formatIsoDay(statement.from)} bis ${formatIsoDay(statement.to)}`}>
              {wide ? `${formatIsoDay(statement.from)} bis ${formatIsoDay(statement.to)}` : monthWords(statement.to.slice(0, 7))}
            </span>
            {wide && <span className="text-right text-fg-muted">{statement.count}</span>}
            {wide && <span className="text-right text-fg-muted">{statement.opening}</span>}
            {wide && <span className="text-right">{statement.bank}</span>}
            <span className="text-right">{statement.computed}</span>
            <span className="flex justify-end">{statement.difference ? <span className="text-warn">{statement.difference}</span> : <span aria-label="stimmt" className="size-2 rounded-full bg-ok" />}</span>
          </button>
        ))}
        {wide && chosenMonths && chosenMonths.months.filter((month) => month.state === "missing").map((month) => (
          <div key={month.month} className={cn("flex h-8 items-center justify-between px-2 text-small text-danger", HAIRLINE)}>
            <span>{monthWords(month.month)}</span>
            <span>Auszug fehlt</span>
          </div>
        ))}
      </div>
    </section>
  );
}

/** The name of the chosen account with what it is and, for one the owner made, its removal. */
function ChosenHead({ state, chosenAccount }: { state: AccountsState; chosenAccount: AccountRow | null }) {
  const [removing, setRemoving] = useState(false);
  const [kindOpen, setKindOpen] = useState(false);
  return (
    <>
      <div className="flex items-center justify-between gap-2">
        <span className="truncate font-semibold">{chosenAccount ? (chosenAccount.byHand ? `${chosenAccount.name}, ohne Kontoauszug` : `${chosenAccount.name}, Auszug für Auszug`) : "Kein Konto gewählt"}</span>
        <span className="flex shrink-0 items-center gap-1">
          {chosenAccount && (
            <Button size="small" kind="plain" onClick={() => setKindOpen(true)}>
              Kontoart …
            </Button>
          )}
          {/* An account the owner made goes the way it came; one with statements goes only with them. */}
          {chosenAccount?.byHand && (
            <Button size="small" kind="plain" icon="trash" onClick={() => setRemoving(true)}>
              Konto entfernen …
            </Button>
          )}
        </span>
      </div>
      {chosenAccount && <AccountKind open={kindOpen} account={chosenAccount} onClose={() => setKindOpen(false)} onSaved={() => void state.reload()} />}
      {chosenAccount?.byHand && (
        <RemoveAccount
          open={removing}
          account={chosenAccount}
          onClose={() => setRemoving(false)}
          onRemoved={() => {
            state.setChosen(null);
            void state.reload();
          }}
        />
      )}
    </>
  );
}

/** What was paid in and what the owner says a depot is worth, kept apart by the core. */
function Depot({ account, depot, onSaved }: { account: AccountRow; depot: NonNullable<AccountRow["depot"]>; onSaved: () => void }) {
  const [valuing, setValuing] = useState(false);
  return (
    <div data-depot className="flex flex-col text-small tabular-nums">
      <div className="flex justify-between border-t border-line py-1.5">
        <span className="text-fg-muted">Eingezahlt</span>
        <span>{depot.paidIn}</span>
      </div>
      <div className="flex justify-between border-t border-line py-1.5">
        <span className="text-fg-muted">{depot.valueDay ? `Wert am ${formatIsoDay(depot.valueDay)}` : "Wert"}</span>
        <span className={depot.value ? "font-medium" : "text-fg-muted"}>{depot.value ?? "noch keiner"}</span>
      </div>
      <Button size="small" className="mt-1 self-start" onClick={() => setValuing(true)}>
        Wert am …
      </Button>
      <DepotValue open={valuing} account={account} last={depot.valueDay != null && depot.valueCents != null ? { day: depot.valueDay, cents: depot.valueCents } : null} onClose={() => setValuing(false)} onSaved={onSaved} />
    </div>
  );
}

function lackWords(state: string): string {
  return state === "missing" ? "Auszug fehlt" : "weicht von der Bank ab";
}

function MissingBlock({ months, onImport, onReview }: { months: AccountMonthsRow[]; onImport: () => void; onReview: () => void }) {
  const lacking = months.flatMap((account) => account.months.filter((month) => month.state === "missing" || month.state === "differs").map((month) => ({ account, month })));
  return (
    <section data-block="lacking" aria-label="Was den Konten fehlt" className="flex min-h-0 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel">
      <span className="font-semibold">Was den Konten fehlt</span>
      {lacking.length === 0 ? (
        <p className="text-small text-fg-muted">Jedes Konto ist vollständig und stimmt mit der Bank.</p>
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto">
          {lacking.map(({ account, month }) => (
            <div key={`${account.id}-${month.month}`} className="flex h-10 items-center gap-3 border-t border-line text-small">
              <span aria-hidden className={cn("size-2 shrink-0 rounded-full", month.state === "missing" ? "bg-danger" : "bg-warn")} />
              <span className="min-w-0 flex-1 truncate" title={`${account.name}, ${monthWords(month.month)}: ${lackWords(month.state)}`}>
                {account.name}, {monthWords(month.month)}: {lackWords(month.state)}
              </span>
              <Button size="small" onClick={() => (month.state === "missing" ? onImport() : onReview())}>
                {month.state === "missing" ? "Auszug hinzufügen …" : "Prüfen"}
              </Button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function WhyBlock({ statement, onOpenDocument }: { statement: StatementRow; onOpenDocument: (document: number) => void }) {
  return (
    <section data-block="why" aria-label="Warum ein Auszug nicht stimmt" className="flex min-h-0 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel">
      <span className="font-semibold">Warum {monthWords(statement.to.slice(0, 7))} nicht stimmt</span>
      {[
        ["Anfang", statement.opening],
        ["Was kam", statement.came],
        ["Was ging", statement.went],
        ["Gerechnet", statement.computed],
        ["Die Bank druckt", statement.bank],
      ].map(([label, value]) => (
        <div key={label} className="flex justify-between border-t border-line py-1.5 text-small tabular-nums">
          <span className="text-fg-muted">{label}</span>
          <span>{value}</span>
        </div>
      ))}
      <div className="flex justify-between border-t border-line py-1.5 text-small font-semibold text-warn tabular-nums">
        <span>Differenz</span>
        <span>{statement.difference}</span>
      </div>
      <Button size="small" className="self-start" onClick={() => onOpenDocument(statement.document)}>
        Auszug öffnen
      </Button>
    </section>
  );
}

function MovesBlock({ pairs, year, onBookings }: { pairs: PairRow[]; year: number; onBookings: AccountsProps["onBookings"] }) {
  return (
    <section data-block="moves" aria-label="Zwischen den eigenen Konten" className="flex min-h-0 flex-1 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel">
      <span className="font-semibold">Zwischen den eigenen Konten {year}</span>
      {pairs.length === 0 ? (
        <p className="text-small text-fg-muted">Keine Umbuchungen in {year}</p>
      ) : (
        <div className="-mx-2 flex min-h-0 flex-col overflow-y-auto">
          {pairs.map((pair) => (
            <button key={`${pair.from}-${pair.to ?? ""}`} type="button" onClick={() => onBookings(null, { bookings: pair.bookings, label: `${pair.from} → ${pair.to ?? "ohne Gegenbuchung"}` })} className={cn("flex h-10 shrink-0 items-center gap-3 rounded-row px-2 text-left text-small transition-quick hover:bg-hover", HAIRLINE)}>
              <span className="min-w-0 flex-1 truncate" title={`${pair.from} → ${pair.to ?? "ein Konto ohne Auszüge"}`}>
                {pair.from} → {pair.to ?? "ein Konto ohne Auszüge"}
              </span>
              <span className="w-12 text-right text-fg-muted tabular-nums">{pair.count} ×</span>
              <span className="w-24 text-right font-medium tabular-nums">{pair.text}</span>
              {/* The column of what is unsure keeps its width in every row, so the amounts stand under each other. */}
              <span className="w-20 text-right text-warn tabular-nums">{pair.unsure > 0 ? `${pair.unsure} unsicher` : ""}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

function MonthFields({ row, onMonth }: { row: AccountMonthsRow | undefined; onMonth: (document: number) => void }) {
  const months = row?.months ?? [];
  const closings = months.flatMap((month) => (month.closing == null ? [] : [month.closing]));
  const low = Math.min(...closings, 0);
  const high = Math.max(...closings, 1);
  const y = (cents: number) => 14 - ((cents - low) / Math.max(1, high - low)) * 12;
  const path = months
    .map((month, at) => (month.closing == null ? null : `M${at},${y(month.closing)} H${at + 1}`))
    .filter(Boolean)
    .join(" ");
  return (
    <div className="flex min-w-0 flex-col gap-0.5" role="group" aria-label={`Monate ${row?.name ?? ""}`}>
      <svg aria-hidden viewBox={`0 0 ${Math.max(1, months.length)} 16`} preserveAspectRatio="none" className="h-4 w-full overflow-visible">
        <path d={path} fill="none" stroke="var(--cat-1)" strokeWidth={1.25} vectorEffect="non-scaling-stroke" />
      </svg>
      <div className="flex gap-px">
        {months.map((month, at) => (
          <button
            key={month.month}
            type="button"
            disabled={month.document == null}
            onClick={() => month.document != null && onMonth(month.document)}
            aria-label={`${monthWords(month.month)}: ${STATE_WORDS[month.state] || "kein Auszug"}`}
            title={`${monthWords(month.month)}: ${STATE_WORDS[month.state] || "kein Auszug"}`}
            className={cn(
              "h-4 min-w-0 flex-1 rounded-[2px]",
              month.state === "agrees" && "bg-cat-5",
              month.state === "differs" && "bg-warn",
              month.state === "missing" && "shadow-[inset_0_0_0_1.5px_var(--danger)]",
              month.state === "without" && "bg-cat-3",
              month.state === "none" && "bg-hover",
              at > 0 && month.month.endsWith("-01") && "ml-1.5",
            )}
          />
        ))}
      </div>
    </div>
  );
}

function Legend() {
  return (
    <div aria-hidden className="flex flex-wrap gap-x-4 gap-y-1 text-small text-fg-muted">
      <span className="inline-flex items-center gap-1.5">
        <span className="size-2.5 rounded-[2px] bg-cat-5" />
        stimmt
      </span>
      <span className="inline-flex items-center gap-1.5">
        <span className="size-2.5 rounded-[2px] bg-warn" />
        weicht ab
      </span>
      <span className="inline-flex items-center gap-1.5">
        <span className="size-2.5 rounded-[2px] shadow-[inset_0_0_0_1.5px_var(--danger)]" />
        fehlt
      </span>
      <span className="inline-flex items-center gap-1.5">
        <span className="size-2.5 rounded-[2px] bg-cat-3" />
        ohne Auszüge
      </span>
    </div>
  );
}
