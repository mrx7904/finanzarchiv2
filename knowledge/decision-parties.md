# Decision: parties and their categories

**Decided:** 2026-11-26 (#25, FA-30), the list of categories as the owner asked for it · applies to `src-tauri/src/parties.rs`, the tables `parties`, `party_aliases`, `categories`, `corrections` (migration 0013), `bookings.party_id`, `bookings.category_id`, `documents.party_id`

## Decision

- A party is who money goes to or comes from. Each spelling is an alias, matched by its folded form: the legal form left out (`naming::without_legal_form`), lower case, only letters and digits. So "Testhaus Energie AG", "TESTHAUS ENERGIE" and "Testhaus-Energie AG," are one party. A new spelling joins a party by the IBAN beside it: the IBAN of the other side named in the purpose of a booking, or the IBAN of a document. Otherwise a new spelling is a new party, named by its spelling without the legal form.
- Every booking with another side gets its party when its statement is read, and every filed invoice, receipt and payslip gets the party of its sender or employer (`parties::assign`, in the transaction of the stage). `READERS_VERSION` 5 gives the bookings already read their parties.
- **Categories.** The owner asked on 2026-11-26 for "eine sinnvolle Liste mit 20-30 Kategorien, welche man in der App anpassen und erweitern kann". `parties::DEFAULT_CATEGORIES` holds 28 categories:
  - 5 for money in, starting with "Gehalt und Lohn";
  - 23 for money out, from "Miete und Wohnen" to "Sonstige Ausgaben".

  The archive gets them once, a new one and one from before. Renaming, removing and adding are in the core (a name is needed, and the same name twice is refused), the dialog comes with the views of #26. A removed category leaves its parties and bookings without one.
- **A booking takes the category of its party** unless the owner gave the booking its own (`category_of`). "Für alle von …" sets the party's category and lets the booking follow it. Each choice is a row of `corrections`, the record the rule reads. "Wie der Partner" in the category of a booking lets it follow its party again (`booking_follows_party`, `parties::follow_party`, #215): its own category and "Keine" end, and its own choice in `corrections` is marked undone.
- **A card payment's shop (#98, 2026-12-01).** Folding leaves out what a card payment prints around a shop's name: a card word before it ("VISA"), a store number of three or more figures before or after it, a thanks ("SAGT DANKE 035041") and a trailing "station"; a short number, a number alone and a word with figures stay (`parties::shop_name`). The spellings read before are folded again at each start (`parties::refold`); parties that now fold alike are merged into the one with the owner's category, else the one with the most bookings, each merge a correction "Rückgängig" takes back. A party the owner parted keeps its spellings, and a spelling that joins another is kept marked (`folded` with "#id") so it shows and matches nothing of its own. Seen on the owner's archive: 16 shops stood as several parties each, one of them ten times.
- **A reference is no party (#98).** A SEPA reference ("EREF:", "MREF:", "CRED:", "SVWZ+" …) folds to nothing, and a PayPal payee stops where the references begin; a purpose without the payee's name gives none. Bookings once given a reference as payee go back to their other side at start. Seen on the owner's archive: 30 such parties.
- **Merging and splitting.** Merging moves the spellings, bookings and documents of one party to another. Splitting gives a spelling its own party with the bookings of that spelling. Each is a correction with what it moved, and `undo` moves it back.

- **In the window** (#66): the page "Partner" of Einstellungen lists every party that holds a spelling, a booking or a document (`parties::overview::list`), so a party a join emptied is gone. "Zusammenführen …" keeps the chosen party, its name and its category; the other goes into it. "Abtrennen" and "Rückgängig" are `split` and `undo`. "Umbenennen …" sets the name only, a spelling read later joins by its alias and leaves the name. A category set there is the owner's (`category_by = 'owner'`) and a correction.

## Measured on 2026-11-26

The owner's archive (a copy, migrated and read again, counts only):

| What | Count |
|---|---|
| Parties | 160 |
| Spellings | 165 |
| Bookings with another side that have a party | 1,885 of 1,894 (the rest have only digits or signs as their other side) |
| Filed documents with a party | 19 of 19 |
| Categories | 28 |
| Bookings with a category | 0, until the owner chooses |

# Decision: the model gives the parties their categories

**Decided:** 2026-11-26 (#43, FA-46), the owner: "Sorge dafür dass das Modell gut die Kategorien zuordnen kann", no explanations in the window · applies to `src-tauri/src/categorize.rs`, `parties::payee_of`, `parties::payees`, `parties.category_by` and `parties.category_asked_at` (migration 0022)

## Decision

- **Asked per party, once.** A party without a category, never asked and with bookings, is asked: its name, the count of bookings in and out, a typical amount, the rhythm (weekly to yearly), the kinds of booking, up to six purposes and the senders of its documents (`categorize::context_of`). The model answers one category of the list or "keine". `category_asked_at` marks it asked, so a "keine" is not asked again.
- **The owner wins.** A category the owner chose, also none, is `category_by = 'owner'` and the model never touches it; categories from before the migration count as the owner's. The model's own are `'model'`.
- **The code checks the model.** A category against the direction of most of the party's bookings (an income category for a party that is paid) is dropped. Payment services (PayPal, Klarna, Amazon Pay and the like) get none without asking: their payee tells.
- **A payment service's payee is the party.** A bank prints the payee into the purpose of a PayPal booking ("… .PP/. Beispiel Musik, Ihr Einkauf bei Beispiel Musik"). `parties::payee_of` reads it, and the booking's party is that payee, when it is read and once at start for the bookings read before (`parties::payees`), unless the booking has a category of its own.
- **A purpose the bank wrapped.** The bank wraps a purpose at a fixed width and so may split a word: "Ihr Einka uf bei". Seen by the owner on 2026-12-02 on a tip booking that kept the link of another seller's receipt. Each letter of the three words may stand apart from the next by one space (`PAYEE_AFTER` in `parties/payees.rs`). This stood only in a comment of `parties.rs` until #177.
- **Rules before the model (#100, 2026-12-01).** A well-known name takes its category by rule before the model is asked (`RULES` in `categorize/words.rs`, compared at the start of a word): supermarkets, drugstores, restaurants and fast food, filling stations and parking, trains, subscriptions, games and cinemas, telephone, clothing, pharmacies, savings, universities. A rule whose category does not fit the direction of most bookings gives none, and the model is not asked: money saved that comes in on a savings account has no category. At each start the rules stand above what the model gave before (`rules_over_model`); the owner's choice is never touched. Why: on the owner's Mac with 8 GB the small model gave a savings party the category of groceries; the 31 of 31 measured above were the large model's.
- **A card's settlement and a bank's fee (#105, 2026-12-01).** The settlement of a credit card ("MASTERCARD Abrechnung", "Kreditkartenabrechnung") sums purchases of every kind: its bookings belong to the party "Kreditkartenabrechnung", which has no category and is never asked. A fee the bank books beside a purchase ("Auslandseinsatzentgelt", "Fremdwährungsentgelt", "Kontoführungsentgelt") belongs to the party "Bankentgelt" with "Bankgebühren" by rule, so the shop keeps its purchases alone. The model's "Bankgebühren" counts only for a party that looks like a bank or a fee (`looks_like_fees`), and a party it gave the fee before is asked once again at start, after the payees moved. Why: on the owner's archive the bank's party held only the 19 settlements and the small model made 8 shops abroad "Bankgebühren".
- **More by rule, a better question (#111, 2026-12-01).** The owner: "mir sind noch zu viele Rechnungen nicht richtig oder gar nicht kategorisiert. Das muss besser werden."
  - **Amazon is a shop.** "Amazon Payments Europe" collects for Amazon's own marketplace, so it is no payment service, only "Amazon Pay" as a word of its own is (`payment_service`). Amazon takes "Sonstige Ausgaben" by rule, the category whose hint names it. "Amazon Digital", "Amazon Media", "Amazon Prime" and "Prime Video" take "Abos und Medien". Of several rule words found the longest wins, so "amazon digital" beats "amazon" and "aldi talk" beats "aldi".
  - **General words of a trade.** `RULES` holds, besides brands, the words a careful bookkeeper files by: restaurant, gastro, gaststätte, brauhaus, bar, raststätte, bäckerei, confiserie, baumarkt, drogerie, schuhe, hotel, taxi, optik, klinik and the like. A word ending in a space ends there, also at the end of the name ("gastro " is no "Gastroenterologie"). Words that are also surnames or other trades stay out ("schuh", "otto", "müller"), and so do insurers and authorities, whose refunds come in and would meet a rule of spending.
  - **A cash machine by its purposes.** A party most of whose bookings name a cash machine ("GAA …", "Geldautomat", "Bargeld…", "Auszahlung GA") takes "Bargeld", unless it has more deposits than withdrawals (`cash_machine`, `rule_of`). A deposit then lowers "Bargeld" as a refund does.
  - **Rules above "keine".** `rules_over_model` also reaches parties the model asked and answered none for, never the owner's choice and never a payment service.
  - **The question.** The model gets the shop's name without card word and store number (`parties::shop_name`, the case kept) and a line when the bookings are card payments. A shop gets the closest category, "keine" only for a private person, an own account or a payment service whose payee is unknown. The checks of direction and fee stay.
  - **Asked once more.** Once per archive (`categorize.asked_again`), the parties answered none that no rule knows are asked again, never a party of the owner, a payment service or a party of moves only (`ask_again_once`).
  - **More payees.** A card payment at a till over a payment service ("Adyen", purpose "<shop>/<street>/<town>/DE <day> um <time>") belongs to its shop, so does "VISA PAYPAL *<shop>" (`payee_of`). A booking of a payment service without a payee takes the party of the invoice or receipt linked to it when they name one, the seller's invoice before the PayPal mail paired with it (`parties::payees_by_documents`), once at each start.
  - Why: on a copy of the owner's archive 329 of 1,646 counted spending bookings had no category, 145 of them Amazon's. After the steps, without the model, 141, most of the rest PayPal bookings without payee, transfers to the owner's own name and card settlements.
- **Card processors and "Sonstige Ausgaben" last (#116, 2026-12-01).** The owner asked why "Sonstige Ausgaben" 2026 held so much.
  - **A card processor is a payment service.** "DZ BANK" (a card abroad), "PAYONE", "Concardis", "Nexi", "Worldline", "SumUp" and the bare text "Lastschrift aus Kartenzahlung" as the other side name no shop; the shop stands at the till in the purpose, also as "<shop>/<town>/<country>/1 <day> / <time> Ortszeit" (`payee_of`). A payment service loses a category the model gave it before it was known as one (`rules_over_model`).
  - **The spelling of a bank.** A rule compares with the umlauts written out on both sides ("Dueruem" finds "dürüm"), and a word of 7 letters at least without an end of its own also inside the name without spaces, as a statement tears a word ("Filmp alast") or joins a trade to a name ("Beispielapotheke").
  - **More words of a trade.** Cuisines and snack bars, cinemas, bookshops, publishers, ride services, car rentals, sports brands, hosting, fresh markets and furniture. Surnames stay out as before ("burger", "hertz", "grill", "sixt" alone, "thalia" alone).
  - **The last choice.** The question says "Sonstige Ausgaben" is the last choice and never a restaurant, snack bar, cinema, bookshop, hotel, ride or food shop. Once per archive (`categorize.other_asked_again`) the parties the model put there that no rule knows are asked again, never the owner's choice (`ask_other_again_once`).
  - **Amazon stays.** The owner kept Amazon in "Sonstige Ausgaben"; only 4 of its 71 bookings of 2026 were linked to an invoice, so its items could not tell. Replaced by #121.
  - Why: on a copy of the owner's archive 146 bookings of 2026 were in "Sonstige Ausgaben", 71 Amazon's, 22 card payments under their processor, the rest the model's. After the steps, without the model, 71 there (Amazon, an electronics market, Apple), 48 wait for the next pass.
- **"Einkäufe und Elektronik" (#121, 2026-12-01).** The owner still saw a large sum under "Sonstige Ausgaben". Asked where Amazon and the electronics shops should go, the owner chose a category of their own.
  - **The category.** "Einkäufe und Elektronik", spending, after "Kleidung" (`parties::SHOPPING`). A new archive starts with it, an archive of before gets it once at open (`add_shopping_once`, setting `categories.shopping_added`), never again once the owner renamed or removed it.
  - **The rules.** The words of retailers with mixed goods and of electronics that pointed to "Sonstige Ausgaben" point to it (Amazon, eBay, MediaMarkt, Saturn, Apple Store, Cyberport and the like), with Galaxus, Digitec, MediaMarktSaturn's online shop, Otto, Alternate and Mindfactory. `rules_over_model` moves the parties at the next start. A few general words more: Steam's domain, the Czech word for a fare, Asian grocers, WH Smith. Merchants that only the owner's bookings name stay out of the code (public repository).
  - **The question.** The hint of "Sonstige Ausgaben" no longer names Amazon, it says "nur, wenn sonst keine Kategorie passt", and the question sends retailers with mixed goods and electronics to the new category. The parties the model put in "Sonstige Ausgaben" are asked once more (`categorize.other_asked_again.121`).
  - Why: on a copy of the owner's archive most of "Sonstige Ausgaben" of the year was Amazon, much of the rest electronics shops, a few shops the small model put there although a category fits. After the steps, without the model, nothing of the year was left there and 82 parties waited to be asked again.
- **Parties that are one (#117, 2026-12-01).** The owner: "Kannst du die Partner bitte einmal durchgehen? Da sind so viele Dopplungen".
  - **A chain is one party.** A store of a chain folds to the chain whatever its owner or place (`parties::chains::CHAINS`, matched at the start of the shop's name), never another business of it ("Lidl Connect", "ALDI TALK"), and the chain's party is named by the chain unless the owner named it (`name_chains`). Only chains with many stores and a name that is no surname are listed.
  - **Names alike are merged at start** (`merge_alike`), after the payees: the shorter name, compared word by word without legal forms, branch countries, numbers and what stands in brackets, is the start of the longer and starts with no word of a trade ("Restaurant", "Parken", "Bäckerei" begin many names); or a long word a card cut is the start of the longer's words joined; or two persons share first and last name with their vowels plain ("ö", "oe" and "o" are one). Kept apart: two categories, two categories by rule, a payment service and a shop, a party the owner parted, a pair whose merge the owner took back. The merged party is the one with the owner's category, else with a category, else with the most bookings; it keeps the group's category, and a longer form takes the shortest name without card word and store number. Each merge is a correction.
  - **A document follows its sender** as read now (`follow_senders`), so a document read better since #110 leaves the party its first reading made. A party whose name is no spelling in use is named by the most frequent one (`name_by_use`): its bookings' other sides that are spellings of it and its documents' senders. Never a name the owner gave (`named_by_app`: the name folds like one of its spellings).
  - **An entity an export left** ("+amp,", "&amp;") is its sign before folding.
  - Why: on a copy of the owner's archive 327 parties, 31 groups by their first word, one chain nine times. After the steps 280.
- **In the background.** A pass a minute and a half after start, then every ten minutes, 40 parties at a time, the archive locked only to read and to keep. The window shows only the category, no reason.

## Measured on 2026-11-26

`categorize::tests` with invented parties and a stub model: the owner's choice stays, a "keine" is not asked again, a category against the direction is dropped, a payment service is not asked, a payee is read from both shapes of purpose.

`examples/measure/` with `--reader categories`, 31 invented parties of public shops and services, a payment service and a private person: 31 of 31 right with `gemma4:12b-it-qat`.

A copy of the owner's archive, counts only, the model unloaded afterwards:

| What | Count |
|---|---|
| PayPal bookings given their payee as party | 478, 477 of them with a category after the pass |
| Parties asked | 264 in 128 s |
| Parties with a category by the model | 248 |
| Parties without one | 64: 45 only moves between own accounts, 6 payment services, 13 others |
| Counted bookings without a category | 398 of 1,730 (875 before #43) |

## Rules keep their categories, an error of the model is no answer (#147, 2026-12-02)

Found in the bug hunt of the night:
- The rules found their category by its name. After the owner renamed "Lebensmittel", a rule said "keine" at the next start, `rules_over_model` stripped every party it had given that category, and as they were marked asked the model never looked at them again. Now every category carries the key the rules know it by (`categories.rule_key`, migration 34: the name it had then), renaming leaves the key, and a rule whose category the owner removed gives no verdict, so the model is asked. A category the owner adds has no key and no rule gives it. The model is offered the categories by the same names.
- An error of the model (Ollama answering 500 or 503, a reply that is no JSON) was kept as the answer "keine" for good. Now only an answer counts: a server error is `ModelError::Busy`, which waits, and any error ends the pass, so the party is asked at the next one.
- Words of the rules that are also names of persons ("aldi", "wolt", "shell", "zara", "cafe" and some more in `ALSO_NAMES`) count only as a whole word, and a payment service only at the start of a word.

## "Keine" for a booking, and the spellings `refold` marked (#149, 2026-12-02)

Found in the bug hunt of the night:
- "Keine" for one booking wrote no category, which follows the party, so the party's category still showed and counted while the window said it was taken. A booking now holds "no category" apart from "follow the party" (`bookings.no_category`, migration 35); every query of the effective category reads `iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))`. A category chosen for the booking, or "Für alle von …", ends it; a twin that takes over the booking's place takes it too.
- A spelling `refold` marked ("key#id") matched no text by its key, so splitting it off moved no booking and Partner showed it with 0 bookings. Such a spelling now counts and takes the bookings and documents of that very spelling (`parties::of_spelling`). Not done: giving the split spelling its own key, as the key belongs to the spelling kept; its later bookings go by that key to the party it was split from.

## Merging parties respects what the owner decided (#148, 2026-12-02)

Found in the bug hunt of the night:
- `merge_alike` joined pairs one by one, so a third party alike two others brought together what the owner had kept apart, and two rules or a payment service and a shop could meet through a third. A pair now joins two groups only when every two of their members may stand together.
- The owner's "no category" was no choice to it: the model's category of an alike party was set on it. It now counts as a choice, so the two stay apart, and a group's category is never set on a party whose category the owner chose.
- "Autohaus Meyer Beispielstadt" and "Autohaus Schulz Beispielstadt" counted as one person's names; the words between the first and the last must now be found in the longer name too.
- The owner's "Umbenennen …" was named back at the next start when the new name folded like a spelling; a name the owner gave is marked (`parties.name_by_owner`, migration 36) and kept.
- A merge lost "Braucht keinen Beleg" and "ist keine" of the party it absorbed; both go with it. `refold` merged two parties with different categories of the owner; they stay two.
- At start the payees of PayPal bookings followed their documents before the documents followed their senders; `follow_senders` runs first now.
- "GmbH & Co. KG" written as "& Co KG", "+ Co. KG" or "u. Co. KG" folds as one.

Not done: the automatic merges listed at a party with "Rückgängig", and an undo that also moves back bookings the intake gave the party since.

## A pass that fails, a reply that is no answer and "Rückgängig" of a join (#189, 2026-12-07)

Found by #177 and settled by #189, each with its test:
- A pass of the categories that cannot read the archive or keep what it chose ends as a failure: the log says "Die Kategorien der Partner ließen sich nicht lesen oder behalten", and the passes wait for their next time as for a model that did not answer. Before, the loop asked the same party again at once.
- Only a reply that names a category of the list or "keine" is an answer. A reply that is no JSON, names no category or one outside the list is an error of the model, so the party waits for the next pass. Ollama hands on whatever text the model wrote, so this is held in `categorize::ask`.
- The direction of a party is counted once (`categorize::question::Directions`), in a pass and at the start alike: from the bookings that count, and an amount of 0 is neither money in nor money out (on the owner's behalf).
- A join keeps what it moved besides spellings, bookings and documents, the invoices the person paid, the rules of "Künftig immer", "Braucht keinen Beleg" and "ist keine", and "Rückgängig" gives all of it back. A record that cannot be read is refused and the join stays. Joins recorded before give back their spellings, bookings and documents only (on the owner's behalf: what else they moved was not recorded).
- Whether the owner named a party is never guessed: a query of it that fails ends the step that would rename the party, and the catch-up writes it to the log.

## A list that failed in "Partner" and "Rückgängig" refused (#194, 2026-12-07)

- The page keeps nothing of a list that could not be read (`partyListOf` of `src/settings/partyRows.ts`). Its sentence stands at the top of the list with "Erneut versuchen", which reads the parties and the categories again, and the partners stand under it when they came.
- Without the categories no partner is called "Ohne Kategorie": the rows show the name only, and the row "Kategorie" of the editor says "Nicht geladen" in place of the field, which would offer "Keine" for a category it does not know (on the owner's behalf).
- "Rückgängig" goes when the core refuses it (`undoEnds`): a correction taken back already or one whose record cannot be read is refused again on any later press. After a fault of the app it stays to be pressed again.

