# #98 One shop is one party, a reference is none

**Goal:** The card payments at the stores of one shop are one party in "Partner", whatever store number, card word or thanks the bank prints around the name, and a bank's reference never becomes a party.
**Requirements**: FA-30, FA-46 · **Depends on**: #25, #43, #66

Seen by the owner on 2026-12-01 in "Partner": the stores of one fast-food chain stood seven times (and ten spellings in all), a discounter six times, a filling station and two burger chains twice. A card payment carries the store's number before or after the name ("01126 SHOP", "VISA SHOP 00626"), a thanks with a number ("SHOP SAGT DANKE 035041") or "STATION" with a number, and `parties::fold` compared the letters of all of it. On the same copy of the archive 30 parties were the end-to-end references of PayPal bookings ("EREF: 104 …"): a purpose without the payee's name ran on from "Ihr Einkauf bei" into the references, and `payee_of` took them as the payee.

## Done when

- [x] Folding leaves out a card word before the name, a store number of three or more figures before or after it, a thanks and a trailing "station"; a short number, a number alone and a word with figures stay (`parties::shop_name`).
- [x] The spellings read before are folded again once at each start, and the parties that now fold alike are merged into the one the owner gave a category, else the one with the most bookings; a party the owner parted keeps its spellings; each merge is a correction "Rückgängig" takes back (`parties::refold`).
- [x] A payee stops at the SEPA references, a purpose without a name gives none, a reference folds to nothing, and a booking once given a reference as its payee goes back to its other side at start.
- [x] Tests with invented shops prove each.

## Evidence

Built, 2026-12-01. `parties::tests` (folding, refold, the reference), `categorize::tests::a_booking_of_paypal_belongs_to_its_payee`. Folded on a read-only copy of the owner's archive before the change: 16 groups of spellings fold together, each one shop; the references were the only false group, and are now none. Counts of the checks in the commit.

## Out of scope

- Merging different stores of one brand that print different names, such as franchise markets under their owner's name: the owner merges them in "Partner".
