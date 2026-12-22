# Decision: one map of the views and rules every view follows

**Decided:** 2026-11-27 by the owner, on pictures at real size · applies to `src/App.tsx`, every view under `src/`, the sidebar, every dialog and menu, and `src/entwurf/`

## Decision

The views are designed as a whole before the frontend brings the functions together. The owner, in their words: "Wenn das soweit ist möchte ich aber, das alles passt." The draft, its map and its rules in German, is [`docs/entwurf-ansichten.md`](../docs/entwurf-ansichten.md). This file is what holds.

### The map

- **Eight views in the sidebar**, the same in every view, in groups parted by a gap and without a title: Start, Prüfen (with its count), then Dokumente, Konten, then Auswertungen, Steuern, Chat. At the foot stand the intake and Einstellungen. Above the groups stands the quick search (Strg+K, ⌘K on the Mac).
- **"Rechnungen" and "Zahlungen" of the showcase are no views.** An invoice is a document of the kind invoice, so a filter in Dokumente. Payments are the bookings in Konten.
- **Sub pages lie below a view and show in the path:** Prüfen › reason › document, Dokumente › Bestellungen, Konten › account, Konten › Wiederkehrend, Einstellungen › page.
- **Einstellungen is a view with pages**, a list at the left and the chosen page at the right: Ordner, Postfächer, Namen, Kategorien, Modell, Archiv, Darstellung, Über. What is set up once stands there and nowhere else. The four dialogs that hang on buttons in Dokumente and Konten today (Ordner, Postfächer, Namensvorlagen, Kategorien) move there. Stage 6 gets pages here, no view of its own.
- **The intake is seen from every view:** one quiet line at the foot of the sidebar, shown only while something is read, paused or refused. A click opens the jobs with their stage, the pause, and what was refused with its reason.
- **A healthy archive says nothing.** The line "Das Archiv ist bereit." and the version leave the views, the version stands in Einstellungen › Über. A damaged or missing archive replaces every view, sidebar included, by one page with the sentence and the snapshots.

### How one moves

- The sidebar changes the view. A view keeps where the owner was in it (filters, the chosen row) while the app runs.
- The path shows the place inside a view and leads back by a click. It never shows the way.
- A jump leads from a thing to the thing that belongs to it, and the target opens in its own view: a step on Start to where it is done, a figure to its bookings (filtered), a booking to its document and its statement, a document to the booking that paid it, a line of Steuern to its invoice or booking, a source under an answer of the chat to its document or booking, a problem of a folder or mailbox to its page in Einstellungen.
- After a jump an arrow at the left of the path, and Alt+Left, lead back to where the owner came from.
- **No routing package.** The app keeps its own navigation state: the view, the place inside it per view, and a stack of the places a jump left. This settles "No router yet" of [`decision-app-shell.md`](decision-app-shell.md): the app has one window, no address the owner sees and no page that loads, so a router would add a package for what a reducer does. `cmdk`, `clsx` and `motion` stay the only UI packages.

### The rules

The numbers are those of the draft, so a review can name one.

**The frame**

1. Every view stands in `AppShell`. No view draws a header, a title or a second navigation of its own.
2. The top bar carries the actions of the view: at most one primary button, at most one more, everything else in a menu behind "…". The buttons fit the bar of 47 px, and none stands there to fill it. In the content stand only actions of a row or of the chosen piece.
3. What is set up once stands in Einstellungen, never as a button in a view. A view may lead there when something is missing.
4. Content first. The content starts at the top left under the bar. At 1440 × 900 the list, the sum or the document starts after a quarter of the window's height at the latest, at 960 × 600 it is in sight without scrolling. Nothing is centered but an empty state and the talk of the chat (#90).
5. No sentence above a view that explains it. Text explains only an empty state, an error or a question. The explanation of a figure stands behind a small "i" at the figure. The owner on 2026-11-26: "nicht so textlastig".

**Three forms, no more**

| Form | Layout | Views |
|---|---|---|
| List with detail | a list at the left, the chosen piece at the right | Dokumente, Umsätze, Bestellungen, Wiederkehrend, Prüfen (documents of a reason), Steuern, Chat, Einstellungen |
| Overview | one column of sections, up to about 1120 px wide | Start, Konten, Auswertungen, Prüfen (reasons) |
| Question | the page of the document at the left, the question at the right | Prüfen (question) |

- Three columns (list, page, values) hold when the chosen piece is a document with read values, as in the showcase of #07. Otherwise two.
- The window is at least 960 px wide. Below 1300 px the values move under the page, Start becomes one column, and a row of Umsätze drops purpose and category, which stay in the detail. Nothing is covered and nothing runs out of the window sideways.
- On a large screen lists, tables and the page of a document take the width, running text, forms and the sections of an overview do not. The page of a document reaches the lower edge of the window.
- Every column scrolls by itself, the bar and the sidebar stand still.

**Lists**

6. Every list is `List` with `ListRow`.
7. Umsätze use a dense row of 40 px, grouped by month with the month's sums in the group's head. It is a piece of the design system and is shown in the showcase first.
8. The detail of a row stands beside the list and never folds open inside it. Actions of a row appear at its right on hover or focus, and a row never changes its height.
9. Filters stand in the head of the list: one search field, at most two selects, below them one line with the count and the sums. A filter a jump has set stands there as a mark with "×".
10. The arrow keys move the choice, Enter opens, Esc goes one level back, in every list. The focus ring shows only when the owner comes by keyboard.

**States and amounts**

