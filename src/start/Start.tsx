// "Start" looks ahead (knowledge/decision-views.md, "Start looks ahead"): what is available until the salary, what the
// owner has, what waits and what came since the last visit. "Auswertungen" looks back, and nothing of it stands here.
// Everything is derived from the archive each time, and nothing expected is stored.
import { useEffect, useState, type ReactNode } from "react";
import { type AheadRow, type AwaitedRow, type NewsRow, type PotsRow, commands } from "../bindings";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { Button, Icon, LoadingRows, RollingFigure, StampedSheets, cn, useViewStep, type IconName, type Step as ViewStep } from "../ui";
import { Available } from "./Available";
import { lookNow, moreDocuments, newsTitle } from "./lastVisit";
import { windowWords } from "./course";
import { type Step, type StepTarget, type StepTone, nextSteps, startSentence } from "./steps";

/** The documents Start names before the rest is one row that opens Dokumente. */
const NEWS_MOST: Record<ViewStep, number> = { S: 5, M: 8, L: 12, XL: 12 };

type StartProps = { onTarget: (target: StepTarget) => void; onOpenDocument: (document: number) => void; onBooking: (booking: number) => void; onRecurring: () => void; onSalary: () => void };

/** What a lookup gave: nothing yet, its data, or why it failed. */
type Asked<T> = { data: T } | { failure: string } | null;

export function Start({ onTarget, onOpenDocument, onBooking, onRecurring, onSalary }: StartProps) {
  const step = useViewStep();
  const { steps, ahead, pots, news, since } = useStart(NEWS_MOST[step]);
  const toAccounts = () => onTarget({ view: "accounts", account: null });
  return (
    <div data-steps className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-6 pt-4 pb-6">
      <AheadShown ahead={ahead} onRecurring={onRecurring} onAccounts={toAccounts} onSalary={onSalary} />
      <Pots pots={pots} onOpen={toAccounts} />
      {/* Side by side the two share the height that is left, and a long list scrolls inside its panel. */}
      <div className="grid flex-1 gap-4 min-[1101px]:min-h-42 min-[1101px]:grid-cols-2 min-[1101px]:grid-rows-[minmax(0,1fr)]">
        <Waiting steps={steps} onTarget={onTarget} />
        <News news={news} since={since} awaited={ahead && "data" in ahead ? (ahead.data?.awaited ?? []) : []} onSalary={onSalary} onTarget={onTarget} onOpenDocument={onOpenDocument} onBooking={onBooking} />
      </div>
    </div>
  );
}

function useStart(most: number) {
  const [steps, setSteps] = useState<Step[] | null>(null);
  const [ahead, setAhead] = useState<Asked<AheadRow | null>>(null);
  const [pots, setPots] = useState<Asked<PotsRow>>(null);
  const [news, setNews] = useState<Asked<NewsRow>>(null);
  // Asked once per opening of the view, so the news do not run out while the owner reads them.
  const [since] = useState(() => lookNow(new Date()));
  const [version, setVersion] = useState(0);
  useEffect(() => {
    let current = true;
    void commands.startAhead().then((result) => {
      if (current) setAhead(result.status === "ok" ? { data: result.data } : { failure: result.error.message });
    });
    void commands.startPots().then((result) => {
      if (current) setPots(result.status === "ok" ? { data: result.data } : { failure: result.error.message });
    });
    void commands.startNews(since, most).then((result) => {
      if (current) setNews(result.status === "ok" ? { data: result.data } : { failure: result.error.message });
    });
    void readSteps().then((read) => {
      if (current) setSteps(read);
    });
    return () => {
      current = false;
    };
  }, [since, most, version]);
  // A statement read meanwhile changes everything here.
  useIntakeChanged(() => setVersion((before) => before + 1));
  return { steps, ahead, pots, news, since };
}

