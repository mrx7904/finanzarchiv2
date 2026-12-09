# Decision: taxes as assignments, the year paid, values per year from checked sources

**Decided:** 2026-11-27 (#41, FA-44), taken over from 1.0 (`decision-tax.md` there, 2026-10-31) with the owner's situation unchanged (2026-11-26) · applies to `src-tauri/src/taxes.rs`, `src-tauri/src/commands/taxes.rs`, the tables `tax_assignments` and `tax_profiles` (migration 0025)

## Decision

- **An assignment, not a copy.** A document or a booking gets at most one tax assignment: a category, the share used for work (1 to 100 %), what someone refunded, and for craftsmen the labour share. What counts is `(amount − refunded) × share`, for craftsmen the labour share only, never below zero, rounded to the cent (`taxes::counted`).
- **One payment, one assignment.** A booking whose linked document is assigned is refused, and the other way round ("Die Zahlung ist schon über ihren Beleg zugeordnet."). Changing an assignment replaces it.
- **The tax year is the year paid** (§ 11 EStG): for a document the day of the first booking linked to it (#24), else its invoice date with the note "Jahr nach Rechnungsdatum, keine Zahlung gefunden"; for a booking its day. The amount of a document is its gross that counts (`checks::chosen`).
- **Twenty categories in five groups**, as in 1.0, each with form and section as ELSTER shows them as headings ("Anlage N · Werbungskosten · Fortbildungskosten"), never a line number.
- **Values per year in one place** (`taxes::year_values`) with their source: 2025 and 2026 checked on 2026-10-31 in 1.0, 2023 and 2024 with the values of 2025 and saying so (`taken_from`). A year without values sums without lump sums: no Entfernungspauschale, no Homeoffice, no comparison with the Pauschbetrag.
- **The tax profile per year** holds what no document shows: kilometres and days to work, an own car or not, what the employer paid towards the way, days at home. The Entfernungspauschale follows the year's rates (2025: 0,30 € to km 20 and 0,38 € from km 21, 2026: 0,38 € from km 1), capped at 4.500 € without an own car, less the employer's support, never below zero. The Homeoffice-Pauschale is 6 € a day, at most 1.260 €.
- **Sums, no tax.** Werbungskosten are the documents and the two lump sums, compared with the Arbeitnehmer-Pauschbetrag (what they are above it). Erstausbildung is capped at 6.000 €. The § 35a reductions are 20 % of their sections, capped at 4.000 € and 1.200 €. No refund, no zumutbare Belastung, no tax rate.
- **Notes never block:** a year from the invoice date, a craftsman without a labour share, a donation above 300 € that needs a Zuwendungsbestätigung.
- **The owner's study:** the employer pays two thirds tax free (§ 3 Nr. 19 EStG), so the fee is assigned to "Fortbildung und Studium" with those two thirds as refunded, and only the own third counts.
- **Never presented as settled.** Every tax result carries `taxes::CHECK_NOTICE` ("Keine Steuerberatung, bitte alles selbst prüfen."), and the view shows it in one line.
- **To the window:** `tax_categories`, `tax_years`, `tax_year`, `assign_tax`, `unassign_tax`, `set_tax_profile`. The view "Steuern" is built with the frame (#44, #45), after `decision-views.md`.

Left out of 1.0 for now, each a later step when the owner asks: the proposals of a category by words, the export as a table, the travel of a part-time study and the meal allowances, the Kontoführungspauschale, refunds as bookings that lower a later year (#68 there is still open on that rule).

## Export (#69)

**Decided:** 2026-11-30 · applies to `src-tauri/src/export.rs`, `src-tauri/src/commands/export.rs`

- **One CSV for Excel and Numbers on a German system:** UTF-8 with a byte order mark (Excel opens umlauts right only with it), the semicolon as separator (Excel's separator where the comma is the decimal sign), amounts as `-1234,56` without a thousands sign, days as `31.12.2026`, lines ending in CRLF, a field with a separator, a quote or a line break in quotes with the quote doubled. The same form for every table.
- **The tax year** goes into a folder the owner picks: `Steuern <Jahr>.csv` with `CHECK_NOTICE` as its first line, one row per entry (section, ELSTER, day, party or sender, gross, counted, notes, file), a sum per section, the two lump sums and "Werbungskosten zusammen"; and a copy of every document of the year in a folder per section, named after the document. A booking without a document has no file.
- **Copied, never moved.** The export only reads the archive. A folder that is not empty is refused until the owner says "Trotzdem hineinschreiben"; a file of the same name there gets a number.
- **Lists** of Dokumente and Umsätze go out as the filters leave them: Dokumente by the ids the window shows, Umsätze by its filter, every booking, not only the rows loaded.
- **The core asks the system dialog**, the window sends no path. Nothing is sent anywhere.

## Measured on 2026-11-27

`taxes::tests` with invented invoices and bookings: share, refund and labour share, the owner's own third, the year paid against the invoice date, one assignment per payment, the lump sums of 1.0's check by hand (18 km × 150 days × 0,38 € less 120 € = 906,00 €, 60 days at home = 360,00 €), the two rates of 2025 and the cap without a car, a year without values, the § 35a reductions and their caps, a donation above 300 €, Erstausbildung capped, no line number in any category.

Nothing on the owner's archive yet: it holds no tax assignment until the owner makes one in the view.

## Amounts as typed, a payment once (#128, 2026-12-02)

Found in the bug hunt of the night:
- The fields of the tax profile and of "Für die Steuer …" read their text on every key and with a dot as the decimal sign, so "12,50" became 1.250 € and "1.234,56" became 0. Now each keeps the text as typed and reads it once when saved, with the German reader of amounts (`typedCents`); kilometres and days are whole numbers, a text that is none is refused with its reason.
- "Zuordnung ändern …" opened with defaults and overwrote the share and the refund. It now starts from the assignment as it stands (`tax_assignment`).
- `assign` refuses a second assignment of one payment only when document and booking are linked at that moment. When both were assigned before they were linked, the booking's entry is left out (`taxes::entries`), and so is one on a booking that no longer counts.
- The group "Sonderausgaben" and the year beside it sum the Erstausbildung capped, as its own line does.

## The faults #178 found, settled (#190, 2026-12-07)

- **The year paid** of a document is that of the first linked booking that still counts, never one its CSV twin replaced.
- **A payment counts once, and at least once:** a booking whose linked document is assigned is left out only where that document counts itself (a known category, a gross and a day). Where it counts nowhere, the booking counts.
- **The year beside a year without values:** a lump sum of a year the app has no values for is none, not 0, and so is the sum of its group. The window writes "keine Werte" and no difference there.
- **The export** asks the name of a document only where no sender stands. A name Windows keeps for a device ("CON", "NUL", "COM1" …, with any extension) gets a "_" before it. A second export into a folder that is not empty numbers its copies and keeps the first, as "Export" above decided and the dialog tells.

## By sender and period (#207, 2026-12-09)

**Decided:** 2026-12-09 at the owner's word of 2026-12-08 ("alle Belege eines Absenders zur Steuer … Die des Bachelors nicht, also muss ein Zeitraum mit angegeben werden können"), what the issue left open decided on the owner's behalf while the owner was away · applies to `src-tauri/src/taxes/rules.rs`, `src-tauri/src/commands/taxes/rules.rs`, the tables `tax_rules` and `tax_rule_declined` and `tax_assignments.rule_id` (migration 0044), `src/taxes/TaxRule.tsx`, `src/taxes/TaxRules.tsx`

- **How a document finds its party.** By a link of its own: `documents.party_id`, which `parties::assign` sets when the document is filed, from the sender as read, folded as every spelling (`decision-parties.md`), else by the IBAN beside it. A join moves the documents with their party, and `follow_senders` moves a document whose sender was read anew at each start. So a rule holds the party, never a text: every spelling of the party is taken. On a copy of the owner's archive (counts only) 288 of 288 filed invoices and receipts had a party and a date.
- **A rule** holds the party, the category, the share used for work, the refund as a share and the period "von" a day "bis" a day, each end optional, both days inside. It takes the filed invoices and receipts of the party whose date (the invoice date as Dokumente shows it) lies in the period, with a gross. A receipt paired with its invoice is the invoice's payment and no document of its own (on the owner's behalf), a payslip is never taken. The tax year of each entry stays the year paid.
- **The refund as a share** is typed as a fraction ("2/3"), a percent with up to two decimals ("66,67 %") or in words ("zwei Drittel", "die Hälfte", "drei Viertel"), read by the core (`rules::Share::parse_de`). It is reckoned per document when the rule assigns, rounded half up as `taxes::counted` rounds, and kept as the cents refunded of that entry. Two thirds of 1,00 € leave 0,33 € that count, of 123,45 € 41,15 €.
- **What stands wins.** A document or a booking assigned already, by the owner or another rule, keeps its assignment, and so does a document whose payment is assigned on its booking or on another document that booking paid. The dialog counts them as "Ausgelassen, schon zugeordnet". Changing an entry by hand makes it the owner's (`rule_id` NULL).
- **Bookings without a document.** With "Auch Zahlungen ohne Beleg" the rule also takes the bookings out to the party in the period that no live link joins to a document and no twin replaced (on the owner's behalf: money out only). Each counts once, as a booking linked to a document is the document's payment.
- **Kept as a rule.** A document filed later is assigned in the transaction that filed it (`checks::decide` calls `rules::on_filed`), one without a date waits until a date is given, which runs the checks again. At each start every rule is applied once more (`rules::apply_all`, after the parties are merged): a document whose party or date came since is taken, an entry of the rule whose document left the party or the period goes. A join carries the rules of the party it absorbs, and "Rückgängig" of the join takes them back. A spelling split off leaves: its documents follow their sender at the next start and leave the rule.
- **"Warum?" and "Rückgängig"** stand at the entry in Steuern ("So zählt …"): "Alle von <Partner>, <Zeitraum>". The entry is no row of `decisions`, whose "Rückgängig" lets the document wait for "Prüfen"; it carries its rule (on the owner's behalf). "Rückgängig" and "Keine Steuer" on an entry of a rule take that entry back and keep it back (`tax_rule_declined`), the rule stays.
- **Changing and ending** are one transaction each. A change sets the entries of the rule anew, ending it takes them back; each entry the owner changed by hand stays. Ending forgets what the owner took back.
- **In the window.** "Alle von … für die Steuer …" in the menu of a document, "Für die Steuer …" at a partner in Einstellungen and "Regeln …" in the top bar of Steuern, which lists the rules with sender, category, period and entries, each with "Ändern …" and "Entfernen" (a dialog, so the four steps of the view keep their blocks). The dialog shows what the core reckons before it is saved: how many lie in the period with their sum, how many it assigns, what counts and how many are left out. A "bis" before its "von" is refused by the core ("„Bis“ liegt vor „Von“.") and the dialog cannot be saved.
- **The export** carries the entries of a rule as any other, they are assignments.
- Not done: a gross corrected after the rule assigned keeps the refunded cents reckoned then, until the rule is changed. A craftsman by rule has no labour share, so nothing counts and the entry says "Lohnanteil fehlt".

`taxes::rules::tests` with invented fees: eight fees of one sender and only the four in the period taken, one filed later inside taken and one after "bis" not, a document without a date waiting for it, two thirds of three fees to the cent, the owner's assignment and a payment assigned on its booking kept and counted, a second spelling taken, a rule carried by a join, a booking without a document counted once, a rule removed keeping the entry the owner changed, an entry taken back staying back, a changed period setting the entries anew, a preview keeping nothing, a "bis" before its "von" refused.
