# #164 Einstellungen drafted in four steps, chosen by the owner

**Goal:** The owner has chosen a new design of Einstellungen from drafts at the four reference sizes, and the choice stands in `decision-views.md`.
**Requirements**: FA-96, FA-50, FA-84 · **Depends on**: #49, #84, #114

The owner on 2026-12-02: "Analysiere das Frontend der Einstellungen und lege ein neues Design dafür an", to be looked at on the MacBook Air 13, a 1440p, a 4K and a 5K wide screen. As for the other views, the drafts come first and the owner chooses (`decision-views.md`, "The four steps of a view").

## What stands today (seen on 2026-12-02 in the dev window with `?mock`)

Every page is one column of at most 672 px (`Page`, `max-w-2xl`), Partner one of 1,024 px, beside a list of ten pages of 200 px. Measured in the browser at the reference sizes, the room at the right of the page that stays empty:

| Reference | Room of the page | Empty at the right |
|---|---|---|
| MacBook Air 13, 1280 × 832 | 776 px | 104 px |
| 1440p, 2560 × 1440 | 2,056 px | 1,384 px |
| 4K, 3840 × 2160 | 3,336 px | 2,664 px |
| 5K wide, 5120 × 1440 | 4,616 px | 3,944 px |

What else was seen:

1. **Einstellungen knows no step.** Every other view shows more from M on (#84 to #92), Einstellungen shows the same column at every size and leaves two thirds to six sevenths of a large screen empty.
2. **Kategorien is a list of 26 text fields**, each with its bin, 1,528 px high, so it scrolls even on 4K. It is no `List` (rule 6) and shows neither how many bookings a category holds nor its share.
3. **Partner squeezes a list with its detail into the column of a page**, the detail an empty panel until a partner is chosen.
4. **Postfächer without a mailbox** is an empty panel without `EmptyState` (rule 14), and the form to add Gmail carries two sentences of help (rule 5, "nicht so textlastig").
5. **Ordner** shows three text buttons in each row of a folder ("Ausgelassene", "Öffnen", "Verlegen …") and a sentence of three lines under "Downloads beobachten".
6. **The list of pages** holds ten entries without groups, and some icons say nothing of their page (Hintergrund a house, Archiv an inbox, Partner a card, Modell a scale, Über "…").
7. **Über** is 1,716 px high with every key and every licence in one column.
8. **The state of things is spread:** whether the model is ready, a mailbox reads, a folder is watched and the last snapshot was written stands each on its own page, nowhere together.

## Required

1. Drafts `docs/entwurf-layout/Einst13.dc.html`, `Einst1440.dc.html`, `Einst4K.dc.html` and `Einst5K.dc.html` in the manner of the drafts of #84, with invented values, each at its reference size, for the pages Ordner, Postfächer, Kategorien, Partner and Modell, and one proposal for the grouping of the list of pages.
2. Each draft answers 1 to 8 above: what the page shows more from M on (for example Kategorien with its bookings and share, Partner as list with detail over the whole width, an overview of the state of folders, mailboxes, model and snapshots), what stays at S.
3. The drafts keep the rules of `decision-views.md` (three forms, rules 1 to 27) and the pieces of the design system (`src/ui`); a new piece names its source by the skill `ui-libraries`.
4. The owner chooses, and the choice with the measures of each step is written in `decision-views.md`, section "Einstellungen in four steps (#164)".

## Done when

- [x] The four drafts are in `docs/entwurf-layout/` and open in a browser at their size.
- [x] The owner chose; the decision stands in `decision-views.md` with the date and the owner's words.
- [x] FA-96 says what the chosen design owes.
- [x] The check passes (links, no personal data): 2026-12-02, 767 files, 0 errors.

## What the drafts propose (2026-12-02, the owner chooses first)

The four drafts are one design in four steps, `Einst13` (S), `Einst1440` (M), `Einst4K` (L) and `Einst5K` (XL), each with the pages Überblick, Ordner, Postfächer (empty, with a mailbox, and at S the dialog), Modell, Kategorien and Partner. They open on their own and also through `ansehen.html?f=Einst13.dc.html`. A page is chosen in the list of pages by a click, no script. Measured in the browser at each size: nothing runs out sideways, every column reaches the lower edge, a list that has fewer rows than room is not left with a gap. Nothing is decided in `decision-views.md` and FA-96 is unchanged.

**Grouping of the list of pages** (answers 6): groups parted by a gap without a title, as the sidebar is, and an icon that says its page. Überblick, then Ordner and Postfächer (what comes in), then Modell, Namen, Kategorien and Partner (how it is read and ordered), then Archiv, Hintergrund and Darstellung (the archive and the window), and Über alone at the foot. Eleven entries, one new: Überblick (finding 8), the page Einstellungen opens on. New icons for `src/ui/icons.tsx`, drawn for this app: pulse, chip (Modell), name field (Namen), tag (Kategorien), person (Partner), archive box, power (Hintergrund), contrast (Darstellung), info (Über), and for rows pencil, merge, refresh and copy. At S the entry shows its icon, its name and the red dot of a problem, from M on its value (for example "2 von 3", "bereit", "26"), from L on a second line of state.

**What each step shows** (answers 1):

| Step | Überblick (8) | Ordner (5) | Postfächer (4) | Modell | Kategorien (2) | Partner (3) |
|---|---|---|---|---|---|---|
| S | four rows of state with a dot (folders, mailboxes, model, snapshot), the key figures, the snapshots | the folders as a `List` with the chosen one marked, "n ausgelassen" as a chip, open and "…" at the row, Downloads as one row with its switch and three counts, the files left out of the chosen folder below | `EmptyState` with "Gmail hinzufügen …", which opens a dialog of two fields | the values, two switches, the segmented workers, the models as a `List` | the `List` of 26 categories in two groups with bookings and a share bar, the chosen one beside it with its name, kind, months and last bookings | the list with its detail beside it, spellings, category with who chose it |
| M | four tiles with a course of 30 days, snapshots, what came in over 30 days, archive and what waits | detail of the folder over the width: figures, 12 months, files left out, and the list of what was taken last | the form stands beside the empty state, with a mailbox: the rounds as a table and a chart, the mails by sender | what waits, what was read last, reads per day | a table with kind, sum and a course of 12 months, the detail with the largest partners | a table with category, documents and the sum of the year, the detail with spellings, documents and bookings, the first partner is chosen so no panel stands empty |
| L | 90 days, reads per day, archive by kind, folders and mailboxes | 36 months, the reasons a file is left out, both lists side by side | the rounds over 96 steps, the senders | two courses over 90 days | the largest partner and who chose the category per row, 36 months | who chose the category and a course per row, 36 months |
| XL | 180 days in a column of its own | three columns, the course by folder, "Zuletzt übernommen" as a column | three columns | "Zuletzt gelesen" as a column, 180 days | the detail in two columns | the detail in two columns |

**Fewer words** (answers 4 and 5): the three text buttons of a folder row became icons at the row ("Öffnen", the menu "…" with "Verlegen …" or "Entfernen …") and a chip for "Ausgelassene", the sentence under "Downloads beobachten" became three counts, the two sentences of help of the Gmail form became an "i" mark and "nur lesend", the model's two help lines became "i" marks. The empty mailbox keeps the one sentence rule 14 asks for.

**What the core must give that it does not yet** (for #165, to be cut once the owner chose): per category the bookings, the sum of the year and the months. Per party the sum of the year and the months. Per folder the files taken per month and the reasons for those left out. Per mailbox the rounds with what they looked at and took. Per document how long reading took and who read it. The documents taken in per day by source. None of it exists as a command today. A step may leave out what the core cannot give yet.

## Second round (2026-12-02)

The owner saw the first drafts and said: "Ich möchte keine Auswertungen in den Einstellungen. Ich möchte einfach ein intuitives Einstellungs UI. Bitte überarbeite das nochmal." Of a first look at the rework he said: "Warum sind da auf einmal Farben? Das passt nicht zum Theme der App." The first round (charts, courses over 30 to 180 days, counts and shares, rounds of the mailboxes, the page "Überblick") is out and stays in the git history. The four files `Einst13`, `Einst1440`, `Einst4K` and `Einst5K` are drawn anew, section `.e-` of `mock.css` and the Einstellungen part of `docs/entwurf-layout/README.md` with them. Nothing is decided in `decision-views.md`, FA-96 is unchanged, the status stays "drafted, the owner chooses".

What the new drafts propose:

- **Plain settings in the manner of the settings of a system.** A list of the ten pages at the left in three groups without a title (Ordner and Postfächer, then Modell, Namen, Kategorien and Partner, then Archiv, Hintergrund, Darstellung and Über), each with an icon that says its page. At the right the chosen page as sections of grouped cards, each row a short label and its control (switch, select, segments, button, value). The title of a page stands in the path of the bar (rule 1). All ten pages are drawn in every file, each reached by a click in the list, plus the empty Ordner and the empty Postfächer and, at S, the dialog that adds a folder and the one that adds a Gmail mailbox.
- **No evaluation, one color.** No chart, course, history, count of bookings or documents, share or tile of figures, no "Überblick". The counts of Archiv, the counts of a folder or a mailbox and "Warten auf das Modell" are gone. State stands only in the row of its setting: a setting that is fine is a gray word ("wird beobachtet", "verbunden", "bereit"), a problem is the danger dot at the page in the list and in its row, with one neutral line and its fix at the top of the page. Everything else is the gray of Graphit, a switch that is on is white (rule 12, `decision-ui-libraries.md`).
- **Kategorien and Partner are lists with the editor of the chosen entry beside them** (`List` with `ListRow` and `DenseRow`, rule 6). Kategorien edits name and kind and removes, and from L on carries "Neue Kategorie" as a card beside the editor, where S and M use a dialog from the top bar. Partner edits name, category, merging and the spellings with "Abtrennen", from L on the spellings as a column of their own. No figures.
- **Larger steps add no data, they add calm room.** S is one column of the window's width. M puts the sections in two columns of 920 px, L in two of 1,040 px with higher rows, XL in three of 1,000 px, so nothing scrolls at the height of 1440p. The list of pages grows from 208 to 320 px. Kategorien and Partner put list, editor and, from L on, a third column side by side, the lists reach the lower edge. Pages with fewer sections than columns leave the rest empty at the right, as `decision-views.md` has it for the steps.
- **New pieces if chosen:** tiles with a small picture for the choice of Darstellung (color scheme and size) and the "i" tooltip beside a label, both drawn for this app.

## Out of scope

- Building it, belongs to #165.
- New settings of their own (the kind of an account, a depot), belong to #159 and #160, which put them in Konten.
