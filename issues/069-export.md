# #69 Taking a list and the documents of a tax year out of the archive

**Goal:** The owner hands the tax year to the return, and any list to a spreadsheet, as files on the computer.
**Requirements**: FA-69 · **Depends on**: #41, #46, #64

As of 0.7.0 nothing leaves the archive but a single file shown in its folder. "Steuern" collects a year (FA-44) and the owner then has to copy sums and find each document by hand. 1.0 exported the list and the documents of a tax year. "Als Tabelle exportieren" was drawn and left to a requirement of its own (#46, `knowledge/decision-views.md`, "Known limits").

## Done when

- [x] "Steuern" has "Exportieren …" for the chosen year: a folder the owner picks receives one table with every entry (section, form and field in ELSTER, day, party or sender, gross, the amount counted, the notes) and the sums per section, and a copy of every document of the year under its name, sorted into a folder per section.
- [x] The table is a CSV that opens in Excel and Numbers with umlauts and German amounts right: the encoding, the separator and the form of amounts and dates are decided here, recorded in `knowledge/decision-taxes.md` and proved by a test that reads the file back.
- [x] The notice "Keine Steuerberatung, bitte alles selbst prüfen" stands in the first line of the table.
- [x] Dokumente and "Umsätze" have "Als Tabelle exportieren …" in the menu "…" of the top bar: the rows the filters leave, with the columns the list and the detail show.
- [x] Originals are copied, never moved, and the archive is unchanged after an export: a test compares the hash of the database content before and after.
- [x] An export writes only where the owner pointed, refuses a folder that is not empty unless the owner agrees, and says in one line what it wrote with "Im Ordner zeigen".
- [x] Nothing is sent anywhere: no new row in "Outside connections".
- [x] Tests in the core with an invented tax year: the sums of the table equal those of the view to the cent, every entry has its file.

## Evidence

Built on 2026-11-30 (`src-tauri/src/export.rs`, `commands/export.rs`, `src/export/useExport.tsx`). The form of the table is decided in `knowledge/decision-taxes.md`, "Export".

- `export::tests::a_tax_year_goes_out_as_a_table_with_the_sums_of_the_view_and_every_file`: an invented year of three invoices in two sections, written into a folder and read back as Excel reads it (the byte order mark, semicolons, quotes, CRLF). The notice is the first line, every section's sum and every entry's amounts equal `taxes::year` to the cent, "Werbungskosten zusammen" too, a sender with an umlaut, a semicolon and a quote reads back as it was, every entry's file lies in the folder of its section, the originals stay where they were, a folder that is not empty is refused and written on the owner's yes, and the hash of every row of every table of the database is the same before and after both exports.
- `a_list_goes_out_with_its_columns_and_german_amounts`: Dokumente in the order given with "1234,56" and "02.03.2026", Umsätze with "-1234,56" and a purpose with a semicolon.
- The window: "Exportieren …" in the top bar of Steuern, "Als Tabelle exportieren …" in the menu "…" of Dokumente (the rows the filters leave, in their order) and of Umsätze (every booking the filters leave, not only the rows loaded). After writing one line with "Im Ordner zeigen", a folder that is not empty asks "Trotzdem hineinschreiben". Seen in the browser with the stand-in. `npm run check:views`: 0 findings.
- The core asks the system dialog itself, the window sends no path. No new outside connection.

UNVERIFIED in the Tauri window: the system dialogs, the files opened in Excel and Numbers (the form follows what both read, proved only by reading the file back in the test), "Im Ordner zeigen".

## Out of scope

- Moving the whole archive to another computer: stage 6.
- A PDF report or printing.
- Filling ELSTER.
