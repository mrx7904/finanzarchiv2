# #91 Konten in four steps: every account against the bank, month by month

**Goal:** Konten answers at a glance whether the accounts agree with the bank and whether their statements are complete, each account as a row of months with its balance above them, and with more room the months reach further back and the view says why a statement does not agree and what moved between the owner's own accounts.
**Requirements**: FA-91 · **Depends on**: #84, #48, #22, #23, #36, #58

The drafts are `Konten13`, `Konten1440`, `Konten4K` and `Konten5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). As of 0.7.0 Konten is the sum of all accounts as one large figure, a list of the accounts with balance and a word on the bank, and the row "Wiederkehrend", in one column (`src/money/Accounts.tsx`, #48). The balance against the bank is #22, the moves between own accounts #23, the balance per day #36. This issue shows what those hold and adds no rule of its own to them.

## What the owner asked for

On 2026-11-28, after Start and the chat: "Jetzt noch Konten und Steuern entwerfen." Then on the drafts:

- "Nochmal ein Feinschliff bitte."
- "mir gefallen die Lücken am unteren Bildschirm nicht und bei 13 Zoll musst du bitte nochmal schärfer nachschleifen."

Two rules follow from that for this view and for #92, beyond those of #84:

1. **No gap at the bottom.** At a reference size every column of the view reaches the lower edge. A table shares the height among its rows, between a least and a greatest height, and shows more rows where there are more.
2. **The smallest step is the sharpest.** At S a row carries the name and one state, a dot stands for "agrees" and words only for what does not, and a legend is one line.

## What Konten is for

Konten answers two questions: do my accounts agree with the bank, and are their statements complete. The balance over the year belongs to "Auswertungen", the days around today to Start (#89), the bookings to "Umsätze". Konten shows the balance only as the line of what stood at the end of each statement, which is exactly what is checked against the bank.

## What each step shows

A step shows what the step below shows.

| Step | Draft | The accounts | Beside them |
|---|---|---|---|
| S | `Konten13` | The sum of all accounts and how many agree with the bank. Each account one row: name, one state, twelve months as fields with the balance at the end of each statement as a fine line of steps above them, the balance. One line of legend, the row "Wiederkehrend". | The chosen account statement by statement: the month, the balance at its end, and a dot where it agrees or the difference where it does not. |
| M | `Konten1440` | 24 months. Each row also says how often its statement comes. Under the accounts "Was den Konten fehlt": every statement that is missing or does not agree, each with the button that settles it. | The statements as a full table: period, count of bookings, balance at the start, what the bank prints, balance at the end, against the bank. A month without a statement stands in its place in red. |
| L | `Konten4K` | Five years. | "Warum der Oktober nicht stimmt": from the balance at the start over what came and what went to the balance computed, against what the bank prints, with the page and the marked line that was not read. Under it "Zwischen den eigenen Konten": the moves of the year by pair of accounts. |
| XL | `Konten5K` | Five years. | The same as four columns side by side. |

A field is one of four: the statement is there and agrees, it is there and differs (yellow), it is missing (a red outline), or the account is kept without statements (a darker field, #68).

## Done when

- [x] To verify first, and written into this file: what the core gives today. For each account its statements with period, count, opening and closing balance and the balance the bank prints (#22, `knowledge/decision-statements.md`), whether a gap between two statements is found and how (#40 names "a statement missing in an account"), the pairs of moves (#23), and for a statement that differs whether the core knows which line was not read. What the core does not know is left out of its step and named here, never drawn with made-up content.
- [x] The core gives the months of an account as the view shows them, as one command with its own type and nothing derived in the window: for a range of months and each account the state of each month (agrees, differs, missing, kept without statements, before the account began) and the balance at the end of its statement. An account whose statement covers a quarter gives one state for its three months. A test with generated statements proves each state, the quarter, a statement that starts in the middle of a month, and that a month before the first statement of an account is none of the four.
- [x] "Fehlt" is said only where the account's own rhythm expects a statement: a month between two statements of an account that comes monthly, a quarter after the last one of an account that comes quarterly. The month that is still running is never missing. A test covers both rhythms and the running month.
- [x] The line above the fields is drawn from the closing balances the statements carry, as steps, and never from a balance the core computed between them. A month without a statement leaves the line open.
- [x] The reach follows the room: twelve months at S, 24 at M, 60 at L and XL, a field at least 14 px wide, the years set apart by a wider gap. A test gives widths and expects the months.
- [x] The table of statements shares the height among its rows, between 30 and 90 px, and shows as many statements as fit at the least height, the newest first. The rest scrolls. A test gives heights and expects the count and the row height.
- [ ] The reckoning of a statement that differs comes from the core to the cent: balance at the start, what came, what went, the balance computed, what the bank prints, the difference. A test proves that the lines sum. The page with the marked line is shown only where the core knows the line (FA-15), drawn by the piece of #57, asked from the core at the width it is shown (#55).
- [x] "Zwischen den eigenen Konten" lists for the chosen year each pair of accounts with direction, count and sum, from the pairs of #23, and says how many pairs are unsure. A test proves that the sums equal the moves "Auswertungen" leaves out (`knowledge/decision-evaluations.md`).
- [ ] Every part leads on, with the arrow back (#58): a field to its statement in Dokumente, a row of the table to the bookings of that statement in "Umsätze", "Auszug hinzufügen" to the import with the account and the month set, a statement that differs to "Prüfen", a pair of moves to its bookings, "Wiederkehrend" to its page (#52).
- [x] Nothing of 0.7.0 is lost: "Kontoauszug importieren" and "Alle Umsätze" in the top bar, the sum of all accounts, an account "ohne Startsaldo", the empty state "Noch keine Konten".
- [ ] With one account the rows take the height of one and the rest of the column goes to "Was den Konten fehlt" and the statements. With more than six accounts the rows keep a least height and the list scrolls. With no statement that differs and none missing, "Was den Konten fehlt" says so in one line and "Warum … nicht stimmt" is left out, its room going to the moves.
- [x] The two rules above hold and are checked: at the four reference sizes no column ends more than 24 px above the lower edge of the view, and `Konten13` shows per account one line of state and no second line.
- [ ] Each account says to a screen reader its balance, its state and how many of the months shown are missing or differ, in one sentence. The fields are reached by the keyboard month by month. Red, yellow and green are those of #84, and a state is never told by color alone: a missing month has an outline, a differing one a fill.
- [ ] Measured on a copy of the owner's archive, counts and times only: the command for 60 months of all accounts answers in under 100 ms.
- [x] `npm run check:views` opens Konten at the eight sizes of #84 in light and dark with 0 findings, with four accounts of which one differs, one misses a quarter and one is kept without statements, and compares at the four reference sizes the months and the blocks with the table above.
- [x] `knowledge/decision-views.md` gains the two rules above for every view with steps, and says what Konten is for.
- [ ] Seen by the owner on the real archive on the MacBook Air and on the largest screen: every account stands with the state the owner knows from the bank, and a missing statement leads to its import.

## Evidence

Built, 2026-12-01.

What the core gave, verified first: each statement with its period, opening and closing balance and the bookings that carry it (#22); the findings of an account, among them "a statement missing between two others" from a later start or another opening balance (#40, `accounts::findings`); the pairs of moves (#23); no knowledge of which line of a differing statement was not read. So the page with the marked line of "Warum … nicht stimmt" is left out.

- The core: `src-tauri/src/account_months.rs` and the commands `account_months`, `account_statements`, `account_pairs` (`commands/konten.rs`). `account_months::tests` (3): each of the five states, a statement from the 15th, a quarter for three months, a missing month between two statements, a missing quarter after the last one, the running month never missing, an account kept without statements, the line from the closing balances; the reckoning sums to its difference; the moves by pair equal what "Auswertungen" leaves out, one without its other half counted as unsure.
- The window: `src/money/Accounts.tsx` by step, `src/money/konten.ts` with its tests (the months at and below 14 px a field, the rows of the table between 30 and 90 px). Seen in Chromium at 1280 × 832, 2560 × 1440, 3840 × 2160 and 5120 × 1440 with four invented accounts: the fields, the yellow and the outlined months, the table filling its column.
- `npm run check:views` compares blocks and months at the reference sizes, fails on a column more than 24 px short of the bottom and on a second line at S (two new plants).

In part, named here: a field leads to its statement in Dokumente and a statement that differs to "Prüfen"; since 2026-12-01 a row of the table opens the bookings of its statement in "Umsätze" (the account and the period of the statement) and a pair of moves exactly its own bookings (`Pair::bookings`, held by `account_months::tests`). "Auszug hinzufügen" still opens the import without setting the account and the month, since the import has no such place yet. The fields are reached by Tab one by one rather than moved through by the arrows. Open: the measurement on a copy of the owner's archive, "Seen by the owner".

## Out of scope

- An account without statements and its opening balance: #68. This issue shows such an account, it does not make one.
- Finding the line a statement lacks where the core does not know it yet: an issue of its own, cut when the first real statement differs.
- The balance day by day and the comparison of accounts over the year: "Auswertungen", #86.
- Steuern in its four steps: #92.
