import { useEffect, useState } from "react";
import { type CameInRow, type StartDaysRow, commands } from "../bindings";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { formatIsoDay } from "../money/describe";
import { useBox } from "../money/useBox";
import type { BookingJump } from "../navigation";
import { Button, Icon, LoadingRows, atLeast, cn, useViewStep, type Step as ViewStep } from "../ui";
import { foldDay, moreDocuments, reach, windowWords } from "./line";
import { type Step, type StepTarget, nextSteps, startSentence } from "./steps";
import { Timeline, daysBetween, timelineLeast } from "./Timeline";

// "Start" in four steps (knowledge/decision-views.md, "Start in four steps"): it answers what was since the last look,
// what waits now and what comes next, and leads into the other views without repeating them. One sentence on what
// waits, "Als Nächstes" with one button each, and the days around today on one line of time. The steps are derived from
// the archive every time and never stored; nothing expected is.

/** The documents a day shows in the list at S before the rest is one row that opens Dokumente. */
const DAY_DOCUMENTS = 5;
/** "Abgelegt in 7 Tagen". */
const FILED_DAYS = 7;
const DAY_MS = 24 * 60 * 60 * 1000;
/** The axis beside the line of time. */
const CHART_GUTTER_PX = 64;
/** The padding of the panel of the line, p-4 on both sides. */
const PANEL_PADDING_PX = 32;

type StartProps = { onTarget: (target: StepTarget) => void; onOpenDocument: (document: number) => void; onBooking: (booking: number) => void; onBookings: (jump: BookingJump) => void; onRecurring: () => void; onSalary: () => void };

export function Start(props: StartProps) {
  const [lineBox, room] = useBox();
  const step = useViewStep();
  const wide = atLeast(step, "M");
  const facts = useStartFacts();
  const line = useStartDays(room.width, wide, facts.load);
  const view = { ...props, step, wide, facts, line, lineBox, room };
  const sentence = <p className={cn("leading-tight font-semibold tracking-tight", wide ? "text-[28px]" : "text-[24px]")}>{facts.steps ? startSentence(facts.steps) : " "}</p>;
  const waiting = waitingList(view);
  const band = wide && todayBand(view);
  const lineOfTime = lineSection(view);
  if (step === "XL") {
    return (
      <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,420px)_minmax(0,1fr)] gap-5 px-6 pt-4 pb-6">
        <div className="flex min-h-0 flex-col gap-4 overflow-y-auto">
          {sentence}
          {band}
          {waiting}
        </div>
        {lineOfTime}
      </div>
    );
  }
  if (wide) {
    return (
      <div data-steps className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-6 pt-4 pb-6">
        {sentence}
        {band}
        {waiting}
        {lineOfTime}
      </div>
    );
  }
  return (
    <div data-steps className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)] gap-4 overflow-y-auto px-6 pt-4 pb-6 max-[1100px]:grid-cols-1">
      <div className="flex min-h-0 flex-col gap-4 overflow-y-auto">
        {sentence}
        {waiting}
      </div>
      <div className="flex min-h-0 flex-col gap-4">
        {lineOfTime}
        {line.days ? daysList(view, line.days) : null}
      </div>
    </div>
  );
}
type View = StartProps & { step: ViewStep; wide: boolean; facts: ReturnType<typeof useStartFacts>; line: ReturnType<typeof useStartDays>; lineBox: (element: HTMLElement | null) => void; room: { width: number; height: number } };

