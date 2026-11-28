# #89 Start in four steps: the days around today on one line of time

**Goal:** Start says what waits and shows the days around today on one line of time, with the balance that was booked at the left of today and the balance that is expected at the right, and with more room the line reaches further back and ahead and says more about each day.
**Requirements**: FA-89 · **Depends on**: #84, #40, #34, #36, #63

The drafts are `Start13`, `Start1440`, `Start4K` and `Start5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). As of 0.7.0 Start is a sentence, the list "Als Nächstes", the documents filed in the last seven days and three figures of the year, in a column of at most 1,120 px (`src/start/Start.tsx`, #40). At 5120 × 1440 that column stands in the middle with about 2,000 px of nothing at each side (#84).

## What the owner asked for

On 2026-11-28, after #84 to #88 were cut: "wie siehts aus mit dem AI Chat und den restlichen Seiten?" Then, on the drafts:

- On a first draft that set Start from panels of the other views: "Achte darauf, dass die Seiten ihren Sinn behalten und sich nicht überschneiden, sondern gut miteinander integriert sind."
- On the second: "das sieht immer noch so aus als hättest du einfach die bestehenden Elemente kopiert. Das sollte schon zur jeweiligen Page passen."
- On the line of time: "bei Start bitte noch ein Feinschliff", and for the MacBook Air: "Das ist etwas zu unruhig." The draft `Start13` is the calmed one.

## What Start is for, and what it leaves to the other views

Start answers three questions in the present tense: what was since I last looked, what waits for me now, what comes next. It leads into the other views and repeats none of them.

| Belongs to Start | Belongs elsewhere, and Start only leads there |
|---|---|
| What waits, each with one button (#40) | Deciding a document: "Prüfen" |
| The balance of all accounts day by day around today, booked and expected | The year, the categories, the comparison to the year before: "Auswertungen" |
| The payments of these days, those that came and those that are due | The list of bookings and its filters: "Umsätze" |
| The documents on the day they came, and what the archive did with them | The archive and the detail of a document: Dokumente |

No chart of the year, no table of categories, no page of a document and no list of bookings stands on Start at any step.

## What each step shows

A step shows what the step below shows. The reach of the line is the room divided by the width of a day, so the numbers are those of the reference sizes.

| Step | Draft | The line of time | Beside and above it |
|---|---|---|---|
| S | `Start13` | 7 days back, 16 ahead. The balance only, three labelled lines, today as one marked column, two marks: the balance of today and the lowest expected one. | The sentence, the list "Als Nächstes" of #40, and "Die Tage um heute": a list from yesterday on with the payments and documents of each day. A dot only where a state is told (waits, overdue, money came in). |
| M | `Start1440` | 14 days back, 31 ahead, so the next salary is in sight. A band of the months, the weekends, the days ahead a shade darker. Under the balance two lanes: payments (those not yet booked dashed) and documents on the day they came (those expected dashed). | The sentence. Five figures of today: the balance, what goes out until the next salary, the lowest balance until then, what came since the last opening, the state of the intake. What waits as cards side by side. |
| L | `Start4K` | 31 days back, 45 ahead. A further lane: spending per day by category. Every entry has two lines: a payment its amount and its day or "in 3 Tagen", a document what the archive did with it. | The cards of what waits each carry two lines of what exactly is in question. |
| XL | `Start5K` | 45 days back, 66 ahead, so two salaries ahead are in sight. Spending per day as plain bars. | What waits and the figures stand as a column at the left, the line takes the whole height beside it. |

## Done when

- [ ] To verify first, and written into this file: what the core gives today for these days. The steps of #40 (`src/start/steps.ts` and its command), the balance per day of #36, the recurring payments with their rhythm and next day of #34, open and overdue invoices of #63, and for a document the day it came and what was done with it (`decisions`, the links of FA-27). A lane whose data is not there is left out of its step and named here, never drawn with made-up content.
- [ ] The core gives the days as the view shows them, as one command with its own type and nothing derived in the window: for a range of days the balance of all accounts at the end of each past day, the bookings of each day that are a recurring payment or income, the documents by the day they came with their state and one line of what the archive did, and the spending per day by category.
- [ ] The core gives what is expected, in a type of its own that cannot be taken for what is booked: for each day ahead the recurring payments of #34 that fall on it, and the balance that follows from them alone. No other spending is guessed. A test proves for a generated archive that the expected balance of the day of the next salary equals the balance of today plus the recurring payments between, to the cent, and that no expected value enters an evaluation, a sum of "Umsätze" or the chat.
- [ ] To decide with the owner before it is built: whether the archive may say that a document is expected ("Rechnung Internet, kommt meist um den 25."). It needs a rhythm per sender that no issue builds yet. Without the owner's word the lane of documents shows only what came.
- [ ] What is expected is drawn dashed and named "erwartet" or "steht noch aus" in every step, and the line of today parts it from what is booked. A screen reader hears the same words.
- [ ] The balance is a line of steps, since a balance changes on a day and does not glide. It has its axis with labelled lines (#84), the past has a soft area under it, the days ahead none.
- [ ] The reach follows the room, not the step alone: a day is at least 26 px wide at S and at least 38 px from M on, today stands at about a third of the width, and the days ahead always reach the next salary where one is known. A test gives widths and expects the days back and ahead.
- [ ] The entries of a lane never lie over each other: they are set in rows, and an entry that finds no row is drawn as a mark that says its text on hover and to a screen reader. A test places 40 generated entries on 10 days and proves that no two boxes overlap.
- [ ] Every entry leads on, with the arrow back (#58): a booked payment to its booking, a payment due to its recurring payment, a document to Dokumente or, while it waits, to "Prüfen", a bar of spending to the bookings of that day, a figure of today to the view it belongs to.
- [ ] What waits is the list of #40 with every kind of step it has and the same buttons (FA-43). None is lost and none is added by this issue but "Rechnung ist überfällig" (#63) and "Betrag hat sich geändert" (#34) where those issues give them.
- [ ] The three figures of the year of 0.7.0 leave Start. FA-43 says so, and "Auswertungen" is one step away in the sidebar.
- [ ] `Start13` is built as calm as it is drawn: three lines in the chart, no band of months, no shade for weekends or the days ahead, two marks, a dot in the list only where a state is told. The check of the views counts the lines and the marks.
- [ ] An archive without a statement shows no line and says in one sentence that a statement gives the balance, with the button that adds one. An archive without a recurring payment shows the past and nothing ahead. With nothing waiting the sentence says so and the cards are left out.
- [ ] The line can be walked by the keyboard day by day, and each day says its date, its balance and its entries in one sentence. The colors are those of #84: green for money that came in, red for what is overdue, yellow for what waits or changed.
- [ ] Measured on a copy of the owner's archive, counts and times only: the command for 112 days answers in under 100 ms, and Start is drawn within 300 ms after the window opens.
- [ ] `npm run check:views` opens Start at the eight sizes of #84 in light and dark with 0 findings, compares at the four reference sizes the days back and ahead and the lanes with the table above, and fails on two entries that overlap.
- [ ] `knowledge/decision-views.md` says what Start is for and what it leaves to the other views, as the table above.
- [ ] Seen by the owner on the real archive on the MacBook Air and on the largest screen: the balance of today is the one "Konten" shows, and a payment due leads to its recurring payment.

## Out of scope

- Guessing spending that does not recur, or a forecast of the balance beyond the recurring payments: not planned.
- A reminder or a notice of the system for a payment due or an invoice overdue: an issue of its own if the owner asks.
- The chat in its four steps: #90.
- Steps of their own for "Prüfen", Konten and Steuern: cut after the owner has used Start and the chat.
