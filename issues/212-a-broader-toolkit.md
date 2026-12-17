# #212 The chat's toolkit becomes broader, and its set can tell

**Goal:** The chat answers what an owner asks of a household's archive, over any period and by amount, count and day, and the measurement shows where it cannot.
**Requirements**: FA-101, FA-103 · **Depends on**: #200, #209

Found on 2026-12-17 by an audit the owner asked for ("Bitte vermeide Benchmaxing, das Modell sollte so breit wie möglich sein und das Toolkit nicht die Testdaten auswendig können"). The audit read the whole toolkit, the set and the corpus. No name and no amount of the corpus stands in the code. What was shaped to the set in words was removed in #209. What is missing stands here.

## What the toolkit cannot do

1. **A period is one year or one month** (`Span` in `chat/lookups/money.rs`). No quarter, no "seit März", no summer, not several years, not all time, though the instructions name the quarter. `evaluations::Period::of_months` and `bookings::Filter` already take a range.
2. **`buchungen` needs words** and filters by nothing but year and month. No "über 500 €", no latest bookings, no account, category or direction. "Wie oft" and "wann zuletzt" depend on the model counting.
3. **Parts where the whole was asked.** Running payments and open invoices come without their sum, the largest only for spending and never for income, the balance only as the last one known. `recurring::sums` and `balances::total_on` exist.
4. **"None" is told as "not found".** Where no invoice is open, the chat says it found nothing (`Underway::weigh`). That is a fact of the archive and not a gap.
5. **`vergleich` takes the first match** and is silent about a second party of the same words.
6. **A call written as text is read only for `ablehnen` and `rueckfrage`,** and only with its brackets. A small model writes other lookups so too, and "ablehnen" alone.
7. **Only amounts are checked.** A count is not: a model told of 160 bookings where the lookups had found no such number. The sign is left out: a month whose refunds exceed its spending was told as spending.

## What the set cannot tell

1. On the corpus `regelmaessig`, `steuern`, `offene_rechnungen`, `sparhinweise`, `umbuchungen`, `buchungen` and `rueckfrage` are needed by no question or were never called.
2. 2025 holds one booking in the corpus, so a follow-up that loses its category still gives the right amount.
3. The set is asked on the real day. From 2027 the same corpus measures something else.
4. The judge takes any text without an amount for a refusal, ignores "mehr" and "weniger", and takes a figure as right when it stands among others.
5. The questions speak in the words of the tools.

## Required

1. The lookups of money, `vergleich` and `verlauf` take a range from a month to a month, with quarters, "seit" and all time reckoned by code. The year a chat is held to, the "Aufstellung" and the kept steps follow.
2. `buchungen` works without words, takes a lowest and a highest amount, account, category and direction, and always gives count, sum, first and last day.
3. The gaps 3 to 7 above are closed.
4. The set has a fixed day, a main year that is not the running one, a full year before it and parties with names alike. The judge refuses what "What the set cannot tell" names.
5. A second set is written by someone who knows neither the toolkit nor the first, asked once per change and never tuned to (`knowledge/conventions.md`, "Breadth before scores").

## Done when

- [x] Tests for each of 1 to 3 on invented archives, with a range over the turn of a year among them. (`chat::lookups::tests::span`, 14 tests with `a_range_over_the_turn_of_a_year_sums_as_its_four_months` and `the_course_over_the_turn_of_a_year_and_its_aufstellung_agree_to_the_cent`; `booked` 7, `wholes` 9, `none` 9, `sign` 7, `compared` 2; `chat::tests::{periods,counts,none,written,tools}`.)
- [x] The judge has a test for each lax case, seen failing on the judge before. (`examples/measure/chat/tests/judge.rs`, 8 of its tests seen failing on the old rules, `d30d40a`.)
- [x] Both sets are asked with the model of each size of memory, before and after, and the table stands in `knowledge/decision-chat.md`. In part: 8 GB with `qwen3.5:4b`, the held-out set 17 → 31 of 33, the generated set after only (60 of 69) by the owner's decision "Nur blindes Set"; the table stands in "The chat with a broader toolkit (#212)". 16 GB with `gemma4:12b-it-qat` on the owner's PC on 2026-12-17, run by #213 at "Knapp", whose request is this issue's byte for byte: the held-out set 21 → 29 of 33, the generated set after only 63 of 69, the owner's copy 61 of 70.
- [x] `knowledge/decision-chat.md`, "The lookups", says what a period is now. ("A period (#212)" and the table of the lookups.)
- [x] The check passes: `node scripts/check.mjs`. (1395 files, 0 errors; cargo 1178 tests, vitest 438.)

## Built

On 2026-12-17 on the Mac, on the branch `feat/212-a-broader-toolkit`:

1. A fixed day, the chat corpus `fixtures/chat`, a set with a past main year and the questions `breit.*`, and a judge that refuses the lax cases (`d30d40a`). The held-out set written blind and checked by a second writer (`d967552`), asked before (`1139560`).
2. A period from a month to a month, with quarters, "seit" and all time reckoned by code (`61e8eac`, `88ef562`).
3. `buchungen` without words, by amount, account, category and direction, with count, sum, first and last day (`cae3672`).
4. The whole where the whole was asked, none as a fact, written calls, `vergleich` naming every match, counts and the minus checked (`2fb5f19`, `0442836`).
5. Measured after on both sets (`3d5cf0e`): held-out 17 → 31 of 33, the generated set 60 of 69.

**Open:** nothing of the runs; those with `gemma4:12b-it-qat` on the owner's PC were made by #213 on 2026-12-17.

## Out of scope

- Changes to the archive by the chat: #211.
- A lookup written for one question.
