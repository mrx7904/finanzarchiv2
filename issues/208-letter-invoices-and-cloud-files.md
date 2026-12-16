# #208 An invoice written as a letter is read, and a file in the cloud is fetched

**Goal:** An invoice that sets its title letter by letter and names its date and its sender without a label is filed as an invoice, and a file of a watched folder that a cloud keeps away from the disk comes into the archive by itself, with its count in "Ordner" until then.
**Requirements**: FA-14, FA-16, FA-32 · **Depends on**: #27, #78

The owner on 2026-12-16: "Meine Abgelegten Rechnungen für die Studiengebühren werden nicht eingelesen".

## What stood there (2026-12-16, the Mac, 0.10.0)

1. **Three invoices in a watched folder lay in iCloud only.** iCloud Drive kept them as placeholders (`SF_DATALESS`), and the watcher left a placeholder out without a word until something else fetched it. Nothing else does, so they never came.
2. **Fetched by hand, they waited as "other".** Their title is "R E C H N U N G: <number>" and their tax id "USt-ID-Nr.", so one signal of two was found ("umsatzsteuer"). The date stands alone above the title and the firm only under "Mit freundlichen Grüßen".

## Required

1. The title spaced letter by letter and "USt-ID-Nr." are signals of an invoice. The plain word "Rechnung" stays none.
2. The invoice reader takes the number after that title, the date alone on the line above it and, when nothing else names a firm, the firm with its legal form under the close of a letter. A mail keeps the sender of its "Von:" line.
3. A placeholder in a watched folder is asked for from its cloud, when its ending is one the archive reads. A file seen before is not fetched again, and the files that lay in the downloads when they were switched on are left alone there too.
4. Without a connection the file keeps waiting and is asked for again. A download that hangs stops no other file and not the watcher.
5. "Ordner" says how many files still come from the cloud.

## Done when

- [x] Tests of 1 to 5 with invented values, the one of the reader seen failing on the code before.
- [x] On a copy of the owner's archive, counts only: 3 documents become invoices with number, date, gross and sender, no other document changes a kind, a value, a name or a party.
- [x] A real placeholder of iCloud is fetched through `SystemCloud` on the Mac.
- [x] `knowledge/decision-reading.md`, `knowledge/decision-folders.md` and `README.md` say it.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
- [ ] Seen by the owner in the installed app.

## Out of scope

- Files of a cloud other than iCloud Drive on the Mac. On Windows a placeholder is fetched by reading it, which was not run there.
