# #121 Retailers and electronics get a category of their own

**Goal:** Amazon and the shops for electronics no longer fill "Sonstige Ausgaben". A spending category "Einkäufe und Elektronik" takes them, and "Sonstige Ausgaben" holds only what fits nowhere.
**Requirements**: FA-30 · **Depends on**: #116

Asked by the owner on 2026-12-01, who still saw a large sum under "Sonstige Ausgaben". On a read-only copy of the archive most of "Sonstige Ausgaben" of the year was Amazon (by rule since #111, #116 kept it), much of the rest shops for electronics, and a few shops the small model put there although a category fits. The list of categories had no place for a retailer with mixed goods or for electronics. Asked where they should go, the owner chose a category of their own.

## Done when

- [x] "Einkäufe und Elektronik" stands after "Kleidung" in a new archive and is added once to an archive of before, never again once the owner renamed or removed it.
- [x] The rule words of retailers and electronics point to it, with Galaxus, Digitec, MediaMarktSaturn's online shop, Otto, Alternate and Mindfactory; the parties move at the next start, the owner's choice never.
- [x] The hint of "Sonstige Ausgaben" names no shop, the question sends retailers and electronics to the new category, and the parties the model put in "Sonstige Ausgaben" are asked once more.
- [x] A few general words more: Steam's domain, the Czech word for a fare, Asian grocers, WH Smith. No merchant that only the owner's bookings name.
- [x] Tests with invented or well-known names.

## Evidence

Built, 2026-12-01. `parties::tests::an_archive_of_before_gets_the_category_of_shopping_once_after_clothes`, `categorize::tests::rules_find_a_word_spelled_without_umlauts_or_torn_by_a_space` (the retailers, Steam's domain, the fare, the grocer, the newsagent), `other_spending_is_the_models_last_choice`. On the copy, without the model: 14 parties changed by rule, nothing of the year left in "Sonstige Ausgaben" before the model answers, 82 parties wait to be asked again. Counts of the checks in the commit.

## Out of scope

- An Amazon booking by the items of its invoice: few are linked to one.
- What the model answers when asked again: it runs in the owner's app, 40 parties a pass.
