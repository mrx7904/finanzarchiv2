# Decision: the evaluations count the bookings, once each

**Decided:** 2026-11-26 (#33, FA-37) · applies to `src-tauri/src/evaluations.rs`, `src-tauri/src/commands/evaluations.rs`. Since #112 every figure is of a period of whole months, a year being its twelve (see "Years and periods" below).

## Decision

- **The bookings are the money.** A year's income and spending come from the bookings of its days, nothing from the documents, so an invoice and the booking that paid it never count twice.
- **Once each.** A booking replaced by its CSV twin (#21) does not count, nor does a move between own accounts (#23, an active row of `booking_pairs`, made halves included).
- **A depot kept by hand (#160):** a deposit is a move like every other (`hand::move_to` by the owner, `move.always:1` by the rule of "Künftig immer"), so it counts in no category of money out, also when its party carries "Sparen und Anlegen", and it is no recurring payment. A change of the depot's value is no booking and so neither income nor spending. In the bridge from balance to balance it stands in "Abweichung zur Bank", the step for what the bookings cannot explain, so the steps still reach the last balance.
- **A depot proposes its deposits (#206):** until the owner answers "Einzahlung?" at the depot, a debit into it is an ordinary booking and counts as spending, in the owner's archive under "Sparen und Anlegen" from its party, while the depot's value stands in the bridge as "Abweichung zur Bank" (`depot::never_counted`). So the depot proposes every booking out whose category says saving or investing, or whose payee was moved into it once (`decision-statements.md`, "A depot finds its deposits"), and the "Ja" makes the move. Tests with a depot of a first value, two deposits and three values prove that no sum of `evaluations`, no figure and no day of Start, no recurring payment, no savings hint and no lookup of the chat counts a value, a change of value or a deposit that is a move as money in or out, and that a moved booking with "Sparen und Anlegen" from its party counts in no category.
- **The side of a booking** is its direction, with one turn: money in with a category of spending (its own or its party's) is a refund and lowers that category, money out with a category of income lowers that income (`evaluations::side_of`). It counts in the year the money moved. Without a category, money in is income and money out is spending.
- **By month, by category and by party**, each with its count of bookings, the larger first and the one without a name ("Ohne Kategorie", "Ohne Partei") last. The year before comes with it, so a year compares with the last.
- **A party opens its bookings** (#65): "Größte Empfänger" and "Einnahmen von" jump to Umsätze with the year, the side as direction and the party (`BookingFilter.party`, 0 for "Ohne Partei"), which gives the bookings of its sum to the cent (`commands::money::tests`).
- **Amounts to the window** as whole cents (`i32`) for the charts and as German text for reading, never as a float (`decision-money` of the stack).

## Measured

`evaluations::tests` with invented bookings: a salary, a purchase, its refund, a booking of unknown party, a move between two own accounts, a booking replaced by its CSV twin, a booking of the year before.

On a copy of the owner's archive, counts only (2026-11-26): for each of the seven years 2020 to 2026 income minus spending equals the plain sum of the bookings that count (1,730 bookings in all), and 194 halves of moves are left out. Every booking of spending falls into "Ohne Kategorie": no party of the owner has a category yet.

# The look of Auswertungen (#37)

**Decided:** 2026-11-27 by Fable 5.2 on the owner's behalf (the owner was away and asked for that), the owner can change it · applies to `src/evaluations/charts.tsx` and the view of #38

Three variants were drawn at real size in light and dark with invented numbers (`src/showcase/Evaluations.tsx`, the page "Auswertungen" of the showcase):

| Variant | What it was |
|---|---|
| **A Graphit** | rule 12 to the letter: money in in the ink, money out in a light gray, categories gray, the chosen mark in the accent; one column of sections |
| B Eine Farbe je Reihe | the first two hues of the validated dataviz palette, blue money in and orange money out, categories in blue (validated: all checks pass on #ffffff and #18181b) |
| C Wie 1.0 | the tiles and cards of 1.0's dashboard in Graphit |

**Picked: A**, with three changes: the savings rate under the balance ("36 % der Einnahmen, Januar bis Oktober") instead of a fourth tile; the bars of money out one step lighter in dark (`#52525b`); the line of the balances in the ink, 2 px, with the amount at its start beside its day as at its end.

Why, in short: A belongs to the rest of the app, which has no accent color and color only for a state; black against light gray separates money in and out as clearly as blue against orange. B's orange reads like the amber and red of the states, the "zu bunt" of 1.0. C boxes every section and makes the key figures smaller. A keeps the form "Overview" and its three figures are the largest things on the page.

The chart rules hold for every chart: plain HTML and SVG without a library, one y scale per chart, thin marks with 4 px round ends at the baseline and a 2 px gap, a missing month as "fehlt", text at its size at every width, the value of every mark on hover (since #104 a tip on hover and on focus with the figure of the comparison, `decision-views.md`), and a year compared with the same months of the year before.

# The four steps of Auswertungen (#86)

**Decided:** 2026-12-01 · applies to `src-tauri/src/evaluations/steps.rs`, the commands `evaluation_steps` and `balance_days`, and `src/evaluations/Overview.tsx`. It takes the place of the one column of sections of #37 and #38. The pieces are those of #84 (`decision-views.md`), the steps those of the drafts `Ausw13` to `Ausw5K`.

- **One command for the steps of a year** (`evaluation_steps`): spending per month and per week by group, income per month and week, category by month, the bridge from balance to balance, the key figures against the same period of the year before, and the five last years with bookings up to the chosen one. A second (`balance_days`) gives the balance of every account and of all for each day between two days. The rules of what counts are those above.
- **Six groups for a chart**, the ramp of #84: the five largest categories of spending with a name, and "Übrige" for every other one and the spending without a category. A part of "Übrige" opens with `BookingFilter.exceptCategories`, the five categories of their own left out. The grid of category by month keeps every category, "Ohne Kategorie" included.
- **A week** is Monday to Sunday, the first and the last cut at the ends of the year, so every booking of the year falls into one week and the weeks sum to the months.
- **The same period** of the year before: to the last day of the year, in the running year to today, and the same month and day a year before (the 29 February as the 28th). Every change of the band and of "Wofür" compares that period.
- **The bridge** starts at the sum of all accounts at the end of the day before 1 January and ends at the end of the period. Its steps: the income, the spending of each category, the moves between own accounts on the accounts that count in the balance (those with an opening, from its day, so a move to an account without statements shows as money gone), and "Abweichung zur Bank" for what the bookings cannot explain, such as a balance the bank printed beside the counted one. So the steps always reach the last balance.
- **The key figures:** income, spending, what is left and the balance at S, the fixed costs (the spending of the bookings of recurring payments in the period, also of one ended since: it was fixed then, #135) from M, the spending without a document (as the filter "ohne Beleg" of #63 finds it) from L.
- **The window computes no sum.** It picks the months and weeks up to the end of the period, samples the balance at the end of each week for S and M, and writes a change as a percentage of the year before.
- **What stands at which step** is the table of #86; `npm run check:views` compares the blocks (`data-block`) at the four reference sizes and fails when the view scrolls there.

Left out of the draft, with the reason: the mean of a payee and its course (the core gives the sum and the count, the mean would be a figure of the window); the salary split into net, taxes and social insurance takes the fields the payslips give, as they are read (#85 reads them right). "Einnahmen von" of #65 stands at L under "Größte Empfänger", so no step lost it.

# Years and periods (#112)

**Decided:** 2026-12-01 on the owner's word ("mach bitte bei den Auswertungen anstelle der Jahresauswahl ein Dropdown mit den Jahren und einem Switch zu einer Zeitraumauswahl") · applies to `src-tauri/src/evaluations/period.rs`, the commands `evaluation_period`, `evaluation_steps` and `salary_period`, `src/evaluations/period.ts`, `Evaluations.tsx`, `Overview.tsx` and `Pages.tsx`.

- **One kind of period.** Every command of "Auswertungen" takes whole months, `from` and `to` as `YYYY-MM`, both included (`Period`). A year is the period of its twelve months, so there is one source of truth: `evaluations::year` is `evaluations::period` of January to December, `steps::of_year` is `steps::of_period` of the same. `evaluation_year(year)` became `evaluation_period(from, to)`, `salary_years()` became `salary_period(from, to)` (the payslip months within the period and their sums, null when none falls into it). A period that is no months, or runs backwards, is refused in German.
- **The period before** is as many months as the period holds, just before it (`Period::before`): for a year the year before, for November to January the August to October before. A running period ends today and compares to the same day as many months before, a day the month lacks as its last (`Period::before_end`); a period that is over compares to the last day of the period before. So a year compares exactly as #86 says (to the same day, the 29 February as the 28th), and a period of months the same way. The window writes "zu 2025" beside a year as before and "zum Zeitraum davor" beside a period; the heads of "Wofür" read "2026", "2025", "zu 2025" for a year and "Zeitraum", "Davor", "Änderung" for a period. Twelve months from January to December are the year, whichever control chose them.
- **The months, weeks and the grid** follow the period: one column per month, the weeks Monday to Sunday cut at the ends of the period, the bridge from the end of the day before its first day. A month label carries its year where the period runs over a year's end and a year or the period begins ("Nov 25", "Dez", "Jan 26"). Over twelve months a chart labels every n-th month. The row of a recurring payment shows the period's months, of a longer one its last twelve, so its dots keep their size. "Fünf Jahre nebeneinander" (XL) stays whole years up to the one the period ends in; the year of the chosen period is framed only when a year is chosen.
- **The controls in the top bar:** the dropdown of the years with bookings, newest first (`ChooseField`), and at the right end the switch "Zeitraum". Switched on, the dropdown gives way to two fields of months, "von" and "bis", with every month from January of the oldest year to the running month. The switch stands last so it stays under the pointer while the fields beside it change, and it ends where the panels end (#106). No button stands there, so rule 2 holds. The fields carry their label for a screen reader only (`labelHidden`), the value names them.
- **Two month fields, no presets.** Presets such as "Letzte 12 Monate", "Dieses Jahr bis heute" and "Vorjahr" were weighed: the last two are what the dropdown of the years already gives, so they would say one thing twice, and a third control would crowd the bar. The first time the switch is turned on it starts with the last twelve months up to the running one, which is the preset that matters, and the two fields then take any months. A first month after the last one moves the last one along, and the other way round, so the period never runs backwards.
- **The choice stays.** The switch and the months stay on the computer (`evaluations.period`, `evaluations.from`, `evaluations.to` in the layout storage, as the order of Dokumente does), a kept month no longer offered falls back to the last twelve. The year stays while the app runs (the place of the view, as before), so a restart opens the newest year.
- **"Gehalt"** follows the period: its months are those within it, its row of sums is that of the period ("Zeitraum" with the months as its title). "Spartipps" hangs on no period and has no controls.

Measured: `evaluations::steps::tests` (7), among them a period across the end of a year (November to January: three months, the weeks across the new year, the bridge and the comparison with August to October) and a period of one month (running to the 10th against the 10th before, then whole against the month before). `src/evaluations/period.test.ts` (5) for the months offered, the start, the order, the labels and the words.

## The evaluations add up across accounts and categories (#135, 2026-12-02)

Found in the bug hunt of the night:
- The bridge from one balance to the next counted the income and spending of accounts without an opening, or before it, which no balance counts, and showed them as "Abweichung zur Bank"; moves on an opening day were counted the same way. Both now count only the bookings the balances count (`IN_BALANCE`, the rule of `accounts::AFTER_OPENING` for every account).
- Without a group "Übrige" a spending of another category landed on the last named group: in the five years of XL, and on Start and in the periods for a category whose purchases and refunds net to zero. A rest group is made whenever any spending falls outside the named ones, and a past year's category the chosen period does not name goes to its rest group or to none.
- The fixed costs count the recurring payments of the period, also those ended since; the decision now says so.
- A failed load locked Auswertungen on an error page whose "Erneut versuchen" reloaded the whole window and whose failure never cleared; it loads again. "Übrig", "Kontostand" and "Ohne Beleg" lead nowhere and are no buttons; a line of one value has its dot on its point.

## A transfer for an invoice someone else paid counts by the invoice (#166, 2026-12-02)

**Decided:** 2026-12-02 with the owner (FA-97) · applies to `evaluations::PIECES`, used by `evaluations::period` and `evaluations::steps`

- **What left the owner counts, by what it paid for.** A transfer of the owner to a person who paid an invoice (a link with the rule `reimbursement`, `decision-payments.md`, "Paid by someone else") counts as spending in the category and under the party of the invoice, not of the person. The part of the gross the other person paid is no booking of the owner and counts nowhere.
- **How.** The sums no longer read the table `bookings` but `PIECES`: every booking with what no invoice took of it, and one row per part with the party of the invoice and no category of its own. A transfer given away whole leaves no row of its own. The total of a period is what it was, only categories and parties change.
- **The count of bookings** of a category or a party counts a part as one, so a transfer split over two invoices counts twice there and a transfer with a rest counts once more in the total.
- **Not changed:** the lists of bookings behind a figure (Umsätze, the filter of a category or a party, `chat` and its "Aufstellung", the days of Start, the hints) still take a booking whole by its own party. A figure of "Auswertungen" that holds such a transfer therefore leads to bookings whose sum differs by the parts. Recurring payments, balances and the bridge's moves are untouched: they never looked at a category.
- Tested with an invented case in `evaluations::tests`, not run in the session that wrote this.

## An invoice paid from an account without statements counts as spending (#167, 2026-12-02)

**Decided:** 2026-12-02, Required 7 of #167 · applies to `evaluations::PIECES`, `evaluations::steps::counted`

- **The one figure that is no booking.** An invoice the owner marks "Bezahlt über ein Konto ohne Auszüge" (`paid_outside`, `decision-payments.md`) was paid with the owner's money, but no booking of the archive carries it. `PIECES` holds a row for it: its gross as money out on the day of the invoice, with the party of the invoice and so that party's category, no account and a negative id. It counts in the months, the categories and the parties of `evaluations::period` and of the steps. After "Rückgängig" the row is gone.
- **Not in the balances.** The bridge from balance to balance counts only what the balances count (`IN_BALANCE`), and a row without an account is none of it, so the steps still reach the last balance. The spending of a period is therefore larger than what its bookings explain by these invoices.
- **Twice when the statements come.** Once the owner reads the statements of that account, the booking that paid the invoice counts as well. The decision then has to be taken back, the rules link the invoice. Nothing warns of it yet.
- **Not changed:** the lists of bookings behind a figure show no such invoice, since it is no booking. Tested with an invented case in `paid_outside::tests`, not run in the session that wrote this.

## Moves with one side in the archive count nowhere (#171, 2026-12-02)

**Decided:** 2026-12-02 by the owner's word on Required 5 and 6 of #171 · applies to `moves::find`; no query of the evaluations changed

- **What the owner saw.** In "Ausgaben je Monat, nach Kategorie" the income of two months was far too high. In one, a move through three own accounts counted once as income and once as spending, because a pair by amount made before the middle account was read kept its two halves from their real ones. In the other the peak was real income.
- **What counts no more.** Money from or to the owner's own full name without another half in the archive, and a payout of the PayPal balance to the bank, are moves (`move.own-name-alone:1`, `move.wallet:1`, `decision-statements.md`, "Moves found whole (#171)"). Each is a pair without `in_booking`, so the condition every sum already uses (no pair holds the booking) leaves it out of income and spending, of the categories, the parties and the hints, as it has left out `move.marked-alone:1` since #108.
- **The bridge still reaches the balance.** Its step of the moves sums every paired booking on the accounts that count, so a half alone shows there as money that came from or went to an account outside, and the booking stays in the balance of its own account.
- **Estimated before and after** on a copy of the owner's archive, by a script that ports the rules, since the session that wrote this ran no build (counts only): of 81 months with bookings 27 change; 56 bookings more count as moves, 51 of them money in and 5 money out; no booking that was a move counts again. The income and spending per month before and after, measured with the built app, are open.
- Tested with invented accounts in `moves::tests`, not run in the session that wrote this.

## The figures beside "Ausgaben" count what it counts (#190, 2026-12-07)

**Decided on the owner's behalf** while #178's findings were settled · applies to `evaluations::years`, `evaluations::steps::counted` and its figures

- **The years** with something that counts read `PIECES`, so a year with nothing but an invoice paid from an account without statements is one of the years, as its figures already were.
- **"Fixkosten" and "Ohne Beleg"** are summed from the same pieces as "Ausgaben", by its rules: no move, money in with a category of spending is a refund and lowers them, money out with a category of income lowers that income and is no spending. "Fixkosten" are the pieces of the bookings of recurring payments, "Ohne Beleg" the pieces whose booking has no linked document and was not marked as needing none, itself or by its party, as the filter "ohne Beleg" of "Umsätze" finds a booking. An invoice paid outside is a document and so never "Ohne Beleg". So neither figure can stand above "Ausgaben" for a reason "Ausgaben" does not know.

## A share and a change in percent are reckoned by the core, rounded once (#196, 2026-12-07, #197, 2026-12-14)

**Decided on the owner's behalf** by the session of part 2 of #196, and the rounding by the session of #197. The shares and the changes from the period before that Umsätze and Auswertungen show are reckoned in `src-tauri/src/shares.rs`, never in the window. Everything is reckoned in whole numbers: money is whole cents, and a share (`part × 100 / whole`, in whole percent) and a change (`(now − before) × 1 000 / |before|`, in tenths of a percent, grouped by points as German writes them) are each rounded once, a half up, from the exact fraction. There is no floating point step, so 2 900 of 20 000 is 15 %, where the floating point steps the window took first gave 14 (14,4999…). A change that rounds to nothing is "0 %" with the tone "same", from either side: a sign says the figure moved, and a minus before a zero says nothing the owner can read. The dev answers of the window reckon the same way.
