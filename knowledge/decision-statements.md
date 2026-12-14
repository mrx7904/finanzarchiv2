# Decision: statements read by code, proved by their balance

**Decided:** 2026-11-26 (#20, FA-25), the lessons of 1.0 taken over without its values · applies to `src-tauri/src/statements/`, the tables `accounts`, `statements`, `bookings` (migration 0011), the check `check:balance`

## Decision

- A statement is read by code in the layout of its bank, never by the model. The balance is its proof: the old balance plus the bookings is the new balance to the cent (`check:balance`). A statement that adds up is filed by `file.checks-passed:1`. One that does not add up, or whose layout no reader knows, waits with the sums or the reason.
- The layouts are named by their form ("Layout A"), never by a bank (`decision-public-repository.md`). They were found from the owner's statements read masked on this computer (every digit a 9, every word outside a vocabulary of banking terms a `w`). Nothing of their content is in the repository.
- **Layout A** is a table with the heads "Bu-Tag Wert Vorgang":
  - A booking starts with its day and day of value ("dd.mm." each), then its kind, then the amount at the right with S (money out) or H (money in).
  - The indented lines below it are the other side (the first) and the purpose (the rest).
  - "alter Kontostand vom" and "neuer Kontostand vom" frame the table, and the bank's text after the table is no part of it.
  - "Übertrag auf/von Blatt" carries the table from page to page, and the head of each page is skipped up to its column heads.
  - The codes of the form at the left edge of the page are no part of it.
  - The year of a "dd.mm." comes from the closing day: a month after the closing month belongs to the year before.
  - The first statement of a new account prints "alter Kontostand" without a day. The balance then holds up to the day before its first booking.
- What is read goes into the tables:
  - `statements`: layout, number, both days, both balances and the sum of the bookings.
  - `bookings`: day, day of value, amount in whole cents with its sign, kind, other side, purpose, and the page and box of its first line.
  - Values for the name and the checks go into `field_values`: the bank as `sender`, the IBAN, the number, the period, both balances.

  Reading again replaces all of it.
- The first statement of an IBAN makes its account (`accounts`), named by the bank without its legal form and the last four characters of the IBAN.
- **Reading again keeps the owner's decisions (#126, 2026-12-02).** Read again for the same account, a statement keeps its row and its head (days, balances, number) is written anew. Bookings that read exactly as before stay. When any reads otherwise, the new bookings come in beside the old, each old booking hands what hangs on it to its new one (the same day and amount, the same text first, pair by pair, by `overlap::hand_over`: the owner's category and "Braucht keinen Beleg", links, moves also undone ones and the owner's "Umbuchung nach …", corrections, tax assignments), open questions of "Zahlung zuordnen" offer the new bookings, and only then the old ones go. Before, every booking went with all of it as soon as one booking read otherwise. Read for another account, the statement is read as new.
- The statements filed in stage 2 by `file.statement:1` are checked again at the next start (`checks::supersede_statement_rule`): the old decision is marked undone (which `check:undone` does not count), the document waits for the checks, and `READERS_VERSION` 4 reads its bookings.

## Measured on 2026-11-26

- Generated corpus, `npm run measure -- --reader statements`, results in `measurements/synthetic-statements.json`:
  - the 3 statements of layout A have their balances, IBAN and every one of 41 bookings right (day, amount, other side, kind), and all add up;
  - the 3 of an unknown layout are read as none, as they should be;
  - the corpus has a statement over two pages with a carry, and a December booking in January.
- The owner's archive (a copy, counts only):
  - 110 of 110 statements read, 110 of 110 adding up to the cent, 1,924 bookings, 3 accounts;
  - 1,894 of the bookings with another side, the rest are closings and the like;
  - on the run of the start of the new version, all 110 were filed by `check:balance` and their 110 decisions of stage 2 superseded.

## Statements as CSV, CSV before PDF (#21)

- **Layout B** is a CSV export:
  - Cells are split by ";", and a quote opens a quoted cell only at its start.
  - The text is UTF-8 (its BOM dropped) or Windows-1252, as the owner's bank writes it.
  - Above the table stand lines of key and value: "Umsatzanzeige", "IBAN", "Kontoname", "Bank", "Zeitraum" ("dd.mm.yyyy - dd.mm.yyyy") and "Saldo".
  - The table is headed "Buchung;…;Saldo;Währung;Betrag;Währung" and lists the bookings newest first, each with the balance after it. They are stored oldest first.
  - The old balance is the oldest booking's balance after it minus its amount, the new one the "Saldo" of the head. The period starts the day before "Zeitraum" begins, as a PDF's old balance does.
  - Proved like a PDF by `check:balance`.
- The intake takes a `.csv` only when its bytes read as layout B (`FileType::Csv`, detected from the content, never the name). Any other CSV is refused at the door as before.
- Its lines are kept as the lines of one page (`text_state` `table`), so the readers, the checks and the name work on it as on a PDF. The stage `classified` gives it the kind statement by its layout.
- The table `documents` was built anew to allow `csv` (migration 0012). Since then the migration runner turns the foreign keys off while migrations run and checks them with `PRAGMA foreign_key_check` before each commit, as SQLite recommends for a changed CHECK.
- **Two CSV exports that overlap (#97, 2026-12-01, superseded by #122 below):** a booking of a CSV with the same day, amount, other side and purpose as a counting booking of another CSV of its account is the same booking, pair by pair, so a day with two equal bookings keeps two. The booking of the export stored later gives way (`replaced_by`), and removing the earlier export lets it count again. The exports read before are joined once at each start (`join_overlapping_csv`). Found on the owner's archive: two exports per account three weeks apart, 63 bookings counted twice.
- **Moves found, also alone (#108, 2026-12-01).** The bank of an account is the other side of a booking only when its folded name starts the other's or the other's starts it ("ING" is not the bank of "Kleingeld …"). Several moves of one amount on one day pair in the order booked when as many go out of one account as come into the other. A booking the bank marks as a move ("Umbuchung" as its kind, "interne Umbuchung" in its purpose) with no other half in the archive is a move alone (`move.marked-alone:1`, no `in_booking`), made anew at each search so an other half read later takes its place. The search runs again at each start. On the owner's archive: 60 moves more, 64 bookings had counted as spending.
- **A statement reckons whole (#115, 2026-12-01).** The reckoning of a statement in Konten takes every booking printed on it, also a twin another export or a CSV counts in its place; the account and the evaluations count each booking once. Which export counts was the earlier one until #122. Why: on the owner's archive two overlapping exports of the direct bank each showed a difference the owner could not resolve.
- **CSV before PDF (superseded by #122 below):** a booking of another statement of the same account with the same day and amount is the same booking, when it is the only such one of the day on both sides. The CSV's booking counts, the PDF's stays as `replaced_by` it. Reading a statement again, or removing it, lets the bookings it replaced count again.
- **The newer statement counts (#122, 2026-12-01).** The owner: "Bei CSV oder PDF kann es sein, dass sich mal die Zeiträume überschneiden. Das aktuellere Dokument soll dann für die einzelnen Buchungen zählen." One rule for every pair of statements of an account, PDF or CSV (`statements::overlap`):
  - A statement speaks for the days after its old balance up to its new one. Newer is the later new balance, then the statement read later.
  - A booking of an older statement on a day a newer one speaks for gives way: to its twin there (the same day and amount, the same other side and purpose first, pair by pair), or to itself where the newer statement has none (`replaced_by` = its own id), since the newer one is right for those days.
  - A bank dates some bookings with the day of the old balance (see #22). An older statement's twin of such a booking gives way too, with the same text when both have one layout, so two statements of a bank's run that follow each other never take a booking from each other.
  - It is worked out anew for the whole account after every statement stored or removed, and for every account at each start (`overlap::join_all`), so the order of reading never matters.
  - A booking that gives way to its twin hands over what hangs on it: its links, its move, the owner's corrections, its tax assignment, its own category and "Braucht keinen Beleg" (`overlap::hand_over`). Removing the newer statement hands it back to the twin it took it from.
  - The counted balance at the end of a statement (`accounts::findings`) applies the rule to the statements up to it, so a later statement does not take a booking from the reckoning of an earlier one.
  - Why: two PDFs of an account that overlapped (a statement on demand beside the monthly one) were not joined at all, and of two CSV exports the earlier counted though the later is the bank's last word.
- **Shown as a table (#102, 2026-12-01):** a CSV has no page to render, so where a PDF shows its page (the page column of Dokumente, "Auszug zeigen" in the detail of a booking) a CSV shows its table: the account, its IBAN in groups of four, the bank, the period and the closing balance, then the bookings newest first as the file lists them, each with its balance. The core reads the stored lines again with `layout_b::table`, the one parser that `layout_b::read` also uses, and hands the rows as cents (`statement_table`), so the window parses nothing. A row leads to the booking read from its line, by the place its line was stored at, or to the booking that took it over (`replaced_by`). The owner on 2026-12-01: "bei Konten wird die CSV mir nicht in der Vorschau gezeigt".

### Measured on 2026-11-26

- Tests:
  - an invented CSV of layout B is read oldest first and adds up;
  - Windows-1252 and quotes are read;
  - any other CSV is refused;
  - a PDF and a CSV of the same account count their shared booking once, the CSV first, also after reading again, and the PDF's booking counts again without the CSV.
- The owner's two CSV files (copies, counts only): both taken at the door, read, and adding up to the cent, 315 bookings. They belong to accounts without PDF statements, so no booking was joined.
- A copy of the owner's archive migrated from version 10 to 12 with 0 broken foreign keys and its 132 documents.

## The balance of each account against the bank (#22)

- An account has one opening: a balance at the end of a day (`accounts.opening_day`, `opening_cents`). It is taken from the earliest statement of the account and moves back when an earlier one is read (`accounts::refresh_opening`, after every statement stored or removed). An opening the owner typed (`opening_source` `owner`) is never written over.
- `accounts::balance_on(account, day)` is the opening plus the bookings after its day up to the day, those another booking replaced left out. A booking of the earliest statement dated on the day of its old balance counts, its old balance does not hold it.
- `accounts::findings(account)` holds the archive against the bank:
  - for each statement, the counted balance at its end against the new balance it printed (`Differs`);
  - between two statements, a later start or another balance than the one the statement before ended with (`Gap`);
  - an account without an opening (`NoOpening`).

  Each finding has its German sentence. The counted balance at the end of a statement (`counted_through`) adds the bookings of every statement up to it, each with its own statement and not by day: the owner's bank dates some bookings with the closing day of the statement before, and counting them by day put them into that one (79 false differences on one account on the first run).
- Property tests: bookings in any order give the same balance, and a month cut into two statements gives the same as one, without a finding.

### Measured on 2026-11-26

The owner's archive (a copy, migrated and read again, counts only): all 3 accounts without a finding, each one's balance equal to the bank's last.

## Moves between own accounts (#23)

- A move is a pair of bookings in `booking_pairs` (migration 0014): the booking out of one own account and the booking into another. It records the rule, the values it saw, the time, and `undone_at`. A move counts in both balances and as neither income nor spending (`moves::is_move`).
- The rules, the surest first (more rules and the order of #171 in "Moves found whole (#171)" below):
  - `move.own-iban:1`: the other side or purpose names the IBAN (with a valid check sum) of another own account. Its other half is that account's booking of the same day and the opposite amount. Where no statement of that account covers the day, the app makes the half, marked `made_by`.
  - `move.marked:1`: the bank marks the booking as "Umbuchung". Its other half is the one booking of the opposite amount on another own account that day.
  - `move.same-day:1`: out of one own account and the same amount into another of the same bank on the same day.
- A pair found by `marked` or `same-day` must be clear from both sides: each half sees only the other. Two equal bookings on the same day make no pair.
- The bank itself is never an own account. A booking whose other side is the bank of its account (a fee, a dividend of a share of the bank) is no move, even when its purpose names an own IBAN (lesson of 1.0).
- The moves are found after every statement read (`moves::find`). When the statement of an account arrives, a half the app made for its days gives way to the statement's own booking, and the move is found again (`moves::give_way`). Without this, the order in which statements were read made 35 halves on the owner's archive where the statements had the real ones.
- "Rückgängig" (`moves::undo`) marks the pair undone, and the rules do not pair those bookings again. A half the app made stays for the record but counts no more.
- **A half the app made never outlives its pair (#125, 2026-12-02).** When the statement of the other half goes or is read anew, the pair goes and the half the app made by a rule with it (`moves::detach_pairs`); before, it stayed and counted as income. When the statement of its own account arrives, an undone pair stays as the owner's decision on the other booking alone, so the rules do not pair it again, and what still points at the half (a correction, a tax assignment, a link) is cleared before it goes, so the statement is never refused by a foreign key. The cash half of the owner's "Umbuchung nach …" is the owner's and is never removed by a rule. "Warum?" and "Rückgängig" in the window come with the views of #26.

### Measured on 2026-11-26

The owner's archive (a copy, counts only):

| What | Count |
|---|---|
| Moves | 97 (37 by own IBAN, 1 marked, 59 same day) |
| Halves made | 0 |
| Bookings marked "Umbuchung" that are paired | 73 of 99 |
| Accounts without a finding, each balance the bank's last | 3 of 3 |

The other 26 marked bookings most likely go to accounts at another bank, whose CSV files are not in the archive yet.

### Moves found whole (#171)

**Decided:** 2026-12-02, Required 5 and 6 by the owner's word, the rest as the issue required · applies to `src-tauri/src/moves.rs`, `depot::apply_rules`, `hand::move_to`, `joined::why`. No migration.

The owner saw the income of two months far too high in "Ausgaben je Monat"; in one of them a move through three own accounts counted once as income and once as spending. What changed, in `moves::find`:

- **Every search finds the pairs by amount anew (Required 1 and 7).** The pairs of `move.marked`, `move.same-day`, `move.own-name` and every half alone are taken back and found again with all bookings, at every search: after each statement stored or removed and once at each start. So the order in which statements were read never matters, and no flag for "once" is kept. A pair found again as it stood keeps its id and the time it was decided, so nothing moves in the window. What stays untouched: a pair by an own IBAN, the owner's "Umbuchung nach …" and "Künftig immer", and every pair taken back (a booking of an undone pair is never paired again, as before). The search runs in a savepoint, so it is whole or not at all, inside the transaction of a stage or alone.
- **Rounds, the surest rule first (Required 2).** Not booking by booking any more, where the first rule that fit a booking took its other half from a surer one. Each round runs over all free bookings: an own IBAN in the text, twice (the second time with the owner's names to break a tie); then the owner's full name; then the bank's mark; then the same amount on the same day at one bank; then "Künftig immer" (#160); last the halves alone. In a chain through three accounts each half finds the half that names it.
- **The owner's full name** (`moves::owner_names`): the other sides printed at least twice on the bookings of pairs by an own IBAN, two to four words of letters. Only the surest rule tells a name, so a pair by amount or by name never proves a name, and a half the app made tells none. Names are compared word by word without order or case ("Beispiel, Erika" is "Erika Beispiel"), and every word must agree: a relative of the same family name, or two names on one line, is not the owner. `readers::own_names` (#118) is the wider list for reading papers and stays as it was, without the wallet's payouts.
- **`move.own-name:1`** pairs a booking whose other side is the owner's full name with the booking of the opposite amount on another own account that day which speaks of it: its other side is the owner's name too, or its text names the IBAN of the first one's account. Other than `move.same-day` it reaches across banks.
- **A tie is broken by who speaks (Required 3).** Where several bookings fit, the one that speaks of the booking (the owner's name as its other side, or the IBAN of the booking's account in its text) wins when it is the only such one, and the pair must be as clear from its side. Otherwise nothing is paired, as before; equal parts of one money still pair in the order booked (#108).
- **A few days apart (Required 4).** The other half of a pair by an own IBAN is looked for on the same day first, then within 3 bank days (Monday to Friday, holidays are not known) or on the same value day. Where several fit and none speaks, none is taken and no half is made beside them.
- **A move with one side in the archive (Required 5 and 6), how it is stored.** A pair with `out_booking` the booking, whatever its direction, and no `in_booking`, as `move.marked-alone:1` has stored it since #108. No booking is made for the account outside the archive. So the booking stays in the balance of its account as the bank printed it and the account still meets the bank's balance, and since it is half of a pair every evaluation, sum and hint that leaves moves out leaves it out (they all ask `booking_pairs` for either column). "Was zwischen den eigenen Konten floss" shows it with "ein Konto ohne Auszüge" on the unknown side (#132). Weighed and dropped: a made half on an invented account "außerhalb" (it would show an account and a balance nobody has), and a column on the booking (every query that leaves moves out would need it too).
  - `move.own-name-alone:1`: the other side is the owner's full name and no round found another half. The owner on 2026-12-02: "Ja, als Umbuchung".
  - `move.wallet:1`: money in from PayPal whose purpose says "INSTANT TRANSFER", or begins with "ABBUCHUNG VOM PAYPAL-KONTO" after PayPal's own reference. The owner on 2026-12-02: "Als Umbuchung". A purpose that begins with a shop ("…, Ihr Einkauf bei …") is a refund and stays what it was. The text is compared without blanks, since the bank breaks its lines inside words.
  - Both leave a booking alone that the owner gave a category of its own or "keine Kategorie", or that a document is linked to: then the booking is what the owner or the link says. "Keine Umbuchung" takes each back for good.
  - They are made anew at each search, so a statement of the other account read later gives the booking its real other half. The owner's "Umbuchung nach …" and "Künftig immer" take the place of a half alone (`moves::release_alone`), and the detail of such a booking still offers "Umbuchung nach …".
- Each rule has its sentence for "Warum?" (`joined::why`), also `move.marked-alone`, which had none.
- **Estimated on a copy of the owner's archive** by a script that ports the rules, since the session that wrote this ran no build (counts only): no move of before is lost; 56 bookings more are moves (51 in, 5 out), of them 34 halves by the owner's name and 14 payouts of the wallet (3 instant, 11 "Abbuchung vom PayPal-Konto"); 1 pair by an own IBAN lies days apart; one name is known as the owner's, and two other names of the same family name (128 bookings) stay strangers; pairs by an own IBAN rise from 57 to 109 and those by the same day fall from 92 to 37, since the surer rule now comes first; no half is made. The measurement with the built app is open.

## Documents linked to their bookings (#24)

- A link is a row of `links` (migration 0015): the document, the booking, the part of the booking it takes, the rule, the values it saw, the time and `undone_at`. Bookings that are replaced, made by the app or half of a move are never linked.
- The rules, the surest first, their parameters in `links::parameters`:
  - `link.number:1`: the invoice number (at least 4 letters or digits, compared without signs) stands in the other side or purpose of a booking, within 5 days before the invoice date and 45 days after its due date. One booking may pay several invoices whose numbers it names, when their sum is its amount to the cent.
  - `link.party-amount:1`: the amount with the same party in those days.
  - `link.amount-name:1`: the amount in those days, and a word of the sender's name (4 letters or more, without the legal form) in the booking's text. The bank often spells the party otherwise than the document, so the parties of #25 are not the same.
  - `link.payslip:1`: a payslip's Netto from its employer in its month or the first 10 days after it.
- Where the amount fits in the days but no rule is sure, the document waits as a question in "Prüfen", in the group "Zahlung zuordnen" (`link_questions`): "Welche Buchung hat das Dokument von … bezahlt?". The bookings that fit are offered as buttons (keys 1 and 2), with "Keine davon". The answer is a link of `link.owner:1`, or no link.
- "Rückgängig" (`links::undo`) marks the link undone and leaves the document to the owner: the rules never link it again, and neither do they a document the owner answered.
- The rules run after every statement read and every document filed (`links::find`).
- Not built yet: one document paid in several parts. The owner's archive has no case of it.

### Measured on 2026-11-26

The owner's archive (a copy, counts only):

| What | Count |
|---|---|
| Filed invoices, receipts and payslips linked | 7 of 19 (4 by number, 3 by amount and name) |
| Questions in "Prüfen" | 2 |
| Left without a link | 10 |

Of the 10 without a link, 7 have no booking of their amount in the statements read: they were paid by another way, a card of another bank, PayPal or cash, which stage 4 brings in.

## Accounts and bookings in the window (#26)

- The sidebar has "Dokumente", "Prüfen" and "Konten". "Konten" lists each account: its name, its balance after every booking read, the bank's last balance with its day, and every finding of #22. A mark says whether they match ("stimmt") or not ("prüfen").
- "Alle Umsätze", or an account, opens "Umsätze". The path reads "Konten › <Konto> › Umsätze" (or "Konten › Alle Umsätze"), and "Konten" leads back.
- **"Umsätze"** lists the bookings newest first, 200 at a time ("Weitere laden"). They are filtered in the core (`list_bookings`) by period, category and a text in party, other side or purpose, so ten thousand bookings stay quick. The sums of the bookings found, money in and money out, leave the moves out.
- A booking opens to show:
  - its account, kind and purpose;
  - its category, own or the party's, to change, with "Für alle von …";
  - the documents linked to it, with "Warum?" (the rule in a sentence) and "Rückgängig";
  - the move it is half of, with "Warum?" and "Rückgängig";
  - the page of its statement.
- "Kategorien …" in "Konten" opens the dialog of the categories: rename, remove, add with their direction. A refused name shows its reason.
- An amount crosses to the window only as text ("1.234,56 €") and its direction, never as a number, as for every value (`decision-stack.md`).

## Accounts without statements (#68)

**Decided:** 2026-12-01 by Fable 5.2 and Claude on the owner's behalf, who handed the open issues over ("mach gerne alle offenen Issues fertig"); the owner can change it. `spec/concept.md`: "Cash and accounts without statements get bookings too". The deferral of 2026-11-27 rested on one risk, a booking by hand doubled once the statement comes, and named its own remedy, an account kind of its own.

- **An account without statements** is made by the owner ("Konto anlegen …" in Konten: a name, cash or another account, the balance it starts with on a day). It has no IBAN, and a statement finds its account by its IBAN (`statements::account_of`), so no statement can ever reach it; `accounts.by_hand` marks it (migration 33).
- **Only such an account takes bookings by hand** (`hand::add`, `bookings.made_by = 'owner'`): day, amount, direction, party, purpose, category. An account with statements refuses them, so nothing is doubled. A booking by hand counts in the evaluations, the recurring payments and the taxes as every booking does, can be linked to a document paid in cash, and shows "Von Hand gebucht, von dir".
- **A change and a removal are decisions of the owner with "Rückgängig"** (`hand_changes`): the change keeps the booking as it was; a removed booking stays for the record and counts no more by `replaced_by` itself, as a half of a move the app made does. Only the latest change of a booking can be taken back, so no later change is lost silently. A booking of a statement is never changed by hand.
- **"Umbuchung nach …"** at a booking of a statement, such as cash taken from the bank, makes the other half on the account without statements and the pair a move (FA-28): neither counts as income or spending, the statement's booking stays as the bank printed it, and the move's "Rückgängig" takes the half away.
- **"Konto umbenennen …" (#48).** The name only, bank and IBAN stay. A statement read later does not write over the name, it is set only for a new account (`accounts::rename`, `statements::account_of`). Decided by the session of #48 (Fable 5.2) for the owner. This stood only in a comment of `accounts.rs` until #177.
- **"Konto entfernen …" (#123, 2026-12-02).** The owner: "Kann keine manuell angelegte Bank wieder entfernen." An account without statements goes the way it came, from "Mehr" in its Umsätze and from its panel in Konten. The question names what goes: the account, its bookings by hand that count, its moves. With it go its bookings (also removed ones and their changes), the halves of its moves with the moves, the links and tax assignments of its bookings; the owner's corrections of them lose their booking (`hand::remove_account`, one transaction). The booking of a statement on the other side of a move stays as the bank printed it and counts again as income or spending, and a document that was linked looks for its booking again. There is no "Rückgängig", the question says what goes and the daily snapshot keeps the rest. An account with statements is refused: it goes only with its statements.
- **The opening of an account without statements is the start of its day (#127, 2026-12-02).** A balance and the days of an account counted bookings on the opening day only when they belonged to its earliest statement, so on an account without statements a booking by hand on the day the owner made it (by default today) never counted in its balance while the evaluations counted it. Now such an account's opening holds at the start of its day (`accounts::AFTER_OPENING`, shared by `balance_on` and `balances::of_account`), a booking by hand or a move into it before its opening is refused with the day, and "Startsaldo …" opens with the saved value and day, says "am Beginn des Tages" for such an account and saves by Enter.
- **The dialogs of bookings by hand keep what is typed (#130, 2026-12-02).** After "Löschen" of a booking by hand the list reloaded without it and its "Rückgängig" went with the detail; Umsätze now keeps "Buchung gelöscht. Rückgängig" in the detail's place until another booking is chosen. "Buchung ändern" took its values on every render of the list beside it, so a reload by the intake put back what the owner typed; it takes them only when it opens. Switching between Ausgabe and Einnahme clears a category of the other direction, which was saved unseen. The dialogs propose the local day (`localDay`), not the one of UTC.
- **"Startsaldo …"** in the menu of an account in Umsätze sets the balance it started with where its statements give none, as a value of the owner; one that comes from the first statement is never written over by it.
- **A depot kept by hand (#160, 2026-12-02).** The owner opened a fund depot that gets no statements. Decided as the issue proposed, the owner can change it · `src-tauri/src/depot.rs`, migration 0038, `src/money/HandDialogs.tsx`
  - **"Konto anlegen …" offers Depot**, an account without statements of the kind `depot` (#159): no IBAN, no statement expected, no month "fehlt".
  - **A deposit is a move.** "Umbuchung nach …" at the booking of the current account is now a small dialog: the account and the switch "Künftig immer". The move is the one of #68 (`hand::move_to`, `move.owner:1`).
  - **"Künftig immer" is a rule** (`move_rules`): the payee is known by an IBAN in the booking's text that is no own account's, else by the booking's party, and a booking with neither is refused before anything is moved. From the day of that booking on, every booking of a statement out of an own account to that payee is moved into the account by itself (`depot::apply_rules`, run at the end of every `moves::find` and at once when the rule is made). Each is a pair of `move.always:1` whose half the app made, with its sentence for "Warum?" (`joined::why`) and `moves::undo` for "Rückgängig", after which the rule does not take that booking again. Taking back the move the rule came from ends the rule, the moves it made stay. The rule holds for every account without statements, not only a depot. A merge of parties takes the rule along.
  - **The value of the depot** (`depot_values`): "Wert am …" stores whole cents, the day and `owner` as the only source the schema allows, so no reader writes one. A value of the same day replaces the owner's earlier word, a value before the opening is refused, and the last one can be taken away in the same dialog.
  - **The balance** (`accounts::balance_on`, `balances::of_account`): the last value up to the day, which holds at the end of its day, plus the bookings after that day. Before the first value it is what the bookings count (`accounts::counted_on`). Deposits stay bookings and values stay values, so Konten says "Eingezahlt" (the opening and every booking) and "Wert am …" apart (`depot::of`, `AccountRow.depot`).
  - **Removing the depot** takes its values, its rules and its "Nein" to proposed deposits with it (`hand::remove_account`).
  - Not built: prices, holdings, units, a reader for a depot statement, taxes of gains (out of scope of #160). No connection to the outside was added.
- **A depot finds its deposits and keeps its values by day (#206, 2026-12-09).** The owner made a depot by hand and found neither "Umbuchung nach …" at the booking nor "Wert am …", and the debit stayed spending. Decided on the owner's behalf (the owner was away and gave a free hand), the owner can change it · `src-tauri/src/depot/deposits.rs`, `depot::change_value`, migration 0043, `src/money/Depot.tsx`
  - **"Einzahlung?"** (`depot::deposits::proposed`): a depot proposes every booking of a statement out of an own account, from the opening of the depot on, that is half of no move (a half alone the app made gives way, as for "Künftig immer"), was never taken back by the owner and got no "Nein" at this depot, and whose category, its own or its party's, is "Sparen und Anlegen" or whose payee (party, or an IBAN that is no own account's) the owner already moved into this depot. It stands at the depot in Konten, newest first, with "Ja, Umbuchung" (`hand::move_to`), "Künftig immer" (the rule above) and "Nein". Nothing is moved before a "Ja": which fund company belongs to which depot is no sure case. A "Nein" is kept in `depot_declined` and not asked again, and "Rückgängig" of the move just made stands under the list, as the undone pair keeps the booking out of every later proposal.
  - **The first value has its word.** "Konto anlegen …" asks a depot "Wert" and "am", never "Startsaldo": the opening of a depot is zero on that day and the amount is its first value (`hand::create_account`). With the reckoning above, the last value up to a day plus the deposits after its day, a deposit moved in on the day of the first value is inside that value and one after it counts once, never twice. Migration 0043 turns the owner's opening of a depot made before into its first value, where that day has no value and no booking of its own, so a depot made with a "Startsaldo" and then paid into counts nothing twice either. "Eingezahlt" is then the deposits alone.
  - **The values as a list.** Konten shows every value with its day, newest first, at every step, in the place of the statements a depot has none of. "Wert am …" adds one on any day from the opening on, a row opens its value to be changed, also to another day (`depot::change_value`, one transaction), or removed. A value of a day that has one replaces it.
  - **The value is found, a "Nein" is taken back (2026-12-14, by the owner's word).** The owner used the depot and saw only its deposits: the button of the values stood under the list of proposed deposits and read like a line of it, and a "Nein" given to try it could not be taken back in the window. The button reads "Wert eintragen …" and stands in the line of the newest value, above the deposits, and Umsätze of a depot offers it beside "Buchung von Hand …" with the same dialog. The answer just given stands under the list with "Rückgängig", a move as before and now a "Nein" too (`depot::deposits::ask_again` deletes its row of `depot_declined`, so the booking is proposed again). An older "Nein" has no way back in the window.
  - **"Wertänderung seit …"** (`depot::gain`, asked by the owner on 2026-12-09 while the issue was built): the newest value less the first value and less the deposits and withdrawals after the first value's day up to the newest one's, shown under "Wert am …" once there are two values. Not "Wert" less "Eingezahlt": what stood in the depot before its first value is inside that value and is no gain. It is shown only, never income (`decision-evaluations.md`).
  - **Point 4 of the issue, reproduced with invented values** (`depot::never_counted`): the debit of a depot that is not moved counts as spending in "Sparen und Anlegen" (its party's category), in the figure "Ausgaben" of Auswertungen and of Start and in the spending of its day on Start, and the bridge "Vom Kontostand zum Kontostand" of Auswertungen shows it as a step of spending while the depot's value, which has no booking, stands as "Abweichung zur Bank". Moved, the bridge has neither.

## Kinds of accounts (#159)

**Decided:** 2026-12-02 by the owner's word, who saw an account of cooperative shares ("Geschäftsanteile") show a missing statement every month · applies to `src-tauri/src/accounts/kinds.rs`, `account_months.rs`, `accounts::findings`, migration 0037, `src/money/KindDialog.tsx`

- **An account has a kind** (`accounts.kind`): Girokonto (`giro`), Tagesgeld oder Sparkonto (`savings`), Kreditkarte (`card`), Geschäftsanteile (`shares`), Depot (`depot`), Bargeld (`cash`), Anderes (`other`). An account made from a statement starts as Girokonto. Migration 0037 builds `accounts` anew for the wider CHECK, by the pattern of 0012, and keeps every account and booking (`archive::migrations::tests`).
- **An account says what statements it expects** (`accounts.expects`): "wie die Auszüge" (`statements`, the median of #91, one month or a quarter), monatlich, vierteljährlich, jährlich or keine. Girokonto, Tagesgeld, Kreditkarte and Anderes start with "wie die Auszüge", Geschäftsanteile, Depot and Bargeld with "keine" (`Kind::default_expects`, the one place of the default). An account by hand expects none, whatever its kind, since no statement can reach it.
- **No gap where none is expected.** With "keine" no month is "fehlt" and `accounts::findings` raises no `Gap`. A month a statement covers keeps "stimmt" or "weicht ab", and a counted balance that differs from the bank's is still a finding. With "jährlich" a month is missing only once twelve months have passed since the last one covered, also between two statements, and a later start of the next statement is a gap only when more than a year lies between the two (`Expects::expects_between`). Monatlich and vierteljährlich fix the rhythm the median gave before, with the rules of #91 unchanged.
- **Start follows by itself:** its step "fehlt ein Kontoauszug" comes from `Finding::is_gap` alone. The sum of all accounts is untouched, every account with an opening counts.
- **"Kontoart …"** stands in the menu of the account in Umsätze beside "Konto umbenennen …" and at the chosen account in Konten: one dialog with the kind and, for an account with statements, the rhythm. Choosing a kind proposes its rhythm, the owner may choose another. The choices and their words come from the core (`account_kind_options`). The line under the state of an account in Konten says the rhythm in use: "monatlich", "vierteljährlich", "jährlich", or "ohne Auszüge".
- Tests (`account_months::tests`, `accounts::tests`) with invented accounts: one statement and "keine" has no month "fehlt", with "jährlich" the eleven months after it are open and the next is missing, a Girokonto still shows a gap of one month, and "keine" raises no `Gap`.

## Fewer questions which booking paid a document (#156, 2026-12-02)

The owner counted 45 in "Prüfen" where 9 documents waited: 36 were questions which booking paid a document. Traced on the owner's archive:

- **The nearest of several sure bookings** (`link.nearest:1`): when more than one booking of the amount in the days names the party or the sender, the one nearest the document's date is linked when the next lies 20 days further or more (`parameters::NEAREST_GAP`), as a subscription's next booking lies a month on. Two bookings closer together are still asked (a ride booked twice in two days).
- **A PayPal receipt and its one PayPal booking** (`link.paypal:1`): a receipt paid over PayPal (`paid_via`) whose days hold exactly one booking of its amount whose purpose names PayPal. The bank writes "…, Ihr Einkauf bei" without the payee for payments to persons.
- **An invoice and its receipt with one number** are a pair (`payments::pair_by_number`, `receipt.same-number:1`), and the other of a pair takes the booking the first was linked to (`link.pair:1`), so the receipt never takes this month's booking and the invoice the next month's.
- **Common words tell no party** (`parameters::COMMON_WORDS`): "Payment", "Europe", "Limited", "Services" and the like are no part of a name a booking is matched by. A payment service's receipt had been matched by "Payment" to the booking of a shop whose payment provider is a "Payment GmbH".
- **Since #163** a booking near the amount is asked about, a booking that names a number pays one or some of the documents it names, the documents and bookings are taken in a fixed order, and a pair of a receipt and an invoice of another gross shares one booking: `decision-payments.md`, "Linking where a person would".
- **An open question is decided again** at each pass of the rules, and the rules pass once at each start: a rule that is sure now links and the question goes. An answered question and an undone link stay the owner's.