/** What waits, what was filed in the last days and the state of the intake. */
function useStartFacts() {
  const [steps, setSteps] = useState<Step[] | null>(null);
  const [filed, setFiled] = useState<number | null>(null);
  const [intake, setIntake] = useState<{ open: number; paused: boolean } | null>(null);
  const load = async () => {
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
    setSteps(
      nextSteps({
        failed,
        waiting: groups.status === "ok" ? groups.data.reduce((sum, group) => sum + group.count, 0) : 0,
        modelProblem: model.status === "ok" && !model.data.installed ? (model.data.problem ?? "nicht erreichbar") : null,
        waitingForModel: model.status === "ok" ? model.data.waiting : 0,
        folderProblems: folders.status === "ok" ? folders.data.filter((folder) => folder.problem).length : 0,
        mailboxProblems: mailboxes.status === "ok" ? mailboxes.data.filter((mailbox) => mailbox.problem).length : 0,
        gaps: accounts.status === "ok" ? accounts.data.filter((account) => account.missingStatement).map((account) => ({ id: account.id, name: account.name })) : [],
        ordersMissing: orders.status === "ok" ? orders.data.filter((order) => order.invoice === null && !order.noInvoice).length : 0,
        hints: hints.status === "ok" ? hints.data : [],
        overdue: overdue.status === "ok" ? overdue.data : 0,
      }),
    );
    const since = new Date(Date.now() - FILED_DAYS * DAY_MS).toISOString();
    // failure: the figure of what was filed stays away, the steps above say what failed.
    const summary = await commands.filedSummary(since);
    setFiled(summary.status === "ok" ? summary.data.filed : null);
    // failure: the figure of the intake stays away.
    const overview = await commands.intakeOverview();
    setIntake(overview.status === "ok" ? { open: overview.data.open, paused: overview.data.paused } : null);
  };
  useEffect(() => {
    void load();
  }, []);
  return { steps, filed, intake, load };
}

/**
 * The days of the line of time: as many as fit its width, today at about a third. From M on the next salary stays in
 * sight; S stays calm and short.
 */
