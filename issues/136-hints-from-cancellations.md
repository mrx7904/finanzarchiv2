# #136 A cancellation hint needs a cancellation

**Goal:** The hint "noch gezahlt nach der Kündigung" comes from a letter that cancels, once per contract, dated by the value that counts.
**Requirements**: FA-42 · **Depends on**: #42

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- Any document of a party that printed "Kündigungsfrist" counted as a cancellation, so each invoice made its own hint.
- The day of the cancellation came from the first reader's value, not the owner's correction.
- Hints looked only at the party's category, not a category set on the bookings.

## Done when

- [x] Only words that cancel count, invoices and receipts are no cancellation, one hint per run.
- [x] The day is `checks::chosen`.
- [x] The category is the bookings' own where set.
- [x] Tests.

## Evidence

Built, 2026-12-02. `hints::tests::an_invoice_that_names_its_notice_period_is_no_cancellation`; the existing test of a cancellation still finds its hint. Counts of the check in the commit.