11. One vocabulary of states, the same everywhere and of one width: "prüfen" (amber, waits for the owner), "doppelt?" (red), "fehlt" (red, something expected is not there), "bestätigt", "stimmt" and "vollständig" (green), "gelesen", "läuft" and "beendet" (gray). A new word needs a reason in the change that adds it. Added since: "ohne Bank" (#48, an account without a balance of its bank), "von Hand" (gray, an account the owner keeps, by the owner's word of 2026-12-22: "ohne Bank" read as if the name of the bank were missing; such an account no longer counts in "n von m stimmen mit der Bank"), "gestiegen" (#52, a recurring payment whose amount rose), "bezahlt" (green), "offen" (gray) and "überfällig" (red) of a filed invoice (#63, the words the issue asks for), "erstattet" (green) of a credit note whose money came in (#167: "bezahlt" would say the owner paid it).
12. Color stands only for a state. No piece, no chart and no category gets a color for decoration. Charts are gray, the chosen bar is the accent.
13. Amounts stand right-aligned in tabular digits, in German notation with "€". Money in carries a "+", money out no sign. Money in is not green. This changes `src/money/Bookings.tsx`, where it is green today.

**Empty, loading, error**

14. Empty: `EmptyState` with one sentence and at most two actions, the first doing the first step.
15. Loading: what comes within 200 ms shows nothing. After that gray rows in the shape of the list stand, never a spinner in the middle of the window.
16. Error: a German sentence where the content would stand, with "Erneut versuchen". An error of a field stands at the field.
17. A problem of the archive replaces every view (see "The map").

**Dialogs, menus, feedback**

18. A dialog asks before something is removed or moved, asks for one short input, or lets the owner pick one thing. Lists are never managed in a dialog. Its title is the question, its button repeats the verb ("Löschen", never "OK"), and what goes and what stays stands below as a short list. Only a button that removes is red.
19. After an action the answer stands where it happened, with "Rückgängig" where there is one. No message opens at the edge of the window and goes by itself.
20. A button that asks something more first ends on " …". One that acts at once does not.
21. One word for one thing, the same in every view. Texts speak of what the app does for the owner, never of how it is built.
22. The quick search runs every action that stands in a top bar or a menu, and finds every page of Einstellungen in the owner's words.

### Fitting a view

Added on 2026-11-27 on the owner's question: "Wie siehts aus mit Usability? Elemente von der Größe her anpassen, ein/ausklappen, Fokusmodus?" Until then the draft said where things stand and almost nothing on how the owner fits a view. Five proposals were made, the owner took all five ("Ja, zeichne 1 bis 5 und trag sie ein").

23. The line between two columns can be dragged, by mouse and by keyboard, and a double click gives the width of the design back. No column gets narrower than its least width.
24. The sidebar folds to a rail of icons of 56 px by a handle on its right edge, a hill growing out of its edge line, and by Strg+B. The owner asked for its shape on 2026-12-01, "wie so ein hügel aufbauen, kein kreis": its shoulders leave the edge line tangentially and it is filled with the color of its column, so it reads as the column bulging out and not as a button laid on it (it stood only in a comment of `src/ui/EdgeHill.tsx` until #180). The handle shows while the pointer is over the sidebar or the keyboard reaches it, so the top of the sidebar holds no button (the owner on 2026-12-01, #119). The count of "Prüfen" and the intake stay in sight.
25. The values of a document fold away by the same hill as the sidebar on their left edge, and come back by one on the right edge of the page (the owner on 2026-12-01, #119), where they can fold at all, below the step M. The detail of a booking in Umsätze, the payment in "Wiederkehrend" and "Quellen" in the chat fold away by the same hill on their left edge and come back by one on the right edge of the panel beside them (the owner on 2026-12-02: "bitte sorge dafür, dass das überall so ist", #124). No column at the right folds by a button of the top bar, and "Quellen" have no "×". The states of the rows of Dokumente can be hidden too, as the last entry of the filter of the states, "Zustand ausblenden", below a line that parts it from the states to filter by. The owner on 2026-11-27: "Zustand möchte ich auch ausblenden können. Am besten einfach als Punkt beim Filter der Zustände unter Dokumente". While they are hidden the filter reads "Ausgeblendet", a row gives its room to the name, and the line of counts still says how many wait. A filter by one state and hidden states exclude each other, which the one control makes plain.
26. Under the page of every document stand its pages and its zoom, and the document can be read large over the whole window, with its pages at the left. In "Prüfen" a focus hides everything but the page, the question and the progress. Esc ends both.
27. The whole view has three sizes, Klein, Mittel and Groß (90, 100, 115 %), in Einstellungen › Darstellung and by Strg with +, − and 0. It is the zoom of the window, so a view folds by the width it then really has.

What the owner set is kept over a restart, on the computer and not in the archive.

Turning pages and zooming closed a gap of the draft: it showed only the first page of a document at one size, though invoices and statements have several pages. A page is drawn at one of five widths (`previews::WIDTHS`: 160, 640, 1280, 1920 and 2560 px), so 200 % of a wide column stays sharp (#54), and a width that is asked is rounded up to the next, so the cache stays small. Until #174 this stood only in a comment of `previews.rs`.

## The four steps of a view (#84)

**Decided:** 2026-11-30 from the drafts the owner went through on 2026-11-28 (`docs/entwurf-layout/`). A larger screen shows more, not the same larger.

| Step | Room of the view (window less sidebar) | Reference |
|---|---|---|
| S | less than 1,800 px wide | MacBook Air 13 at 1280 × 832 |
| M | from 1,800 px wide | 2560 × 1440 |
| L | from 3,000 px wide and from 1,800 px high | 3840 × 2160 |
| XL | from 4,200 px wide | 5120 × 1440 |

- **The room of the view decides**, after the sidebar, a folded column and the size Klein, Mittel or Groß (#53), never the window (`src/ui/step.ts`, `useStep`). A window wide enough for L but lower than 1,800 px, such as 3440 × 1440, takes M. The owner never chooses a step.
- **Every step shows what a smaller one shows, and more:** a finer grain, a further dimension or a longer span, never the same larger. Between two reference sizes a view keeps the step below and lets its columns grow to their greatest width; what is left stays empty at the right. Rule 4 ("Nothing is centered but an empty state") holds at every step, and from M on an overview is no longer one column of about 1,120 px.
- **The vocabulary of charts:** the categories are the ramp of six grays `--cat-1` to `--cat-6`, the strongest for the largest, in one order everywhere, the list beside a chart its legend; color means a state, never a category (`--ok`, `--danger`, `--warn`); every chart with an amount has an axis with labelled lines at round amounts and a stronger zero line; bars are slim with a greatest width, a stack has 2 px between its parts and a rounded top; a course over time is a line with a soft area; key figures stand in one band with their value, a mark of the change and from M on a course of the months; amounts and days are tabular figures; the room between panels is 14 px at S and 20 px from M on.
- **The pieces (2026-12-01)** stand in `src/ui/Charts.tsx`, drawn by hand, with the geometry in `chartGeometry.ts`. Four choices where the drafts left a gap:
  - The small course beside a key figure is a line with a soft area, not the little bars of the drafts, because a course over time is a line. It has no axis: it stands beside its figure, and its sentence carries its figures.
  - The grid of category by month takes the six grays of the ramp as six steps of its largest cell and writes its scale under it ("weniger", the six grays, "bis" the largest amount). Its figures stand in the panel color on the three strong grays and in the ink on the three light ones, `tokens.test.ts` holds both at 4.5 to 1.
  - The strip of days puts money out on its axis and underlays a day with money in in soft green, because the salary on the same axis would flatten every other day.
  - The bridge draws both balances in `--cat-4`, the money in green and the money out in the ramp in its order.
- **The tip of a mark (#104, 2026-12-01).** Every mark of a piece, a bar, a part of a stack, a point of a line, a cell of the grid, a step of the bridge, a month of a recurring payment and a day of the strip, tells on hover and on keyboard focus what it is, its amount as the window writes it, and the one figure that helps the comparison of its chart: the other series of a pair with how far they lie apart, the share of a part in its column, the change since the point or the month before, where a step of the bridge leaves the balance. One piece draws it for every chart (`ChartTip.tsx`, its text and place in `tipLogic.ts`):
  - It lies in a portal on the body, outside `figure[data-chart]`, so the rule of the chart colors stays as it is, and it takes the scheme of its chart. Its surface is that of the menu (`bg-raised`, `shadow-raised`).
  - It stands beside its mark and never on it: a column of bars has it at its right, else at its left, at the height of the part, so the column stays whole in sight; a cell, a dot or a point has it above, else below. It stays 8 px inside the window. It never takes the pointer, so a click on a mark leads to its bookings as before.
  - It comes after 120 ms, at once from mark to mark and on focus, without a glide between marks, and goes on leave, blur, scroll, a change of the window's size and Escape (which then does nothing else). One tip stands in the window at a time. Its fade is CSS on the duration tokens and stops under reduced motion.
  - The native `title` of the marks left, it said the same a second time. A screen reader keeps the label of each mark; the points of a line are one stop, a slider whose value is the text of the tip.
  - A short label under a column ("Jan", "12.01.") names its column in the tip in full (`full`: "Januar 2026", "12.01.2026").
- **Not verified yet:** the room of a view on the owner's screens (MacBook Air 13, the 1440p, the 4K and the wide 5K screen) at Klein, Mittel and Groß, read in the installed app. The thresholds are those of the drafts until the owner reads them there.

## "Umsätze" in four steps (#87)

**Decided:** 2026-12-01 from the drafts `Ums13` to `Ums5K`.

- **Months, not pages.** The list loads months from the core (`list_booking_months`): for each month its rows, its head (count, money in and out and what is left, moves left out) and its spending by category, and the money of every day of the months shown, all under the filter of #64 (`FILTER_CONDITION` in `commands/money/filter.rs`, the one condition of the page, the heads and the days). The window sums nothing: `monthGroups` and `centsOf` left `money/describe.ts`.
- **S** is one list, months under each other, the next months loading as the end comes near. **From M on** the months stand side by side, the newest at the left, each scrolling by itself under its head, below a strip of the days of these months (`DayStrip` of #84). "Früher" and "Später" in the top bar and the keys `,` and `.` (#72) move the months by one; a click on a day scrolls its month to it and marks its rows.
- **How many months:** the most, up to six, that stay at least 520 px wide (`monthCount`), so the count follows the room and not the step alone. The detail beside them is the width the owner gave it at S and M, 1,040 px at L to hold the page of the document whole, 400 px at XL with the document small. That gives 3 months at the reference of M, 4 at L and 6 at XL. A column stops at 760 px, what is left stays empty at the right.
- **At S the one list is no month column** (#101): it grows to `--row-most` as every list does, and the detail takes what is left beside it, at least the width the owner gave it, so a window between two steps leaves nothing empty at the right. The grid gives the list its room first, and the line between them starts a drag from the width the detail shows (`dragStart`). "Wiederkehrend" does the same with its detail up to 640 px. The owner on 2026-12-01 at about 1,730 px: "ungenutzter Platz hier".
- **The rows** carry their category from L on. Left and right move the choice to the nearest day of the neighbor month. A jump to one booking (#58) makes its month the first.
- **The detail** counts the bookings of the chosen party in the months shown from M on.

## What a booking shows when it is opened (#26)

**Decided:** by the owner's word of 2026-11-26. An opened booking shows the booking itself, the documents that paid it or might, its party over the year, the other half of a move, and the statement it was read from only as a reference. The core gives all of it in one answer (`booking_detail`, `src-tauri/src/commands/money/detail.rs`). Until #179 this stood only in a comment on `BookingDetail` in `src-tauri/src/commands/money.rs`.

Since #215 (2026-12-17, decided on the owner's behalf, the owner looks) a booking and a document name their last change from the log in one muted line under their actions (`src/changes/LastChange.tsx`, under "Für die Steuer …" at a booking and under the filing at a document), with "Rückgängig" beside it when the log can take it back. A refusal stands under the line, where it was asked (rule 19).

## Dokumente in four steps (#88)

**Decided:** 2026-12-01 from the drafts `Dok13` to `Dok5K`.

- **What the core could give on the day,** as the issue asks to verify first: the values with their correction (#61), the text and its hits (#62), paid and open (#63) and what belongs together (#73) were built. The place of a value (FA-15) was stored but not handed to the window: `document_detail` now gives each value its reader in German, its page and its place as fractions of the page. New in the core (`commands/document_view/sender.rs`): `documents_by_month`, `sender_documents` and `page_text`.
- **S** stays as before: list, page, values, the booking that paid as a card, "Zusammenhang" with its count, "Warum?" and "Rückgängig", one row "n weitere Dokumente von …".
- **From M on** the list is a table. A column appears only while the name keeps 280 px (`documentColumns`: state, date, amount, kind, sender, paid, in this order), and the heads of name, date and amount sort the list. A value names its reader, from L on also its page, and a click on a value with a place turns the page to it and marks the place as "Prüfen" does (#57). Beside them "Gehört zusammen" (the joined things as rows, from L on each with its reason) and "Vom selben Absender" (the amounts of its last twelve documents as bars, from L on its last ten invoices with date, number, amount and the day paid). A statement shows its account, its period and whether its bookings reach the balance of the bank in place of a sender.
- **L** adds the strip of the documents per month by kind above everything and the text of the page, the lines that carry a value marked and leading to its place. The strip counts a document in the month of the day the list gives it (its date, else the day it came in), so a bar sets "Zeitraum" to that month and the list shows what the bar counts.
- **XL** shows two pages side by side, turned two at a time, and the values, the chain, the text and the sender as columns of their own; no strip, as the height is that of 1440p.
- **Left out, with the reason:** the small images of the pages beside the page at L (the page view of #56 scrolls through all pages instead); the room a document of one page leaves at XL stays with its page column instead of going to the columns beside it.

## Start in four steps (#89)

**Replaced on 2026-12-22 by "Start looks ahead" below (#219):** the line of time, its lanes and the days back are gone. What Start is for still holds, except that "what comes next" now leads.

**Decided:** 2026-12-01 from the drafts `Start13` to `Start5K`.

**What Start is for.** It answers three questions in the present tense: what was since the last look, what waits now, what comes next. It leads into the other views and repeats none of them.

| Belongs to Start | Belongs elsewhere, and Start only leads there |
|---|---|
| What waits, each with one button (#40) | Deciding a document: "Prüfen" |
| The balance of all accounts day by day around today, booked and expected | The year, the categories, the comparison to the year before: "Auswertungen" |
| The payments of these days, those that came and those that are due | The list of bookings and its filters: "Umsätze" |
| The documents on the day they came, and what the archive did with them | The archive and the detail of a document: Dokumente |

No chart of the year, no table of categories, no page of a document and no list of bookings stands on Start. The three figures of the year of 0.7.0 left it (FA-43).

- **One command, two kinds of day** (`start_days`, `src-tauri/src/days.rs`): the days back as booked (the balance of all accounts, the bookings that are income or a recurring payment, the documents on the day they came with one line of what the archive did, the spending by category), the days ahead as expected in a type of its own (`ExpectedDayRow`, `expectedBalance`): the recurring payments of #34 on the days their rhythm gives and the balance they alone leave. Nothing else is guessed, nothing expected is stored.
- **Replaced on 2026-12-02 by "Start expects in spans" below (#172):** the days ahead begin after the last known day and count the everyday spending, and the payslip that is due is announced.
- **No document is announced.** The issue left to the owner whether the archive may say a document is expected. The owner left the decisions of the night to the session (2026-12-01), which decided no: it needs a rhythm per sender that no issue builds, and a wrong announcement would read as a fault of the archive. The lane of documents shows only what came.
- **The reach follows the room** (`src/start/line.ts`, `reach`): a day at least 26 px wide at S and 38 px from M on, today at about a third. From M on the days back give way so the next salary is in sight. At S the line stays short and calm as the draft draws it, so the salary is not forced into it there; the draft of M is the one that names it.
- **The entries of a lane** are set in rows (`placeRows`); an entry that finds no row is a mark that says its text on hover and to a screen reader. Since #95 the entries of one day without a row, when they are more than one, are one mark together ("59 weitere Dokumente am …") that opens Dokumente, the bookings of the day or "Wiederkehrend", so a crowded day does not pile its marks on one spot.
- **The line keeps its room** (#95): its panel is never lower than the line needs at its step (`timelineLeast`, the chart at its least of 120 px and the lanes, the band of the months and the row of the days beside it), 176 px at S with its padding, 386 px at M, 550 px at L and XL. What stands beside it gives way. At S the list of the days scrolls inside itself, from M on the view scrolls. An import of 180 documents on one day had pressed the panel to its padding at S and the chart was drawn over the list.
- **A crowded day at S** shows at most 5 documents in the list of the days, the rest is one row "und N weitere Dokumente" that opens Dokumente, since Start names what came and Dokumente lists it (#95).
- **Every entry leads on:** a booked payment to its booking, an expected one to "Wiederkehrend", a document to Dokumente or, while it waits, to "Prüfen", a bar of spending to the spending of its day in "Umsätze", a figure of today to its view.

## The chat in four steps (#90)

**Decided:** 2026-12-01 from the drafts `Chat13` to `Chat5K`, after what Claude Desktop does and not how it looks.

- **The one centered column.** The talk is one column of at most 780 px in the middle of its room at every step: a talk is read like a letter. It is the one exception to rule 4 ("Nothing is centered but an empty state"), and nothing else in the app is centered by it.
- **Where the pieces stand:** the chats at the left under "Angeheftet", "Heute", "Letzte 7 Tage" and "Früher" with the search above them; the steps of an answer as one line above it, unfolded for the answer whose "Aufstellung" is open; the marks of the sources in the sentence; "Kopieren", "Neu fragen" and the count of checked amounts under it; the field at the foot of the column with its range, the depth of an answer ("Antwort": Passend, Knapp, Ausführlich, Gründlich (langsam); `decision-chat.md`, "The depth of an answer") and the word that the model runs on this machine.
- **A question back and a named reading (#214, `decision-chat.md`, "Asking back").** A question back is a card in the answer's column under the chat's sentence, never framed with the owner's message (`src/chat/AskBack.tsx`): "Eine wählen" or "Mehrere wählen", a row per choice with its tick, its label, what tells it apart, its count and a line per side ("Ausgaben" muted before its amount), "Andere" with a field whose text ticks it, and "Auswahl senden" at its foot, with how many are ticked where several may be. Sent, its controls are locked and its foot names what was chosen, also when the chat is opened anew; a refusal of the core stands there as its error. A reply of choices alone draws no message of the owner, a text of "Andere" stands as the owner's own after the card. An answer that took a usual reading has a line under it, "Gelesen als … · Anders gemeint?", with one small button per other reading that asks it anew (`src/chat/Reading.tsx`).
- **What stands open** (`panesOf`): at S one thing at a time, an "Aufstellung" a card that, opened, takes the place of the talk with the way back; at M the talk and one window with "Übersicht" and "Buchungen" to switch; at L both parts at once and "Quellen" as a second window; at XL a second "Aufstellung" pinned beside the first. Escape closes the window that holds the focus.

## Konten in four steps (#91)

**Decided:** 2026-12-01 from the drafts `Konten13` to `Konten5K`.

**What Konten is for:** do my accounts agree with the bank, and are their statements complete. The balance over the year belongs to "Auswertungen", the days around today to Start, the bookings to "Umsätze". Konten shows the balance only as the line of what stood at the end of each statement.

**Two rules from the owner's word on the drafts** ("mir gefallen die Lücken am unteren Bildschirm nicht", "bei 13 Zoll musst du bitte nochmal schärfer nachschleifen"), for every view with steps:

1. **No gap at the bottom.** At a reference size every column of the view reaches the lower edge, within 24 px. A table shares the height among its rows, between 30 and 90 px, and shows more rows where there are more (`tableRows`). The check of the views measures every column marked `data-column`; Konten and Steuern (#92) mark theirs, the views built before them stand as their drafts drew them and take the mark when they are next changed.
2. **The smallest step is the sharpest.** At S a row carries the name and one state: a dot where it agrees, words only where it does not, and a legend of one line.

- **A month is one of five** (`src-tauri/src/account_months.rs`): agrees, differs (the statement's own opening and bookings do not give the closing the bank printed), missing, kept without statements (#68), or none (before the account began, or the running month). A statement covers each month whose last day lies within its period, so a statement from the 15th covers the month it opens in and a quarter its three months.
- **"Fehlt"** only where the account's rhythm expects a statement: between two statements every uncovered month, after the last one once a whole rhythm (one month or a quarter) has passed, the running month never. The rhythm is how many months most statements of the account cover, unless the owner set it with "Kontoart …" (#159, `decision-statements.md`, "Kinds of accounts"): monthly, quarterly, yearly or none, and with none no month is missing.
- **The line above the fields** takes the balances the statements printed, each at the last month its statement covers, never a balance computed between them; a month without one leaves it open.
- **The months follow the room:** 12 at S, 24 at M, 60 at L and XL, a field at least 14 px wide (`monthsFor`), the years set apart by a wider gap.
- **"Warum … nicht stimmt"** is the statement's own reckoning from the core: its opening, what came, what went, the balance computed, what the bank prints, the difference. The page with the line that was not read is left out: the core does not know that line (out of scope of #91).
- **"Zwischen den eigenen Konten"** lists the moves of the year by pair of accounts from `booking_pairs`, a move whose other half is not in the archive counted as unsure; their sum is what "Auswertungen" leaves out on the side of money out.

## Steuern in four steps (#92)

**Decided:** 2026-12-01 from the drafts `Steuern13` to `Steuern5K`.

**What Steuern is for:** the year as it goes into the return: form, section, document, and for each document the reckoning of what counts. It computes no tax and no refund (`knowledge/decision-taxes.md`), and the notice "Keine Steuerberatung, bitte alles selbst prüfen." stands in every step at the top of the view. The two rules of #91 hold: every column reaches the lower edge, and the smallest step is the sharpest.

- **The reckoning comes in parts** (`src-tauri/src/taxes/parts.rs`): an amount less what was refunded times the share, a craftsman's labour share of the amount, or a craftsman without one. The window writes them in one line ("220,00 € × 20 % beruflich", "(1.440,00 € − 960,00 € erstattet) × 100 %", "nur der Lohnanteil: 310,00 € von 520,00 €", `src/taxes/steuern.ts`) and reckons none of them. A test proves for each kind that the parts give what `taxes::counted` gives, to the cent.
- **The two lump sums are written out** from the profile and the values of the year: kilometres at one rate or the two rates of the year, the days, the cap without an own car where it lowers the sum, the employer's support; the days at home times the rate of a day, at most the highest of the year. A year without values has none and says so.
- **The bar** sets "Werbungskosten" against the "Arbeitnehmer-Pauschbetrag": its parts the lump sums and the sections in the ramp, the lump sum a line in the strongest gray, the words what lies above it or what is left up to it. A year without values shows the sum and no line.
- **"Wann bezahlt wurde"** counts each entry in the month it was paid, by the invoice date where no payment was found, and says how many stand so. A month more than twice the next greatest is cut at the axis and named with its amount.
- **The year beside the next one:** a past year beside the year after it, a running year beside the one before; the running one named with its day. Each section with both sums and the difference, "gleich" where they agree; a section with a document in one year only gets one sentence. Nothing is forecast.
- **The same entries by the day paid** are the entries of all sections in one table; a test proves the same entries and the same sum.
- **The document beside** is its page at the width it is shown, with the amount marked where the archive stored its place (`document_detail`), and from L on the booking that paid it. The archive keeps only when an assignment was made or last changed, not its earlier share, so "Zugeordnet oder zuletzt geändert" stands and the change from one share to another is left out.
- **The groups and their sums come from the core** (`TaxYearRow.groups`): "Werbungskosten" with the lump sums, every other group with the sum of its sections.
- **"Beleg zuordnen …"** picks a document by its name and opens "Wofür zählt es bei der Steuer?"; a year with few entries says that nothing more is assigned and offers the same button.

## Einstellungen in four steps (#164)

**Decided:** 2026-12-02 by the owner from the second drafts `Einst13` to `Einst5K`, after the first ones were turned down: "Ich möchte keine Auswertungen in den Einstellungen. Ich möchte einfach ein intuitives Einstellungs UI." On colour: "Warum sind da auf einmal Farben? Das passt nicht zum Theme der App." On the polished drafts: "mach bitte nochmal selber einen Feinschliff, damit der Stil der App erhalten bleibt. Dann baue es ein."

**What Einstellungen is for:** setting things, in the manner of the settings of a system. It shows no evaluation of any kind, so the steps of #84 do not add data here, they give the same settings calmer room.

- **The list of pages** has three groups without titles, each page with its plain icon: Ordner, Postfächer · Modell, Namen, Kategorien, Partner · Archiv, Hintergrund, Darstellung, Über. There is no page "Überblick".
- **A page** is its sections, each a panel of rows: a short label at the left, its control at the right (switch, select, segments, button, value). An "i" with a tooltip stands only where a word alone is not enough. No sentence of help, an empty state is its icon, its title and its button.
- **State without colour:** a state that is fine is a gray word in its row ("wird beobachtet", "verbunden", "bereit"). A problem is the only colour: the danger dot at its page in the list and in its row, and one neutral line with its fix at the top of the page. A switch that is on is the accent, never green.
- **No figures:** no counts of documents, bookings or files per folder or mailbox, no shares of categories, no history of rounds or snapshots. Archiv shows the last snapshot and the rhythm, the snapshots themselves lie in the folder.
- **Kategorien and Partner** are a `List` with the editor of the chosen one beside it (name, kind or category, spellings, merge, remove). Adding is the button of the bar at every size.
- **The steps:** S (1280 × 832) one column beside a list of pages of 208 px. M (2560 × 1440) two columns of sections of 920 px, the list 272 px, Kategorien and Partner a list of 560 px and an editor of 780 px. L (3840 × 2160) two columns of 1,040 px, the list 320 px, Partner its spellings as a third column. XL (5120 × 1440) three columns of 1,000 px, so no page scrolls; a page with fewer sections than columns leaves the right empty, as calm room and not as a fault.

**One column in the middle (2026-12-02).** The owner, after looking at the built pages: "Bitte die Einstellungen untereinander in der Mitte (außer der linken Auswahl natürlich)." Every page is one column of its sections, centred in the room right of the list of pages, at most 760 px at S, 880 at M, 1,040 at L and 960 at XL. Kategorien and Partner keep the list with the editor beside it, centred as one block (list 360 to 600 px, editor 640 to 920 px, widened at the owner's word on 2026-12-02: "bisschen breiter bei Partner und Kategorien"), the spellings of a partner under its editor at every step. The columns side by side of the drafts at M, L and XL are given up.

**As built (#165, 2026-12-02)**, where the build departs from the drafts or fills a gap they left:

- **No new command.** "Ordner hinzufügen …" opens the picker of the system at once, as before, and not the dialog with a path the draft drew: a path typed by hand would need a command of its own. The archive folder and the folder of the snapshots have no "Im Ordner zeigen", the core has no command for either. "Besteht aus" left Archiv with the counts, as in the draft.
- **The word of a problem is the app's, its reason the core's.** A row says "nicht beobachtet", "nicht verbunden" or "nicht bereit" behind the danger dot, because the core gives a reason in a sentence and not one word. The reason stands on hover of the row and in full in the line at the top of the page, which wraps and is never cut (a reason of macOS names the way through its settings). The line names the first problem of the page, its button fixes that one ("Erneut prüfen", "Anmeldung prüfen").
- **Modell carries the dot too**, with its reason as the line at the top. The list of pages reads the model once when Einstellungen opens and then takes what the page Modell read last, so a click anywhere does not ask Ollama.
- **The files a folder left out** are a section "Ausgelassen" under the folders, shown by "Ausgelassene zeigen" of the row's menu and only where a folder left something out. No dialog, a dialog manages no list (rule 18), and the row never folds open (rule 8).
- **Removing a category asks first** ("Entfernen …", what goes and what stays). The draft drew the button with its three dots, the page before removed at once.
- **The kind of a category is a value**, as drawn. The core has no command that changes it.
- **Partner has no button in the bar**: a partner arises from a booking. The count of partners under the search and the line that the model is missing left the list. The first partner, and the first category, is chosen from the start, so no panel stands empty beside a list.
- "Einrichten" of Modell, which the drafts do not draw, stands under "Lokales Modell" while the model is missing.
- **The tiles of Darstellung** draw their small window from the tokens of the scheme they stand for (`data-theme` on the picture), no colour of their own. The tokens are declared on every element with `data-theme` as well as on the root, because the build lowers `light-dark()` into custom properties that resolve where a token is declared: declared on the root alone, "Hell" showed dark in the installed app (seen by the owner on 2026-12-02, fixed the same day).
- **Not marked `data-steps`.** The check fails a view with that mark that leaves more than a third of its width empty, and here the right stays empty on purpose. The columns carry `data-settings-column`, the frame `data-settings` with its step.

## The way to an answer (#203)

**Decided:** 2026-12-09 by the owner from the drafts `ChatWeg13` to `ChatWeg5K` (`docs/entwurf-layout/`), variant A "Im Gespräch" of two: "Ich nehme Variante A". The owner's wish behind it, 2026-12-08: "dass der Denk- und Toolaufrufsprozess klarer und besser dargestellt wird". Variant B, the way in a window beside the talk and the answer held back until checked, was turned down and stays in the drafts and in `issues/203-chat-process-drafted.md`. Built by #204.

**The way stands in the talk**, in the one centered column of #90, as lines above the answer: each line a mark, a word, what it asked, what it found and its time; unfolded, its content stands behind a thin line at its left. The answer is written into the talk as the model writes it. At every step the same place, after Claude Desktop.

- **The states, each a word and a mark:** "Gefragt" (a ring), "Modell lädt" and then "Modell geladen", "Denkt" with its text and then "Gedacht", "Überlegt" with its time and no text while thinking is off, the lookup in words with what it asks as chips and "läuft", the lookup with what it found and its time, "Schreibt". The spinner of `Button.tsx` marks what runs, a check what is done.
- **No amount looks checked before it is.** While the answer grows, every amount stands muted in a dashed frame, never bold, and "Ungeprüft" with a ring stands under the text. The check turns them bold with their marks. When the check replaces the answer, the text gives way to the fixed sentence of the core and "Ersetzt · 1 Betrag ohne Abfrage ›" says why, with the amount that was in no lookup when unfolded.
- **Stopping:** the send button of the field is the stop square while a question runs. A stopped question keeps its lines with "Gestoppt", its time and "Erneut fragen" until the chat is left: the core keeps nothing of it.
- **A failure** stands under the steps done before it, with the danger dot, its sentence and "Erneut versuchen" (rule 16).
- **Checked:** "n Beträge geprüft ›" unfolds which amount was checked against which step ("498,30 € · Einnahmen und Ausgaben · Juli"), from `proofs`.
- **Later** the way is one line above its answer, "2 Schritte · 6,4 s ›", which unfolds it.
- **Thinking off** (the default of `chat::THINKING`) shows no line "Gedacht" and misses nothing; thinking is never checked and its amounts never carry a mark.

| Step | What the way shows |
|---|---|
| S (1280 × 832, column 640 px) | the lines, one time per step, the last sentence of the thinking while it runs, "Gedacht" folded. Only the step that just ended unfolds by itself, with 3 rows. Once checked the way folds to its one line |
| M (2560 × 1440, column 720 px) | adds "Modell geladen", what was asked as chips, the model's time and the lookup's apart ("Modell 0,8 s · Archiv 0,1 s"), the latest finished step unfolded with 5 rows, the last two lines of the thinking. Once checked the way folds |
| L (3840 × 2160, column 780 px) | every step unfolded with 10 rows and the months as bars, all of the thinking as written and kept open, the checked amounts unfolded, the folded line with the model's and the lookups' time apart. The way stays open after the check |
| XL (5120 × 1440, column 780 px) | adds day, party, category and account to each row and a strip of the time above the way: loading framed, thinking and the model in two grays, the lookups in the ink |

**Built (#204, 2026-12-14)** in `src/chat/Way.tsx` (the lines, one piece for a question that runs and an answer kept), `src/chat/Live.tsx` (the question while it runs) and `src/chat/wayLines.ts` (what was told, turned into lines). Live and kept draw the same lines from the same steps, so a chat opened again shows the way as it stood. The core gives the rows, the window reckons nothing; what the core tells and keeps stands in `decision-chat.md`, "A chat and what it keeps". The talk follows the end of a growing answer only while the owner has not scrolled up. A step folds by Enter and Space; a new step and the end are announced once in a status region outside the way, the growing text is `aria-busy`. The dev answers play a question through every state (`src/dev/answers/chatPlay.ts`, `&ask=…&play=` and the state), and `npm run check:views` holds each of them (`PLAYED_STATES` of `scripts/check-views/tables.mjs`).

**What differs from the draft**, each decided on the owner's behalf while the owner was away:

- **A step says what the core found in its line** ("2026 Ausgaben Lebensmittel: 3.412,18 € in 87 Buchungen"), not the shorter "87 Buchungen · 3.412,18 €" of the draft: the core gives one line of what a lookup found, and cutting it into parts would be a rule in the window.
- **A row's amount carries its sign as the core writes it** ("-64,12 €"), where the draft shows spending without one.
- **Chips are what the core asked:** query, year, month and the period compared. "je Monat" of the draft is not a part of what a lookup asks, so it is no chip.
- **A correction round has a line of its own,** "Korrigiert · 1 Betrag ohne Abfrage", when the check asks the model again; the draft knew only "Ersetzt" under the answer. The owner sees why the text started again.
- **"Abfrage nicht lesbar · 2×"** of the failure state is no line: the core tells no event for a call it cannot read, the failure sentence stands for it.
- **"Gedacht" has no time of its own:** the core tells the thinking without one, and its time is in the model's time of the step after it.
- **The checked amounts name the lookup and its chips** ("498,30 € · Verlauf · Lebensmittel · 2026"), not the row ("· Juli"): a proof names its step, not a row of it.
- **At S a finished step folds when the next call begins,** from M on when the text begins; both fold when the question ends, as the drafts of the failure and of stopping show.
- **The strip of the time at XL** stands only above a kept answer's way when it is open, not above a way that runs, whose times are not all known yet.
- **"Stoppen" stands only in the chat where the question runs;** another chat chosen meanwhile has its own field to ask.

**Pieces and motion:** the lines and their fold after Beautiful UI "Thinking State" and "Tool Chips", the caret after Beautiful UI "Streaming Text" (MIT, code adapted, rows in `decision-ui-libraries.md` with #204). The fold is the height of Motion, the swap of a replaced answer its opacity, both at their end under reduced motion; the spinner and the caret stand still. No new color: green for "geprüft", red for a failure and an amount in no lookup.

## The check of the views

`npm run check:views` (#51) opens every built view and sub page with the stand-in of the core in light and dark at 960 × 600, 1440 × 900 and 2560 × 1440, and every list empty, failing and loading, and fails on: running out sideways, a covered control, the content below a quarter of the height at 1440 × 900 (an empty state excepted), more than one primary button in the top bar, a state word outside rule 11. Since #55 it also counts the calls of `page_image` over 3 seconds for a question of "Prüfen" and a document in Dokumente at 150 % at 1600 × 900, at most 2 per page and one per thumbnail of the list, and the browser shows its scroll bars, because a hidden scroll bar hid the loop of #55 (`--still` runs this probe alone). Since #56 it opens an invented document of 32 pages at 100 % and fails when more than 4 of its pages are asked, a page is asked twice at one width while scrolling to the last, or the count does not end at "32 von 32". Since #60 it opens Dokumente with 5,000 invented rows and fails when the list takes more than 300 ms to show, a frame while scrolling takes more than 50 ms, or End does not choose the last row: a long list draws only the rows in view (`ui/virtual.ts`). Since #64 it scrolls "Umsätze" to its end and fails unless all 306 invented bookings show.

Since #91 it compares the blocks and the months of each account of Konten at the reference sizes, fails on a column that ends more than 24 px above the lower edge and on an account that takes a second line at S.

Since #90 it opens a chat of four questions, two of which made an "Aufstellung", and compares what stands open beside the talk at the reference sizes.

Since #104 it moves the pointer onto the first and the last mark of every chart with an amount in "Auswertungen" at the reference sizes of S, M and L and in "Umsätze" at M, and fails when no tip with an amount in euros appears, the tip runs out of the window, covers its mark, two tips stand at once, or the tip stays after the pointer left. Its self-test plants a tip pushed out of the window and a tip that never shows.

Since #219 it fails on two payments of the days ahead on Start that lie over each other and on a tag that runs out of it, and opens Start also with 60 documents at once (`view=start&busy`), a salary in two days (`&near`), money that does not last (`&short`) and nothing that waits (`&calm`). The lanes and the line of time of #89 and #95 are no longer compared, they left Start.

Since #88 it opens Dokumente with an invoice, a statement and a waiting document chosen (`&focus=`), compares the blocks of the invoice at the reference sizes with the table of #88, and counts the calls of `page_image` at XL for a statement of three pages: two pages side by side, asked once each, besides one call per small image of the list.

Since #87 it counts the months side by side of "Umsätze" at each reference size (1, 3, 4, 6) and fails on a row of a month wider than 760 px where the month stands as a column (`data-month-column`, #101), and its probe of #64 counts the 306 invented bookings shown after scrolling to the end.

Since #84 it opens every view also at the eight sizes 1280 × 832, 1470 × 956, 1710 × 1112, 1920 × 1080, 2560 × 1440, 3440 × 1440, 3840 × 2160 and 5120 × 1440, and fails on:

- a step on `data-step` of the frame other than the one the table of #84 gives for the size (the AppShell measures the step of every view, `useViewStep` hands it on).
- a row of a list wider than `--row-most` (1,200 px) or a row of a table wider than `--table-row-most` (2,400 px), both read from `tokens.css`. The widest rows of the drafts are about 710 px in a list and 2,392 px in a table of Steuern at 5K.
- a view marked `data-steps` (built in four steps, from #86 on) that leaves more than a third of its width empty at the reference size of a step. A view not yet built in steps only holds its rows to their greatest width, so the rule turns on with the issue that builds the view.
- a chart of `src/ui/Charts.tsx` with an amount and no `data-axis`, and a chart with a background, fill or stroke outside the ramp, the three states and the panel with its lines, hover and choice.

It then drags the window from 1,280 to 5,120 px and back in steps of 40 px with a row chosen in Dokumente, "Umsätze", "Wiederkehrend" and "Prüfen" and the year in "Auswertungen", and fails when the choice is lost or anything runs out sideways on the way. Every rule has its plant in `--self-test`.

It is a command of its own, not part of `scripts/check.mjs`: it takes about 8 minutes and a browser, the Edge or Chrome of the system or the Chrome for Testing in the cache of Playwright. A view is merged after it passes.

Found by the first run on 2026-12-01: the rows of "Umsätze" and "Wiederkehrend" were 4,476 px wide at 5120 × 1440. Their list column now stops at `--row-most`, and the rest stays empty at the right.

## What the owner decided with it

The draft asked nine questions, each with a proposal. The owner on 2026-11-27 on the proposals: "Deine Vorschläge gefallen mir aber soweit", then on the nine views drawn with them: "Gefällt mir sehr gut".

| Question | Decided |
|---|---|
| "Konten" or "Geld" | "Konten" |
| Bestellungen under Dokumente or Konten | under Dokumente |
| Kategorien in Einstellungen or in Konten | in Einstellungen. The category of one booking is still chosen at the booking |
| Money in green or with "+" | "+" without color |
| An arrow back after a jump | yes |
| Recurring payments | a page under Konten and a section in Auswertungen |
| Chat as a view or as a field over every view | a view |
| Einstellungen as a view or as a wide dialog, as in 1.0 | a view |
| Gehalt as a section of Auswertungen or as a view, as in 1.0 | a section |

## Why

- 1.0 rebuilt its look several times after views existed, and functions added on top of a view pushed its content off the screen (`decision-app-layout.md` there, "Content first"). 2.0 has the design system of #07, chosen by the owner, but until now no view was designed as a whole: the three built views put the pieces together while their functions arose, with six buttons in a row above Dokumente and settings as dialogs behind buttons.
- Twelve wishes of the owner on the running 1.0 are rules here from the start. The draft lists each with its rule ("Was 1.0 schon gelernt hat").
- 1.0 is a source of lessons and no limit. The owner on 2026-11-27: "Lass dich nicht zu weit von Version 1.0 eingrenzen."

One point departs from 1.0 knowingly. There the actions of a view stood in the top strip for a few hours, and the owner found the buttons too large for it and placed there only to fill it. For 2.0 the owner decided on 2026-11-25 that the top bar carries the page title and the buttons ([`decision-app-shell.md`](decision-app-shell.md)). Rule 2 follows the newer decision and keeps the lesson.

## What was shown

`src/entwurf/` draws the views from the pieces of `src/ui/` with invented data and without the core, as a page of its own in the dev server (`/src/entwurf/index.html`, without `?v=` it lists every view). Nothing imports it, so it is in no build and no release.

| File | What it draws |
|---|---|
| `Entwurf.tsx` | the nine views: Start, Prüfen (question), Dokumente, Konten, Umsätze, Auswertungen, Steuern, Chat, Einstellungen › Postfächer |
| `Unterseiten.tsx` | Prüfen (reasons, documents of a reason), Bestellungen, Wiederkehrend, the seven other pages of Einstellungen, and the states: empty, loading, error, damaged archive, the intake opened, the quick search, the arrow back |
| `Anpassen.tsx` | rules 23 to 27: a column dragged wider, the rail, a column folded away, the states hidden by the filter, the focus of Prüfen, a document read large, the sizes Groß and Klein |
| `Dialoge.tsx` | seven dialogs: deleting a document, renaming, picking the invoice of an order, restoring a snapshot, moving the archive, removing a mailbox, no longer watching a folder |

Seen by the owner as pictures on 2026-11-27: every view, sub page, state and dialog at 1440 × 900 in light, a part of them in dark, Start, Dokumente and Umsätze at 960 × 600, and the four menus. All of them were rendered in Chromium in light and dark.

**Removed on 2026-11-27 with #51**, once every view it drew was built; the drawing is in the history of git up to commit c4e63c9. **The drawn views are the picture a view is built after, not its code.** They hold no state and call nothing. They stay until the last view is built and go with #51.

Auswertungen is drawn only as a place: its sections and that every figure opens its bookings. How its charts look is chosen by the owner from variants (#37), within rule 12.

## Found in the pieces while drawing

Not changed in the draft, they are the work of #45:

- `Button` takes no `ref`, so it cannot be the trigger of a `Menu`. The draft uses a plain button of the same look.
- A dialog puts the focus on its close button first. It belongs on the safe action or on the field.
- A long entry stands close to the right edge of its menu.
- There is no switch, no segmented choice, no dense row, no row of gray shapes for loading and no row of a read value with its source. The draft draws each for itself.

## What belongs together (#73)

**Decided so far (2026-11-30):** the picture is a section "Zusammenhang" in the detail of a document and of a booking, opened on demand, drawn by the app from the core's cards and lines (`joined_of`), never arranged by the owner. Its lines are plain SVG of the design system, no package (`decision-ui-libraries.md` needs no row).

**Waits for the owner's pick** between two variants at real size with invented data, showcase page "Zusammenhang" (`src/showcase/Joined.tsx`, the dev app with `#gestaltung`):

| Variant | What it is |
|---|---|
| A Kette | each thing under the one it was reached from, indented, the line in the gutter, "Warum?" and "Rückgängig" under the card the line leads to |
| B Spalten | documents, bookings and the rest (account, party, order, tax) in three columns with drawn lines, the lines of the card under the pointer in the ink, its joins listed under the picture with "Warum?" and "Rückgängig" |

**Picked on 2026-11-30: B Spalten.** The owner left the pick to the supervising session ("Nimm die Variante, die mehr Sinn ergibt"), which looked at both in the showcase at 1440 px. B is a picture, as the issue asks, and shows the joins as they are (the Zahlungsbeleg belongs to the Rechnung and to the booking, a graph), where the chain forces a tree and repeats "Warum?" under every card at twice the height.

To set right in B before it goes into a view:

- Names are cut where they tell things apart ("Amazon 123-1234…"). A name wraps to two lines or the columns get the room, the full name is the title.
- The lines and the list of joins follow the keyboard focus as they follow the pointer, and every card is reached by Tab.
- The list under the picture doubles the kind ("Rechnung Rechnung Beispiel Musik …") and reads as a sentence. It becomes rows of two names with "Warum?" and "Rückgängig".
- To verify: that three columns fit the real width of the detail column of Dokumente and "Umsätze".

**Built on 2026-12-01** (`src/joined/Together.tsx`, `Picture.tsx`): what was set right in B, item by item:

- A name wraps to two lines and the card carries the full name as its title.
- Every card is a button reached by Tab, and focusing it draws its lines in the ink and lists its joins, as the pointer does.
- The list under the picture is rows of two names with a link mark between them ("mit" for a screen reader), the kind said once (`cardName`), each with "Warum?" and "Rückgängig".
- Three columns do not fit the detail: the column of "Umsätze" is 280 to 520 px wide and the values of Dokumente about as wide, which leaves about 65 px for a card at 340 px. So the section "Zusammenhang" in the detail says how much is joined ("Mit 6 weiteren verknüpft", or "Nichts verknüpft") and opens the picture on "Zeigen" in a dialog of the size "wide" (72rem), fixed in width. A click on a card closes the dialog and opens the thing in its view: a document in Dokumente, a booking in "Umsätze", an account with its bookings, a party as the filter of "Umsätze", each with the arrow back (#58). An order and a tax assignment open nothing yet: they have no view of their own to open in.

Variant A and the switch left the showcase and the code.

## Known limits

- **The sizes were not seen as a zoom of a window.** The pictures of Groß and Klein were taken with a smaller and a larger window at a higher and a lower density, which is what a zoom does. How Tauri zooms a webview is to be verified in #53.
- **UNVERIFIED in the app:** everything was seen in Chromium, nothing in the Tauri window, on Windows or on the Mac. WebView2 is Chromium. WKWebView is not, and the Mac is still unseen for the design system too (#08).
- The owner saw pictures, not a running app. A view is accepted when the owner has used it on the real archive, as every stage is (`spec/concept.md`, "One open stage").
- Drawn but not asked of the core: "Neu lesen lassen" at a document, "Buchung von Hand" in Umsätze, "Braucht keine Rechnung" at an order, "Beim Start öffnen" in Darstellung, "Als Tabelle exportieren". Each is named in the issue of its view as something to decide there, none is promised by this file.
- Decided on 2026-11-27 by Fable 5.2 on the owner's behalf (the owner was away and asked for that), the owner can change it:
  - "Neu lesen lassen": **no**. The readers read the same lines the same way, a better reader reaches the filed documents by itself (`READERS_VERSION`), a wrong value is corrected at the value in Prüfen, and a statement read again would store its bookings anew. The menu at a document holds "Umbenennen …", "Datei im Ordner zeigen" and "Löschen …".
  - "Braucht keine Rechnung" at an order: **yes**, undone by "Rückgängig" at the invoice of the order. The order then reads "vollständig", an invoice that comes after all is linked and counts over it (#46, migration 0027).
  - "Buchung von Hand": **not now**. Every account has statements, a booking by hand would double one once the statement comes. Accounts without statements (cash) need their own kind, an issue of its own when the owner asks. Built by #68 on 2026-12-01 as that kind: only an account without statements takes bookings by hand (`knowledge/decision-statements.md`, "Accounts without statements").
  - "Konto umbenennen …" in the menu of an account: **yes** (#48).

## Rejected

- **Building the views first and designing afterwards.** That is what 1.0 did.
- **Einstellungen as a wide dialog**, as in 1.0: the path could not show where the owner is, and rule 18 keeps lists out of dialogs.
- **A routing package** (see "How one moves").
- **Titles over the groups of the sidebar**, as in 1.0 ("Überblick", "Finanzen", "Eingang"): eight views read without them, and a label above content that needs none is what the skill `frontend-design` names as a mark of a templated page.
- **Folding the sections of an overview** (what was filed on Start, the categories of Auswertungen): it makes a calm view restless, and an overview is short enough to scroll.
- **A fold at 1200 px wide:** with the size Groß a window of 1440 px is 1252 px wide, and three columns left the page 145 px. The fold stands at 1300 px, and #53 holds the page at 320 px at least.
- **Toasts** for feedback (Sonner stays out): in 1.0 one covered the actions of a row.

## Deleting says truly what goes (#129, 2026-12-02)

Found in the bug hunt of the night: the question before deleting several documents, also one chosen by "Entf", said "Die Buchungen im Konto" stay, while the bookings of a statement go with it. The question now names them as going whenever a statement is among the documents (`deleteConsequences`), and "Abbrechen" clears a failure as Escape does. The deletion of several documents is one change (`documents::in_savepoint`, a savepoint so it nests): a failure in the middle leaves every document as it was, and the files go to the Papierkorb only once the change holds. The page images of a deleted document go with it, its name in the Papierkorb is cut to 120 letters and numbered when taken, and a file that cannot be moved is logged. Moves and links are looked for again afterwards.

## Umsätze keeps its months and filters together (#131, 2026-12-02)

Found in the bug hunt of the night: the month reached with "‹ Früher" stayed after a filter, the search, a jump or the account changed, so the list looked empty and "Später" was off; a change of any of them now goes back to the newest months. At S a reload after a change (a category, an intake event) collapsed the scrolled list to three months and dropped the chosen booking; it reloads as many months as were loaded. After a jump from Auswertungen the owner's own Zeitraum, Richtung and Kategorie were ignored while their marks showed; a choice of the owner now wins over the jump's of the same kind. While a change of filter loads, the end of the list at S loads no more of the old filter, and a marked day no longer shown is no mark, so the strip of days stays in reach of the keyboard.

## Konten shows each month right and current (#132, 2026-12-02)

Found in the bug hunt of the night: a month counted as covered when only the day of a statement's old balance fell in it, so a missing February showed as covered by the statement of March from 28.02., and the month before the first statement as "stimmt". A month is now covered only by a statement whose days after its old balance reach its last day (`account_months::covered`). The months, "Was den Konten fehlt" and the statements reload with the accounts on every intake event, and "Erneut versuchen" asks for them again; their failures stand apart from the list's. A move alone that came into an own account stood as a move out of it with a negative amount; it stands in its own direction, from "ein Konto ohne Auszüge".

## Start reckons to the salary from what is known (#133, 2026-12-02)

**Replaced on 2026-12-22 by "Start looks ahead" below (#219):** the rule to reckon from the last known day stays, now for each account apart.

Found in the bug hunt of the night: "Geht raus bis zum Gehalt" and "Tiefster Stand bis dahin" were summed in the window from the days of the line, which reached only as far as its width, so both stopped days before the salary; and the expected payments began tomorrow while the balance was the one of the last statement, so a payment due since then was lost. The core now reckons both up to the day before the next salary, from the day after the last known day (`recurring::known_until`), and gives none without a balance (`days::UntilSalary`). The line of days and "Kontostand heute" reload on an intake event.

## Start expects in spans (#172, 2026-12-02)

**Replaced on 2026-12-22 by "Start looks ahead" below (#219) in part:** the span, the everyday spending, the windows of the runs and the awaited payslip stay. The balance counts only giro and cash, and what is said below of the line, its boxes and its bands in the window is gone.

**Decided:** 2026-12-02 by the owner, who approved the plan: "bessere Prognosen", "besser Zeiträume statt genaue Daten (außer bei Abos), man kann ja nie 100% genau sein", and of the payslips of past years that stood on today "wenn dann möchte ich die anstehenden sehen". Applies to `src-tauri/src/days.rs`, `src-tauri/src/recurring.rs`, `src/start/`.

- **Where the expected begins.** The day after the last known day (`recurring::known_until`), not tomorrow. The booked line ends there, what follows is dashed, also the days up to today. "Kontostand heute" is "Kontostand" with "Stand TT.MM." when the last statement does not reach today, and the mark of today reads "heute etwa".
- **The everyday spending** (`everyday` in `days/expected.rs`): what the last 13 weeks before the last known day cost beside the bookings of recurring runs and the moves between own accounts. The usual week is the median, a thrifty and a dear week the lower and the upper quarter, so one large purchase moves nothing. Less than 4 weeks of bookings give none. It is spread over the days by the days passed, so no cent drifts.
- **The span** (`Outlook::forecast` in `days/expected.rs`): every expected day has a low and a high. Low takes what goes out on the earliest day of its window with the largest of its last amounts, what comes in on the latest day with the smallest, and dear weeks; high the other way round. A payment that has its day counts on that day in all three, so a salary a weekend may move does not swing through the span. So low ≤ expected ≤ high on every day, and the band widens with the days. It is a span of what the archive has seen, not a probability, and the window names none.
- **Windows of the runs** (`recurring::window_of`): how early and how late the last 12 payments came against the day the rhythm gave from the payment before, a missed one counted as two rhythms. A run whose window is at most 4 days has its day (a weekend moves a debit), and that is what the owner's "außer bei Abos" means in code: the rule is the run's own steadiness, not a kind the archive would have to guess. The span of the amount is the least and the most of the last 6.
- **A document of the past** stands no longer on the day it came: its own day (invoice date, date, the 28th of a payslip's month, the last day a statement covers, the latest any reader found) more than 62 days before. It still counts in "Abgelegt in 7 Tagen". A document without a date stands as before.
- **The payslip that is due is announced.** This replaces "No document is announced" above, for payslips only: of every month after the last filed payslip, at most 2 months back and 2 ahead, and only while the last payslip is at most 2 months old. Its window is read from the bookings linked to the last 6 payslips that have one (#24): the earliest and the latest day of the month they were paid on, 3 days wider at each end, in the month after its own that most of them were paid in. No run of the recurring payments is asked, a salary's run may have ended while the payslips go on. Without a linked booking: from the 25th to the 10th after the month. Without a filed payslip none is awaited, the archive does not know the owner files them. An invoice is still not announced: its rhythm per sender is not built.
- **The salary Start reckons to** is the largest income that comes monthly, a yearly one only when there is none: on a copy of the owner's archive the largest running income was a yearly one, and "bis zum Gehalt" reached months ahead.
- **In the window:** the band in `--cat-3`, an expected payment a dashed box that starts with its window, the days of the window tinted in `--selected`, the box wider where its words need it; at L its second line reads "etwa -85,00 €, 07. bis 14.11.". An awaited payslip is a dashed box over its window and opens Auswertungen › Gehalt. At S the list groups what is expected under the days of its window. No sentence was added to the view.
- **Not built:** a window per weekday or holiday, income that is no run, and the announcement of invoices.
- **Seen on a copy of the owner's archive** (2026-12-02, counts only): of 456 documents read that day 65 stand on it instead of every one; the run of the salary, which had ended with a month that paid much more, runs again and is expected (`decision-recurring.md`); the next payslip is awaited around the days the last six were paid on; `days::days` over 112 days takes 12 ms in a release build.

## Dokumente follows a change of kind and reads large on its own (#138, 2026-12-02)

Found in the bug hunt of the night: after "Art ändern …", a correction or its undo, the values, "Wert hinzufügen" and the reasons of filing stayed those from before; they load again after each change of the owner. The single "Art ändern …" offered 5 of the 9 kinds; it offers every kind of `describe.ts`. "Groß lesen" was a layer without focus, so the arrows also moved the selection in the list behind it and Entf and Enter reached the hidden row; it is a modal dialog of the system now, which takes and keeps the focus. A mail or a CSV ends "Groß lesen", which stayed set and opened by itself on the next PDF.

## Prüfen and its count stay current (#139, 2026-12-02)

Found in the bug hunt of the night: the count of "Prüfen" in the sidebar stayed after the owner corrected, filed, changed the kind of or deleted a waiting document in Dokumente, as only the intake told it; Dokumente now tells it after every reload of its list. "Prüfen" did not follow new waiting documents and reloads its reasons on an intake event. Another reason starts empty, an answer a newer request overtook is thrown away with its failure, and a failure clears on success. Keys with ⌘, Strg or Alt are left to the window, so ⌘K no longer also moves the selection. "1 Dokument ist abgelegt."

## Small fixes of the bug hunt (#141, 2026-12-02)

The small defects of the night, each fixed where it was: "Sichern" of the names compares with what was saved last; Einstellungen › Darstellung follows ⌘+, ⌘− and ⌘0, and a problem's dot is looked at again when the owner comes back to the window; the tip of the back arrow names the keys of the system; the quick search opens without the hits or the failure of the search before; the search of Dokumente keeps the list until its first answer and searches again on an intake event; a filter of Dokumente whose value left its options is cleared; a chart, a strip or a line whose chosen place is not shown keeps its tab stop; the keys of rows are unique. In the core: a value day in January of a booking of December is of the next year; a line's later date is read when its first match is none, and a year of two digits from 70 on is of the last century; the quick search folds the same accents in SQL as in Rust; the tray names its pause by the state also when it was switched in the window; the export takes the date the list shows; a template the archive refused says so; a model not installed on this machine is refused; a booking that gave way to itself and then to a twin hands over, and handing back takes the latest values of the owner.

## The app answers every touch (#218, 2026-12-22)

The pieces and their sources stand in [`decision-ui-libraries.md`](decision-ui-libraries.md), "Motion that answers".

- **Prüfen, a question:** once the core has taken the answer the page gets "GEPRÜFT" (or "GELÖSCHT") with the day and leaves the stack, and the next page lies under it. The stamp comes after the core, never before, so it cannot say what did not happen. A failed answer gets none.
- **The marks at the top** count the questions of this visit, one mark each up to 24, one bar above that.
- **Enter is "Ja", N is "Nein",** shown at the buttons. They press the button, so whatever guards it guards the key. A held key answers one question only, and a button reached by the keyboard keeps its own Enter.
- **After the last question** stands "Alles geprüft" with the number of questions, the time and what is filed. The time is left out past an hour, since the owner was away then. Who opens Prüfen with nothing waiting sees "Nichts zu prüfen" as before.
- **Start, the line of time** follows the pointer: the day and its balance are read anywhere on the line. At S they stand in a headline above it, so the least height of the chart at S grew from 144 to 204 px. From M on they stand at the pointer. A balance not known yet says "etwa".
- **Strg or ⌘ with 1 to 7** opens the views in the order of the sidebar. The bare digits stay with the readings in Prüfen.
- **Sounds** are off. The switch "Töne beim Prüfen" stands in Einstellungen › Darstellung and is kept on the computer.
- **The mark of the read place** takes its color from the light scheme in both, since the page under it is white in both. In dark mode it was white on white before.

## Start looks ahead (#219, 2026-12-22)

**Decided:** 2026-12-22 by the owner: Start is not to repeat "Auswertungen" and is to be "ein cool aussehender, nützlicher Startpunkt, der mir eine gute Übersicht bietet"; what is available counts "Nur Giro und Bargeld". Applies to `src-tauri/src/days.rs`, `src-tauri/src/pots.rs`, `src-tauri/src/news.rs`, `src/start/`.

- **Start looks ahead, "Auswertungen" looks back.** No booked day stands on Start, so the two never show the same thing.
- **What is available** (`days::ahead`) is the lowest expected balance before the next salary, not the balance of today: money that is due to go out is not available. Only giro and cash hold it. What is spent by card counts as everyday spending, the open balance of the card does not. A regular move to savings or shares (`recurring/moves.rs`) goes out like a payment, since the owner means to make it.
- **Each account is reckoned from its own last known day** (`days/purses.rs`), so an account with an older statement does not hold the others back. An account at 0 or silent for more than 100 days spends nothing by itself.
- **A salary fewer than 10 days away** lets the way go on to the one after it, because two days say little. The figure stays the one until the next salary.
- **A salary with a window** counts on its day at best, never earlier: money that may come early is not available early.
- **The course** (`Available.tsx`, `course.ts`): what is expected to be left on each day, on an axis of euros. It runs down with the everyday spending, steps straight down at a payment and up in green at a salary, and what is missing lies in red under zero. The amount is written on it for today, for the lowest day (bold, with its point) and after the payments, the largest first, where there is room. The dates of the Mondays stand under it. It replaced a river without an axis, as wide as the money left, on the day it was built: the owner could read nothing concrete from it ("irgendwie kann ich aus der Prognose noch nicht wirklich was konkretes herauslesen").
- **The figure says what it is made of:** the last known balance, the payments with their number, the everyday, and money that comes in where there is some. The parts add up to the day's balance (`partsOf`). For a day under the pointer, the arrow keys or a payment in focus the figure and its parts are those of that day, and a slip at the course names its payments, also those that find no room for a name and are a dot.
- **Quiet colors** ("etwas dezenter in der Farbgebung"): the area is a light gray, only its line is dark. Red and green are lines and a tint, never a wide full area.
- **The low end stands only in words,** as the span under the parts. The weeks of the owner's archive differ much and the salary has a window, so the low end lies far below the course; drawn as the core of the river it was a thread nearly everywhere.
- **The two panels at the foot share the height that is left** and a long list scrolls inside its panel, so the view itself does not scroll at a reference size. A row is at most `--row-most` wide.
- **Known limits:** money the owner moves in from savings when needed is not foreseen, so the lower end of the span can fall below zero although it never will. The everyday spending is the usual week of 13, a holiday is not known.
- **New since the last visit** (`lastVisit.ts`): a visit lasts 3 hours, so the news do not vanish on the second look of a morning. The time is kept in the window's storage and not in the archive, since it says nothing of the owner's money. Without anything new the last documents stand there.
- **With nothing waiting** the sheets with the stamp of "Prüfen" (#218) stand small in the panel (`StampedSheets.tsx`), the one place besides Prüfen that uses them.
