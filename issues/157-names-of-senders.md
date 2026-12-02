# #157 A sender is named as a person would, not by an address or a label

**Goal:** No filed document is named by the owner's street, by a shop's address, by a label or by letters a PDF set twice.
**Requirements**: FA-16, FA-23, FA-36 · **Depends on**: #110, #118, #154, #155

On the owner's word on 2026-12-02 ("Erledigt, prüfe weiter"), the names of the owner's filed documents were looked through. The shapes here are invented.

## Required

1. **The owner's address in two columns.** The lines of the recipient reach the postcode also when a line of the other column stands between the owner's name and the street ("Max Muster" / "Rechnungsdatum 11.03.2027" / "Musterweg 4" / "12345 Musterstadt Bestell-Nr. …"): the address is never the sender.
2. **A firm at the head with a long name.** A line that ends in a legal form may have up to nine words ("Beispiel Goldschmiede und Uhren seit 1901 GmbH • Musterstraße 4 • …"); without one, six stay the limit.
3. **Letters set twice.** A document whose PDF set syllables twice ("BeispielReReich", "TeTel.", "Rechnungsnr.r.") is read with them once, as a split one is read mended (#155): a capital with its small letter repeated at once, and a letter with its point repeated at once, are one. Only a document with three such words or more is read so.
4. **A label is no payee.** "Händler-Transaktions-ID:" of a PayPal mail is no line of the seller: a label is followed by a space, a colon or the end, not by a hyphen.
5. **"Factura" is a title.** The Spanish word for an invoice heads it and names no sender, as "Rechnung", "Invoice" and "Receipt" do not. With it: a date written "06-05-2027" is read day first, a street with its number after a comma ("Via Esempio, 12") is an address, "Contactos" and "Contact" are labels like "Kontakt", "NIF" and "CIF" label a code.
6. **Read again.** The readers' version goes up; a filed document follows its template with the new sender, a name the owner gave stays.

## Not done

- The Spanish invoice of a rented car names its sender only in its mail address and web address. After each line that is no name was refused, the next one stood in its place: a street, a label of contacts, a tax number, a line of its service. It keeps a poor sender until a reader takes a firm from an address of the web.

## Done when

- [x] Each of 1 to 5 has a test with invented values, failing on the code before.
- [x] `decision-names.md` carries the change.
- [x] The check passes; on a copy of the owner's archive every name that changes is looked at.

## Evidence

Built, 2026-12-02.

- The tests of 1 to 5 run on the code of `main` with only the tests added: 4 of 4 failed (the owner's address and the long firm share one test). The tests of the dashed date, the address after a comma and "NIF" were not run on `main`.
- On a copy of the owner's archive (`measure --reader checks`, counts only): 5 names changed and each was looked at: the owner's street, a doubled name, a shop's street with "Str.r." and a label gave way to the firm, the name set once, the shop without its street and the PayPal payee; the Spanish invoice got its date and keeps a poor sender (Not done). No document changed its state; one question which booking paid a document fewer.