function useStartDays(roomWidth: number, wide: boolean, load: () => Promise<void>) {
  const [days, setDays] = useState<StartDaysRow | null>(null);
  const [daysFailure, setDaysFailure] = useState<string | null>(null);
  const lineWidth = Math.max(0, roomWidth - CHART_GUTTER_PX);
  const toSalary = wide && days?.nextSalary ? daysBetween(days.today, days.nextSalary) : null;
  const { back, ahead } = reach(lineWidth, wide, toSalary);
  const [version, setVersion] = useState(0);
  useEffect(() => {
    if (lineWidth <= 0) return;
    let current = true;
    void commands.startDays(back, ahead).then((result) => {
      if (!current) return;
      if (result.status === "ok") {
        setDays(result.data);
        setDaysFailure(null);
      } else setDaysFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [back, ahead, lineWidth > 0, version]);
  // A statement read meanwhile changes the line and the balance too.
  useIntakeChanged(() => {
    void load();
    setVersion((before) => before + 1);
  });
  return { days, daysFailure, lineWidth };
}

/** At S a list, from M on a card for each step. */
function waitingList({ facts: { steps }, step, wide, onTarget }: View) {
  if (steps === null) return <LoadingRows loading rows={4} />;
  if (steps.length === 0) return null;
  if (wide)
    return (
      <ul data-block="waits" aria-label="Als Nächstes" className={cn("grid gap-3", step === "XL" ? "grid-cols-1" : "grid-cols-[repeat(auto-fill,minmax(260px,1fr))]")}>
        {steps.map((one) => (
          <li key={one.key} className="flex flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel">
            <span className="flex items-baseline gap-2 font-semibold">
              <span aria-hidden className={cn("size-2 shrink-0 rounded-full", one.failed ? "bg-danger" : one.key.startsWith("overdue") ? "bg-danger" : "bg-warn")} />
              {one.title}
            </span>
            {one.detail && <span className={cn("text-small text-fg-muted", atLeast(step, "L") ? "line-clamp-2" : "truncate")}>{one.detail}</span>}
            <StepButton step={one} className="mt-auto self-start" onTarget={onTarget} />
          </li>
        ))}
      </ul>
    );
  return (
    <div data-block="waits" className="flex flex-col gap-2">
      <span className="text-small font-medium text-fg-muted">Als Nächstes</span>
      <ul aria-label="Als Nächstes" className="flex flex-col rounded-panel bg-surface shadow-panel">
        {steps.map((one) => (
          <li key={one.key} className="flex min-h-14 items-center gap-3 border-b border-line px-4 py-2.5 last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="font-medium">{one.title}</span>
              {one.detail && <span className="truncate text-small text-fg-muted">{one.detail}</span>}
            </span>
            <StepButton step={one} onTarget={onTarget} />
          </li>
        ))}
      </ul>
    </div>
  );
}

function StepButton({ step, className, onTarget }: { step: Step; className?: string; onTarget: (target: StepTarget) => void }) {
  return (
    <Button size="small" className={className} onClick={() => onTarget(step.target)}>
      {step.action}
      <Icon name="chevronRight" size={14} />
    </Button>
  );
}

/**
 * The figures of today from M on, each leading to its view. What goes out and the lowest balance are reckoned by the
 * core up to the next salary. A balance is of the day its last statement ends, and says so when that is not today.
 */
function todayBand({ line: { days }, facts: { filed, intake }, step, onTarget, onRecurring }: View) {
  const balanceIsOld = days !== null && days.knownUntil < days.today;
  const figures = [
    { label: balanceIsOld ? "Kontostand" : "Kontostand heute", value: days?.balanceText ?? "–", note: balanceIsOld ? `Stand ${windowWords(days.knownUntil, days.knownUntil)}` : undefined, open: () => onTarget({ view: "accounts", account: null }) },
    { label: "Geht raus bis zum Gehalt", value: days?.outUntilSalary ?? "–", note: "erwartet", open: onRecurring },
    { label: "Tiefster Stand bis dahin", value: days?.lowestUntilSalary ?? "–", note: "erwartet", open: onRecurring },
    { label: "Abgelegt in 7 Tagen", value: filed === null ? "–" : String(filed), open: () => onTarget({ view: "documents", state: "bestätigt" }) },
    { label: "Eingang", value: intake === null ? "–" : intake.paused ? "angehalten" : intake.open === 0 ? "nichts offen" : `${intake.open} offen`, open: () => onTarget({ view: "review" }) },
  ];
  return (
    <div data-block="figures" aria-label="Heute" className={cn("grid rounded-panel bg-surface shadow-panel", step === "XL" ? "grid-cols-1" : "grid-cols-5")}>
      {figures.map((figure, at) => (
        <button key={figure.label} type="button" onClick={figure.open} className={cn("flex flex-col px-5 py-3.5 text-left transition-quick hover:bg-hover", at > 0 && (step === "XL" ? "border-t border-line" : "border-l border-line"))}>
          <span className="text-small text-fg-muted">{figure.label}</span>
          <span className="text-[22px] leading-[30px] font-semibold tabular-nums">{figure.value}</span>
          {figure.note && <span className="text-small text-fg-muted">{figure.note}</span>}
        </button>
      ))}
    </div>
  );
}

/**
 * The line keeps at least the room its chart needs, with the padding of its panel, however long what stands beside it
 * grows: the list at S and "Als Nächstes" from M on give way and scroll instead.
 */
function lineSection({ line: { days, daysFailure, lineWidth }, lineBox, room, step, onTarget, onOpenDocument, onBooking, onBookings, onRecurring, onSalary }: View) {
  return (
    <section data-block="line" aria-label="Die Tage um heute" className="flex min-w-0 flex-1 flex-col gap-2 rounded-panel bg-surface p-4 shadow-panel" style={{ minHeight: timelineLeast(step) + PANEL_PADDING_PX }}>
      <div ref={lineBox} className="min-h-0 flex-1">
        {daysFailure ? (
          <p className="text-danger">{daysFailure}</p>
        ) : days && days.balance === null ? (
          <div className="flex h-full flex-col items-start justify-center gap-3">
            <p className="text-fg-muted">Der Kontostand entsteht aus einem Kontoauszug.</p>
            <Button kind="primary" icon="upload" onClick={() => onTarget({ view: "accounts", account: null })}>
              Kontoauszug hinzufügen
            </Button>
          </div>
        ) : days && room.width > 0 ? (
          <Timeline
            data={days}
            step={step}
            width={lineWidth}
            height={room.height}
            onBooking={onBooking}
            onRecurring={onRecurring}
            onAwaited={onSalary}
            onDocument={(document, waits) => (waits ? onTarget({ view: "review" }) : onOpenDocument(document))}
            onSpending={(day) => onBookings({ from: day, to: day, direction: "out", label: `Ausgaben am ${formatIsoDay(day)}` })}
            onMore={(lane, day, expected) => (lane === "documents" ? onTarget({ view: "documents" }) : expected ? onRecurring() : onBookings({ from: day, to: day, label: `Umsätze am ${formatIsoDay(day)}` }))}
          />
        ) : (
          <LoadingRows loading rows={3} />
        )}
      </div>
    </section>
  );
}

type DayRow = { key: string; name: string; figure: string; dot: string | null; muted: boolean; open: () => void };
type DayGroup = { day: string; when: string; expected: boolean; rows: DayRow[] };

/** The documents past DAY_DOCUMENTS are one row that opens Dokumente. */
function documentRows(documents: CameInRow[], { onTarget, onOpenDocument }: View): DayRow[] {
  const { shown, more } = foldDay(documents, DAY_DOCUMENTS);
  return [
    ...shown.map((one) => ({ key: `d${one.document}`, name: one.name, figure: one.line, dot: one.state === "waiting" ? "bg-warn" : null, muted: false, open: () => (one.state === "waiting" ? onTarget({ view: "review" }) : onOpenDocument(one.document)) })),
    ...(more > 0 ? [{ key: "more", name: moreDocuments(more), figure: "", dot: null, muted: true, open: () => onTarget({ view: "documents" }) }] : []),
  ];
}

/** What is expected, each under the days of its window, the nearest first; a window that is over is left to the line. */
function expectedGroups(days: StartDaysRow, { onRecurring, onSalary }: View): DayGroup[] {
  return [
    ...days.expected.flatMap((day) => day.payments.map((one, n) => ({ day: day.day, earliest: one.exact ? day.day : one.earliest, latest: one.exact ? day.day : one.latest, row: { key: `e${day.day}${one.party}-${n}`, name: one.name, figure: `${one.about ? "etwa " : ""}${one.text}`, dot: null, muted: false, open: onRecurring } }))),
    ...days.awaited.map((one, n) => ({ day: one.earliest, earliest: one.earliest, latest: one.latest, row: { key: `a${n}`, name: one.name, figure: "", dot: null, muted: false, open: onSalary } })),
  ]
    .filter((one) => one.latest >= days.today)
    .sort((a, b) => a.day.localeCompare(b.day))
    .reduce<DayGroup[]>((groups, one) => {
      const when = windowWords(one.earliest, one.latest);
      const group = groups.find((before) => before.when === when);
      if (group) group.rows.push(one.row);
      else groups.push({ day: one.day, when, expected: true, rows: [one.row] });
      return groups;
    }, []);
}

/** "Die Tage um heute" at S: from yesterday on, each day with its payments and its first documents, a dot only where a state is told. */
function daysList(view: View, days: StartDaysRow) {
  const booked: DayGroup[] = days.booked.slice(-2).map((day) => ({ day: day.day, when: day.day === days.today ? "Heute" : formatIsoDay(day.day), expected: false, rows: [...day.booked.map((one) => ({ key: `b${one.booking}`, name: one.name, figure: one.text, dot: one.cents > 0 ? "bg-ok" : null, muted: false, open: () => view.onBooking(one.booking) })), ...documentRows(day.documents, view)] }));
  return (
    <section data-block="days" aria-label="Die Tage um heute" className="flex min-h-0 flex-col gap-2 overflow-y-auto">
      <span className="text-small font-medium text-fg-muted">Die Tage um heute</span>
      <ul className="flex flex-col rounded-panel bg-surface shadow-panel">
        {[...booked, ...expectedGroups(days, view)]
          .filter((day) => day.rows.length > 0)
          .map((day) => (
            <li key={`${day.day}${day.when}`} className="border-b border-line px-4 py-2 last:border-b-0">
              <span className="text-small text-fg-muted">
                {day.when}
                {day.expected ? " · erwartet" : ""}
              </span>
              {day.rows.map((row) => (
                <button key={row.key} type="button" onClick={row.open} className="flex w-full items-center gap-2 py-1 text-left transition-quick hover:bg-hover">
                  {row.dot && <span aria-hidden className={cn("size-2 shrink-0 rounded-full", row.dot)} />}
                  <span className={cn("min-w-0 flex-1 truncate", row.muted && "text-fg-muted")}>{row.name}</span>
                  <span className={cn("shrink-0 text-small tabular-nums", day.expected ? "text-fg-muted" : "")}>{row.figure}</span>
                </button>
              ))}
            </li>
          ))}
      </ul>
    </section>
  );
}
