# Decision: recurring payments are chains of a party in a rhythm

**Decided:** 2026-11-27 (#34, FA-38) · applies to `src-tauri/src/recurring.rs`, `src-tauri/src/commands/recurring.rs`, the table `recurring_none` (migration 0023)

## Decision

- **From the bookings that count** (#33): none replaced by its CSV twin, no move between own accounts. Grouped by party and direction, so a salary is a recurring payment as much as rent.
- **A chain per rhythm.** From a payment the next one in the rhythm (monthly 25 to 36 days, quarterly 80 to 100, yearly 350 to 380), or one missed (twice the rhythm), with the amount nearest to the last: within a fifth, at least a euro, or a new amount that comes again in the rhythm (a changed price). Monthly first, then quarterly, then yearly, each booking in one chain at most. A chain needs three payments.
- **Shopping is no recurring payment.** A chain with more bookings of a near amount between its payments than half its own is dropped: the purchases at a shop form a chain by chance, a contract does not have its twins in between.
- **Two contracts of one party are two**: their amounts are not near, so they form two chains.
- **What it says:** its rhythm, the first day of the run, the last and the next day, the count, the last amount and that amount times the payments of a year. A changed amount is named when the last amount differs from one paid at least twice before ("seit März 2026 2,00 € mehr"); a bill that differs every month names none.
- **Ended, never removed.** Twice its rhythm without a payment ends it, judged by the last day the statements read reach (or the last booking), never by today alone: a statement comes weeks after its month. A pause longer than that starts a new run, the old one stays as ended.
- **"Ist keine" stays.** The owner's no is a row of `recurring_none`, named by party, direction, rhythm and the first day of the run, which survive a statement read again (the booking ids may not). No foreign key: a merged party leaves rows that name nothing.
- **To the window** as `RecurringRow` (`list_recurring`, `not_recurring`): cents as `i32` and as German text, days as `YYYY-MM-DD`. The page is #52, the section in Auswertungen #38.

## The window and the span of a run (#172, 2026-12-02)

A run says how many days its last 12 payments came before and after the day the rhythm gave (`early`, `late`), and the least and the most of its last 6 amounts. Up to 4 days between the earliest and the latest it has its day (`exact`), else a window; amounts that differ make the next one "etwa". Start draws both (`decision-views.md`, "Start expects in spans"). "Wiederkehrend" shows the next day as before.

## Money in that is alone in its rhythm (#172, 2026-12-02)

A booking of money in that is the only one of its party in the rhythm after the last payment is the next payment of the run whatever its amount. Before, a month that paid much more than the one before, a bonus, ended a salary: its amount was not near the last and did not come again, the month after was not near the old amount either, so the chain stopped and the run counted as ended two months later. On a copy of the owner's archive Start expected no salary for that reason. Money out keeps the rule of the near amount: a purchase of another size at a shop visited once a month is not the contract (`recurring::tests`, a salary with a bonus month, spending that jumps once).

## Measured on 2026-11-27

`recurring::tests` with invented bookings: monthly with its next day and its year, quarterly and yearly a few days late, a changed amount and a price that jumps by 70 % and stays, a bill that differs every month, a missed month with a one-off bill between, one that stopped, a salary, purchases every few days, two contracts of one party, a move between own accounts, ended by the last statement and not by today, the owner's no.

A copy of the owner's archive, counts only (`examples/measure/` with `--reader recurring`, the counts and a sample with names in `measurements/private/`):

| What | Count |
|---|---|
| Found | 44 |
| monthly out / in | 29 / 4 |
| quarterly out / in | 6 / 1 |
| yearly out / in | 2 / 2 |
| Ended | 39 |
| With a changed amount | 8 |

The first version (groups of near amounts, three of four gaps in the rhythm) found 18. It lost every payment whose price jumped by more than a fifth and every long run with a few odd gaps; the chains found 44.

Most are ended because the main account of the archive has 38 to 47 bookings a month until July 2026 and 2 to 12 a month in the statements of August to October: the payments do not run over it any more. That is the archive, not the rule.

**Open:** the sample checked by the owner (`measurements/private/recurring-sample.json`), asked when the owner is back.

## "Ist keine" is stored by a code (#190, 2026-12-07)

`recurring_none` names the rhythm by `monthly`, `quarterly` or `yearly` (`Rhythm::code`), no longer by the word the window shows, so a changed word brings back no payment the owner said is none. Migration 42 rewrote the rows kept by the word. The window still sends the word to the command, which reads it with `Rhythm::from_name`.

A payment after two missed ones begins a new run: a chain links payments one rhythm or one missed rhythm apart only, so the window of a run never grows by months. `recurring::tests::a_payment_after_two_missed_begins_a_new_run_and_widens_no_window` proves it.

## Regular moves between own accounts (#219, 2026-12-22)

`recurring::moves::regular_moves` finds the moves from one own account to another that keep a rhythm, by the same rules as a recurring payment, and only those that go out. They count in what Start expects and stand in no list: "Wiederkehrend" stays the payments to others, a move costs nothing.
