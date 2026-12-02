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

- [ ] A payslip's link holds against Auszahlung, else Netto, in both places.
- [ ] A link holds against its own part (`links.cents`).
- [ ] "Gehalt" takes Auszahlung or Netto per payslip before summing.
- [ ] Tests.
- [ ] A correction that releases a link lets the document be looked at again; its undo restores what it released.
- [ ] An answer links only a free document to a free booking; a corrected sender clears the document's party.

## Evidence

Open.