async function readSteps(): Promise<Step[]> {
  const [groups, model, folders, mailboxes, accounts, orders, hints, overdue] = await Promise.all([
    commands.reviewGroups(),
    commands.modelStatus(),
    commands.listFolders(),
    commands.listMailboxes(),
    commands.listAccounts(),
    commands.listOrders(),
    commands.listHints(),
    commands.overdueInvoices(),
  ]);
  // Each lookup that failed is named as a step of its own, so it never reads as a zero.
  const failed = [
    groups.status === "error" ? { what: "Prüfen", target: { view: "review" } as const } : null,
    model.status === "error" ? { what: "Das Modell", target: { view: "settings", page: "modell" } as const } : null,
    folders.status === "error" ? { what: "Die Ordner", target: { view: "settings", page: "ordner" } as const, plural: true } : null,
    mailboxes.status === "error" ? { what: "Die Postfächer", target: { view: "settings", page: "postfaecher" } as const, plural: true } : null,
    accounts.status === "error" ? { what: "Die Konten", target: { view: "accounts", account: null } as const, plural: true } : null,
    orders.status === "error" ? { what: "Die Bestellungen", target: { view: "orders" } as const, plural: true } : null,
    hints.status === "error" ? { what: "Die Spartipps", target: { view: "evaluations" } as const, plural: true } : null,
    overdue.status === "error" ? { what: "Die Rechnungen", target: { view: "documents", state: "überfällig" } as const, plural: true } : null,
  ].filter((one) => one !== null);
  return nextSteps({
    failed,
    waiting: groups.status === "ok" ? groups.data.waiting : 0,
    modelProblem: model.status === "ok" && !model.data.installed ? (model.data.problem ?? "nicht erreichbar") : null,
    waitingForModel: model.status === "ok" ? model.data.waiting : 0,
    folderProblems: folders.status === "ok" ? folders.data.filter((folder) => folder.problem).length : 0,
    mailboxProblems: mailboxes.status === "ok" ? mailboxes.data.filter((mailbox) => mailbox.problem).length : 0,
    gaps: accounts.status === "ok" ? accounts.data.filter((account) => account.missingStatement).map((account) => ({ id: account.id, name: account.name })) : [],
    ordersMissing: orders.status === "ok" ? orders.data.filter((order) => order.lacksInvoice).length : 0,
    hints: hints.status === "ok" ? hints.data : [],
    overdue: overdue.status === "ok" ? overdue.data : 0,
  });
}

function AheadShown({ ahead, onRecurring, onAccounts, onSalary }: { ahead: Asked<AheadRow | null>; onRecurring: () => void; onAccounts: () => void; onSalary: () => void }) {
  if (ahead && "data" in ahead && ahead.data) return <Available ahead={ahead.data} onRecurring={onRecurring} onAccounts={onAccounts} onSalary={onSalary} />;
  return (
    <section data-block="ahead" aria-label="Verfügbar" className="flex min-h-72 flex-col items-start justify-center gap-3 rounded-panel bg-surface px-6 py-5 shadow-panel">
      {ahead === null ? (
        <LoadingRows loading rows={3} />
      ) : "failure" in ahead ? (
        <p className="text-danger">{ahead.failure}</p>
      ) : (
        <>
          <p className="text-fg-muted">Was bis zum Gehalt verfügbar ist, zeigt sich mit dem ersten Kontoauszug eines Girokontos.</p>
          <Button kind="primary" icon="upload" onClick={onAccounts}>
            Kontoauszug hinzufügen
          </Button>
        </>
      )}
    </section>
  );
}

/** What the owner has, by what it is for. Each pot is of the day its accounts are known to. */
function Pots({ pots, onOpen }: { pots: Asked<PotsRow>; onOpen: () => void }) {
  const shown = pots && "data" in pots ? pots.data : null;
  const figures = shown ? [...shown.pots.map((pot) => ({ name: pot.name, text: pot.text, note: `Stand ${potDay(pot.known)}` })), { name: "Zusammen", text: shown.total, note: "alle Konten" }] : [];
  return (
    <section data-block="pots" aria-label="Was du hast" className="flex min-h-23 flex-wrap rounded-panel bg-surface shadow-panel">
      {pots && "failure" in pots && <p className="px-6 py-4 text-danger">{pots.failure}</p>}
      {figures.map((figure, at) => (
        <button key={figure.name} type="button" onClick={onOpen} className={cn("flex min-w-40 flex-1 flex-col justify-center px-6 py-3.5 text-left transition-quick first:rounded-l-panel last:rounded-r-panel hover:bg-hover", at > 0 && "border-l border-line")}>
          <span className="text-small text-fg-muted">{figure.name}</span>
          {/* Clipped: the unseen part of the rolling digits would else count as height to scroll. */}
          <span className="overflow-clip text-[22px] leading-[30px] font-semibold">
            <RollingFigure value={figure.text} />
          </span>
          <span className="text-small text-fg-muted">{figure.note}</span>
        </button>
      ))}
    </section>
  );
}

/** "16.12.", with its year once that is over. */
function potDay(iso: string): string {
  return windowWords(iso, iso) + (iso.slice(0, 4) === String(new Date().getFullYear()) ? "" : iso.slice(0, 4));
}

