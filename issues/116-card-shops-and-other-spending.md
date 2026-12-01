# #116 Card payments at a till belong to their shop, "Sonstige Ausgaben" is the last choice

**Goal:** Few bookings land in "Sonstige Ausgaben" that another category fits: card payments whose processor stands as the other side belong to the shop in the purpose, the rules find a trade word however a bank spells it, and the model chooses "Sonstige Ausgaben" last.
**Requirements**: FA-30 · **Depends on**: #111, #105

Asked by the owner on 2026-12-01: "Prüf mal bitte 'Sonstige Ausgaben' 2026, um zu verstehen warum diese keine Kategorie haben". On a read-only copy of the archive 146 bookings of 2026 (11.029 €) were in "Sonstige Ausgaben", all by the app. Three causes:

1. **Amazon** (71 bookings, 5.955 €): by rule since #111, the owner keeps it so.
2. **A card processor as the other side** (22 bookings, about 1.250 €): a card abroad is booked with "DZ BANK AG" as the other side and "<shop>/<town>/<country>/1 <day> / <time> Ortszeit" as the purpose; a card at some tills with "PAYONE GmbH" or only "Lastschrift aus Kartenzahlung". The app did not know these as payment services, and not the time of the place.
3. **The model** (about 49 bookings, 2.300 €) put restaurants, a cinema, bookshops, a ride service and a fresh market in "Sonstige Ausgaben". The rules missed some for the spelling: umlauts written out ("Dueruem"), a space torn into a word by the statement ("Filmp alast").

## Done when

- [x] "DZ BANK", "PAYONE", "Lastschrift aus Kartenzahlung" and other processors of card payments (Concardis, Nexi, Worldline, SumUp) are payment services; the shop at the till is the payee also with "<day> / <time> Ortszeit"; a payment service loses a category the model gave it before.
- [x] A rule compares with the umlauts written out on both sides, and a long word without an end of its own (7 letters at least) also inside the name without spaces.
- [x] More general words of a trade and well-known chains in the rules; words that are also surnames stay out ("burger", "hertz", "grill", "sixt" alone).
- [x] The question makes "Sonstige Ausgaben" the last choice, never for a restaurant, a snack bar, a cinema, a bookshop, a hotel, a ride or a food shop.
- [x] Once per archive the parties the model put in "Sonstige Ausgaben" that no rule knows are asked again (`categorize.other_asked_again`), never the owner's choice.
- [x] Tests with invented names; the first three fail without the change.

## Evidence

Built, 2026-12-01. `categorize::tests::a_card_processor_is_a_payment_service_and_the_shop_its_payee`, `rules_find_a_word_spelled_without_umlauts_or_torn_by_a_space`, `a_payment_service_loses_the_category_the_model_gave_it`, `a_party_the_model_put_in_other_spending_is_asked_once_again_and_never_the_owners`, `other_spending_is_the_models_last_choice`. On the copy, without the model: 59 bookings moved to their shop, 22 parties changed by rule, 75 parties wait to be asked again; "Sonstige Ausgaben" 2026 from 141 to 71 bookings (Amazon, an electronics market, Apple), 48 bookings wait for the next pass. Counts of the checks in the commit.

## Out of scope

- A category of its own for Amazon, or one by the items of an Amazon invoice: only 4 of the 71 bookings are linked to an invoice.
- What the model answers when asked again: measured once the owner's app ran its pass.
