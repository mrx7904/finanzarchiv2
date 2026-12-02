# #150 A PayPal payment pairs with its own invoice

**Goal:** Each invoice pairs with one PayPal payment at most, by the values that count, and gets the booking of its payment.
**Requirements**: FA-36 · **Depends on**: #32

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- One invoice was paired with two PayPal mails of the same amount.
- Pairing read the first stored value of a field, not the owner's correction; orders did the same.
- A seller's invoice did not get the PayPal booking when the mail was linked after pairing; invoice and receipt competed for one booking.
- A twin the owner had worked on was deleted.
- Short folded names matched inside others ("hm" in "schmidt").

## Done when

- [ ] A paired invoice is not offered again; pairs can be undone.
- [ ] `checks::chosen` for every field of pairing and orders.
- [ ] A paired receipt and its invoice share the booking.
- [ ] A twin with the owner's work is kept.
- [ ] Names match by word.
- [ ] Tests.

## Evidence

Open.