function Panel({ block, title, children }: { block: string; title: string; children: ReactNode }) {
  return (
    <section data-block={block} aria-label={title} className="flex min-h-0 min-w-0 flex-col overflow-hidden rounded-panel bg-surface pt-4 shadow-panel">
      <h2 className="px-6 pb-2 text-heading font-semibold">{title}</h2>
      <div className="min-h-0 max-w-(--row-most) flex-1 overflow-y-auto pb-2">{children}</div>
    </section>
  );
}

const TONES: Record<StepTone, string> = { danger: "text-danger", warn: "text-warn", quiet: "text-fg-muted" };

/** A row of a panel: a symbol, a name, what is said of it, and the whole row leads on. */
function Row({ icon, tone, name, line, aside, onOpen }: { icon: IconName; tone: string; name: string; line?: string; aside?: string; onOpen: () => void }) {
  return (
    <li>
      <button type="button" onClick={onOpen} className="group flex min-h-13 w-full items-center gap-3.5 px-6 py-2 text-left transition-quick hover:bg-hover">
        <Icon name={icon} size={18} className={cn("shrink-0", tone)} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="truncate font-medium">{name}</span>
          {line && <span className="truncate text-small text-fg-muted">{line}</span>}
        </span>
        {aside && <span className="shrink-0 text-small text-fg-muted tabular-nums">{aside}</span>}
        <Icon name="chevronRight" size={14} className="shrink-0 text-fg-muted" />
      </button>
    </li>
  );
}

function Waiting({ steps, onTarget }: { steps: Step[] | null; onTarget: (target: StepTarget) => void }) {
  if (steps === null)
    return (
      <Panel block="waits" title="Zu erledigen">
        <div className="px-6">
          <LoadingRows loading rows={3} />
        </div>
      </Panel>
    );
  if (steps.length === 0)
    return (
      <section data-block="waits" aria-label="Zu erledigen" className="flex min-h-48 items-center justify-center gap-8 rounded-panel bg-surface px-6 py-6 shadow-panel">
        <StampedSheets small />
        <div className="flex flex-col">
          <p className="text-title font-semibold tracking-tight">{startSentence(steps)}</p>
          <p className="text-fg-muted">Nichts wartet auf dich.</p>
        </div>
      </section>
    );
  return (
    <Panel block="waits" title={startSentence(steps)}>
      <ul>
        {steps.map((one) => (
          <Row key={one.key} icon={one.icon} tone={TONES[one.tone]} name={one.title} line={one.detail} aside={one.action} onOpen={() => onTarget(one.target)} />
        ))}
      </ul>
    </Panel>
  );
}

type NewsProps = { news: Asked<NewsRow>; since: string | null; awaited: AwaitedRow[]; onSalary: () => void; onTarget: (target: StepTarget) => void; onOpenDocument: (document: number) => void; onBooking: (booking: number) => void };

function News({ news, since, awaited, onSalary, onTarget, onOpenDocument, onBooking }: NewsProps) {
  const shown = news && "data" in news ? news.data : null;
  const isNew = shown !== null && (shown.came > 0 || shown.dearer.length > 0);
  const more = shown ? shown.came - shown.documents.length : 0;
  return (
    <Panel block="news" title={newsTitle(since, isNew || shown === null, new Date())}>
      {news === null && (
        <div className="px-6">
          <LoadingRows loading rows={3} />
        </div>
      )}
      {news && "failure" in news && <p className="px-6 py-2 text-danger">{news.failure}</p>}
      {shown && shown.documents.length === 0 && shown.dearer.length === 0 && <p className="px-6 py-2 text-fg-muted">Noch ist kein Dokument im Archiv.</p>}
      {shown && (
        <ul>
          {shown.dearer.map((one) => (
            <Row key={`b${one.booking}`} icon="refresh" tone="text-warn" name={`${one.name} ist teurer`} line={one.line} onOpen={() => onBooking(one.booking)} />
          ))}
          {shown.documents.map((one) => {
            const waits = one.state === "waiting";
            return <Row key={`d${one.document}`} icon="document" tone={waits ? "text-warn" : "text-fg-muted"} name={one.name} line={one.line} aside={one.day ? windowWords(one.day, one.day) : undefined} onOpen={() => (waits ? onTarget({ view: "review" }) : onOpenDocument(one.document))} />;
          })}
          {more > 0 && <Row icon="more" tone="text-fg-muted" name={moreDocuments(more)} onOpen={() => onTarget({ view: "documents" })} />}
          {awaited.map((one) => (
            <Row key={`a${one.name}`} icon="inbox" tone="text-fg-muted" name={one.name} line={`erwartet ${windowWords(one.earliest, one.latest)}`} onOpen={onSalary} />
          ))}
        </ul>
      )}
    </Panel>
  );
}
