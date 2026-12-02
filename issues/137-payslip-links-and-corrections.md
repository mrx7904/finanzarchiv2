# #137 Corrections hold the links they should

**Goal:** Correcting a value of a document keeps its link when the link still holds, and a payslip of two employers in one month adds up.
**Requirements**: FA-29, FA-61, FA-85 · **Depends on**: #24, #61

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- Correcting the Netto of a payslip undid a link made on its Auszahlung, and correcting the Auszahlung checked nothing.
- A link held against the booking's whole amount, so an invoice paid together with others lost its link on any correction.
- Two payslips in one month, only one printing the Auszahlung, gave a false difference on "Gehalt".
- A link the owner chose that a correction released never came back, as the document's answered question kept the rules away; undoing the correction did not restore it.
- Answering a question did not check the document and the booking were still free; correcting a sender left the document's party.

## Done when

- [x] A payslip's link holds against Auszahlung, else Netto, in both places.
- [x] A link holds against its own part (`links.cents`).
- [x] "Gehalt" takes Auszahlung or Netto per payslip before summing.
- [x] Tests.
- [x] A correction that releases a link lets the document be looked at again, also after its undo, so the rules find the link again or ask.
- [x] An answer links only a free document to a free booking; a corrected sender clears the document's party.

## Evidence

Built, 2026-12-02. `corrections::tests::a_link_holds_against_its_own_part_and_a_payslip_against_its_payout` and `salary::tests::two_payslips_of_a_month_add_their_payout_or_their_netto`. The answer's check of a free document and the party of a corrected sender are not tested on their own. Counts of the check in the commit.
