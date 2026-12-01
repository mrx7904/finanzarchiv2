# #99 Papers without money have kinds of their own

**Goal:** A certificate of the payroll, a delivery note or confirmation of an order, a notice of an office and a contract or letter of an insurance are recognised as such, filed without a question and found under their kind in Dokumente.
**Requirements**: FA-14, FA-21 · **Depends on**: #10, #17

Asked by the owner on 2026-12-01 ("Vielleicht sollten auch noch ein paar Dokumentarten dazukommen") after the first archive read by the new build: 25 documents waited in "Prüfen" only because their kind was unclear, among them certificates of the wage tax, notices to the social insurance, a letter of the health fund and a transfer the bank confirmed, and a delivery note was taken for an invoice. The owner chose all four kinds offered: "Lohnunterlagen", "Lieferschein / Bestellung", "Bescheid / Behörde", "Vertrag / Versicherung".

## Done when

- [x] Four kinds beside the five: `payroll` "Lohnunterlage", `delivery` "Lieferschein oder Bestellung", `notice` "Bescheid", `contract` "Vertrag oder Versicherung" (`kinds::Kind`, `Kind::label`).
- [x] Recognised by code: a payroll paper by its title before any other kind, since it carries the words of a payslip; a delivery note or confirmation by its title when it carries no invoice; a notice and a contract by two signals each like the other kinds. A transfer the bank confirms is a receipt.
- [x] A paper of the four kinds is filed by its kind alone: it has no values of money to check (`checks`, `Kind::paper`).
- [x] The model names them for a scan, the window names them, offers them in "Was ist das für ein Dokument?", in "Art ändern" of several documents and in the filter "Art" of Dokumente.
- [x] At the next start a document taken for another kind or left unclear finds its kind anew, unless the owner chose it (#85, `readers::read_outdated`).
- [x] Tests with invented heads of each paper.

## Evidence

Built, 2026-12-01. `kinds::tests::papers_without_money_have_kinds_of_their_own`, `describe.test.ts`. Counts of the checks in the commit.

Of the 25 that waited on the owner's archive, the papers whose text carries their title are recognised; forms that print only their values (several notices to the social insurance and certificates of the wage tax by the tax office's own layout) carry no title in their text and still ask once, where the owner answers with the new kind.

## Out of scope

- Values read from these papers, such as the wage tax of a year for "Steuern": #85 and #41.
- The strip of the months in Dokumente counts the new kinds with "Sonstiges".
