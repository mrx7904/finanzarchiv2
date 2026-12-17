# Decision: the chat

**Decided:** 2026-11-27 (#42, FA-45), taken over from 1.0 (`decision-chat.md` there), grown by #90, #134, #190, #194 and the block "A better chat" (#198 to #204), written whole on 2026-12-14 (#205) as the chat is. What was decided on the way and no longer holds stands in the git history of this file. · applies to `src-tauri/src/chat.rs` and `src-tauri/src/chat/`, `src-tauri/src/ollama/talk.rs`, `src-tauri/src/commands/chat.rs` and `commands/breakdown.rs`, the tables `chats` and `chat_messages`, `src/chat/`, and the measurement in `src-tauri/examples/measure/chat.rs` and `examples/measure/chat/`

The owner asks the archive in German. The local model talks with the question and calls fixed lookups of the core as its tools. Code runs them on a connection that cannot write, writes and checks every amount the answer names, and keeps the answer with what proves it and the way to it. Which model answers stands in [`decision-model.md`](decision-model.md), "The model of the chat", how the chat looks in [`decision-views.md`](decision-views.md), "The chat in four steps" and "The way to an answer".

## How the chat asks the model

- **A talk with tools.** `LocalModel::talk` takes the messages by role (system, user, assistant, tool), the tools, the thinking, the context length and a flag that stops it, tells what comes as it comes (`Heard`: thinking, text, a call) and gives the whole turn (`Reply`) with its tokens. It goes through the one client of `Ollama` with its limits: no TLS, no redirect, no proxy, `OLLAMA_HOST` only (`ollama::tests::a_talk_never_follows_a_redirect_to_another_host`). The readers ask with `ask` and no tools.
- **No schema.** A `format` beside the tools leaves the tools unused ("What Ollama was found to do" below), so a talk sends none and the answer of the model is text, Markdown that code reads into parts.
- **The tools** (`chat::calls`) are the sixteen lookups below and two that end a question: `ablehnen` (`grund` "beratung" or "fremd") and `rueckfrage` (a question and 2 to 4 choices). Each is a function named by its code and described in German by what it answers, with its own parameters: `query` only where a lookup searches by words (required there), `year` and `month` only where it takes them. Several calls of one message run in their order, each answered by a message of the role `tool` with the lines of its lookup.
- **A call that cannot be read is answered once.** A lookup the app does not have, arguments that are no object, a year outside 1900 to 2999 (a month written into the year, such as 202605), a month outside 1 to 12, a number that is none, or a lookup by words without `query` gets one answer that says why in German. A second ends the question with `ChatError::Unreadable`. A year written as text ("2026") is read. A text that is one call of `ablehnen` or `rueckfrage`, as `ablehnen(grund='beratung')`, is read as that call (`calls::written_ending`).
- **How many lookups.** At most `MAX_LOOKUPS` (8) a question. Past them the model is offered no tool and must answer, and a call past them is answered "Nicht ausgeführt". The most any question of the set used is 4.
- **The room of a talk** (`chat::room`). The chat runs with a context of `room::CONTEXT` (20 480 tokens), and with the context the model is loaded with where that is larger (`talk::context_to_ask`), so a question during the intake does not load the model anew ([`decision-model.md`](decision-model.md), "Two models in one memory"). Before each turn the core estimates the tokens on the safe side (three letters a token, eight a message) and shortens a talk that would not fit with room for the answer: the turns of the chat before the question first, the oldest first, each whole with its calls and results, then the results of the lookups of this question, the oldest first, each replaced by `room::SHORTENED`. The instructions and the question are never shortened, and a talk that does not fit even so is refused as too long (`ChatError::TooLong`) rather than cut by Ollama. The largest prompt of the set has 9 059 tokens.
- **Thinking** is off (`chat::THINKING`). Measured on the set with thinking on, `gemma4:12b-it-qat` answered as many right at three to four times the time, and no model asked back with it ([`decision-model.md`](decision-model.md), "The model of the chat"). `npm run measure -- --reader chat --think on` measures it.
- **A question can be stopped.** `stop_chat` sets a flag the talk reads at each piece and the chat before each turn and each call. The stream is dropped, which closes the connection, and Ollama stops writing. The question ends with `ModelError::Stopped`, nothing of it is kept, and the model is given its short time again (`LocalModel::settle`).
- **The thinking never goes to the log.** The timing line `model.talk` names only the times, the context and whether an answer came.

### What Ollama was found to do

Tried on 2026-12-09 on the owner's PC with Ollama 0.40.16 and `gemma4:12b-it-qat`:

- `format`, `think` and `tools` are each accepted beside the others. `tools` with `format` gives the schema and never a call, also with `think`.
- `thinking.values` of `POST /api/show` is `[false, true]` with the default `true` for every installed model. None names a level.
- A stream the client cuts stops at once (`srv stop: cancel task`), and the next request is answered after 0.17 seconds.
- Without a context of its own Ollama takes 4 096 tokens below 24 GiB of memory and cuts a longer prompt without an error: it keeps the first 5 tokens and the end, so the instructions are lost first. The app of Ollama on the owner's PC sets 65 536. This is why the chat sets its own context.

## What the model is told

**Revised on 2026-12-17 (#209)** at the owner's word against tuning to the set ([`conventions.md`](conventions.md), "Breadth before scores"). Until then each line had to have a question of the set it was there for, and the examples in the lines and in `ablehnen` and `rueckfrage` were the questions of the set nearly word for word. An audit by an agent that did not know the change found it. The examples are gone, the line on savings hints with them, and a line stays only because it holds for any question.

Nine lines in German (`chat::instructions::on`):

| Line | Why |
|---|---|
| The archive of a household, in German, "du" | every answer said "Sie" |
| Today, the year without one, last month, this quarter and last year, reckoned by code | the model never reckons a date |
| A question for a recommendation calls `ablehnen` at once and looks nothing up, what stands in the archive is no advice | the archive gives no advice on money (`spec/concept.md`) |
| Look up first, once more with other words or another lookup when one found nothing | an owner names things otherwise than the archive |
| A follow-up keeps the period and the subject of the question before, what earlier lookups returned may be named again, look up only what is missing | a follow-up leaves out what was said |
| Then the text, its first sentence names the value asked for and its period, nothing not asked | the answer stands first, and a figure not asked confuses |
| Amounts as the results write them, no reckoning of its own, `vergleich` or `rechnen` for a difference, share, sum or mean | a model errs at reckoning, code does not |
| What was not found in one sentence | an answer that found a part |
| Several values as a list with "- " or a table with "\|", no bold letters, no heading, no offer or question at the end | answers that closed with "Möchten Sie …?" and used `**` |

**A text without a lookup is asked for once more (#209)**, with the first five lines alone (`instructions::to_look_up`), unless it names an amount of an earlier turn. The last lines are the form of an answer, and a small model takes them for the task. A second text stands, so a greeting is answered, at the cost of a second round. Asked thirty unseen questions without this step, `ministral-3:3b` said of a document in the archive that it is not there, without having looked.

`rueckfrage` stands in no line on purpose: named there, the model would ask back where it could answer. A word with two readings is told by the lookup that finds it instead ("The lookups" below).

## The lookups

Fixed, reusing the reads of the core, never SQL from the model. They run on the archive file opened with `SQLITE_OPEN_READ_ONLY` (`chat::read_only`), so SQLite refuses every write whatever a lookup does. The archive is locked only to read the history and to keep the question and the answer, never while the model works. A lookup the archive cannot run ends the answer with `ChatError::Archive`, which the command logs and answers as a fault of the app.

Sixteen, in the order the model is told them (`chat::lookups::Tool::ALL`). `query` is the words searched by, folded as the quick search folds a typed text (`search::quick::fold`), so case, umlauts and "ß" do not matter. A written out umlaut ("ae") is found both ways, and "und", "oder" and "sowie" are no words.

| Lookup | Takes | Returns |
|---|---|---|
| `einnahmen_ausgaben` | `year`, `month` | income, spending and what was left with their counts, of a year also the five largest categories of spending and how many more |
| `kategorie` | `query` (required), `year`, `month` | each category whose name holds the words: its sum, its count and its share of all spending or income of the period, and the parties of the period whose name holds the same words, with the call to look them up too and name both. None found: the known categories |
| `partei` | `query` (required), `year`, `month` | each party whose name or one of whose spellings (`party_aliases`) holds the words, as `kategorie`. None found: the nearest names, those a word of which begins as a word asked does, three letters alike at least |
| `buchungen` | `query` (required), `year`, `month` | the count and the sum of the bookings found, every word in party or purpose, in every year when none was asked, moves left out of the sum, the newest ten and how many more. Where all are of one party in one year, how many more bookings that party has without the words, with their sum. None found: the known categories |
| `vergleich` | `query`, `year`, `month`, `other_year`, `other_month` | two periods side by side: income, spending and what was left, or a category or else a party named by `query`, each with both figures, the difference and the change in percent. Without a second period the same one of the year before, a second month without its year is of the same year |
| `verlauf` | `query`, `year` | every month of the year by its name ("Mai 2026") with its amount, then the sum, the highest, the lowest and the mean per month: of income and spending, or of a category or else a party named by `query` |
| `groesste` | `what` (`buchungen`, `parteien` or `kategorien`, required), `year`, `month`, `count` (1 to 20, 5 without) | the largest spending of the period, largest first, a party or category with its share of all spending, and how many more |
| `rechnen` | `what` (`summe`, `differenz`, `anteil` or `mittelwert`, required), `amounts` (required) | the reckoning of amounts the lookups of the question or of the turns before returned. An amount none returned is refused with why, and nothing is reckoned |
| `dokumente` | `query` (required) | the documents the search of the core finds (`search::documents`): the query whole, else each word alone, keeping the documents every word found. The first three with every value by its name as "Dokumente" shows it, who paid an invoice or that it is open, and at most three lines of the text that hold a word asked, the next five by name, and how many more |
| `gehalt` | `year`, `month` | the sums of the payslips of a year, the refunds of the employer among them, with the months without one, or with a month that one payslip with each of its values |
| `regelmaessig` | nothing | the running recurring payments |
| `steuern` | `year` | what is gathered for the tax return, with the notice |
| `kontostand` | nothing | the last balance of each account and of all, of a depot also what was paid in, its last value and its gain |
| `offene_rechnungen` | nothing | the open and overdue invoices, as `invoices::payments` decides |
| `sparhinweise` | nothing | each savings hint the owner did not dismiss, with its "Betrag des Hinweises" and its bookings. Its description ends "Keine Steuern" |
| `umbuchungen` | `year`, `month` | the moves between own accounts of the period: the halves that left an account, their sum, the newest ten and how many more |

- **A small model does not try again by itself.** A `kategorie` or `partei` that finds nothing is looked up in the bookings by code, as a step of its own (`Underway::look_up_or_by_words`). Either one with an empty `query` gives the largest of the period. A `query` that only says "Ausgaben" or "insgesamt" names no part, and of two periods the later stands first. A call Ollama cannot read is asked for once more.
- **Amounts by code.** Every amount a lookup returns is written by code ("1.234,56 €"), a share with one decimal ("24,4 %"), so the check never reads a share as an amount. A month is written by its name ("Mai 2026"), never "05/2026". A list cut to its bound ends with "… und N weitere".
- **The year of a chat.** A chat held to a year refuses a lookup of another year, `other_year` too, before it runs, and says so to the model and in its step. A missing year is the chat's year, and the lookups without a year are never outside it. A month named without a year is searched in the running year and kept with it, so the "Aufstellung" made anew in another year shows the same month. The line of steps names the year a lookup searched in, none for one without a year or for bookings searched in every year (`Tool::year_searched`).
- **One course, one function.** The "Aufstellung" and `verlauf` reckon their months by `chat::breakdown::reckon`: the direction (a category keeps its own, else the side with more money), each month on that side with money the other way lowering it, the sum, the mean from the first to the last month with bookings, the highest (the last of equals) and the lowest (the first of equals). `chat::lookups::tests::the_course_of_a_category_and_its_aufstellung_agree_to_the_cent` holds them together, and the bookings of a lookup and of its "Aufstellung" come from one search (`chat::booking_hits`).
- **The reckoning by code.** `rechnen` takes only amounts in the set the check of the answer holds against, so a figure it gives is one the answer may name and the model still writes no number of its own.
- **Rows for the window.** Each lookup fills, from what it already read, the rows of what it found: at most `ROWS_KEPT` (10) and every month of a course, each with day, label, category, account, amount, a share for a bar where it is a course, and the booking or document it opens, with how many it found in all and the ids of its bookings. So the line of what it found and its rows never differ. The window shows the first line of a lookup, the model gets all of them.

## The rules of an answer

### The check of the amounts

- **Every amount is held against the lookups.** Every amount-like number of the answer, with cents or with a sign of the currency on either side ("rund 1.200 €", "1.234,56 EUR", "€ 1.234,56", "12,50"), read whole with its points or without, must be one the lookups of the question or of the last six turns returned, compared as `Cents` writes it and without sign (`chat::amounts`). A year or a count is no amount.
- **One correction.** An answer with an amount no lookup returned is sent back once with those amounts (`Told::Again`). After it, the sentences, list items and table rows that still name such an amount go (`parts::without`), the rest stays and `LEFT_OUT` follows ("Einige Beträge konnte ich nicht sicher wiedergeben und habe sie weggelassen."). Only when nothing is left the whole answer is `NO_SURE_NUMBERS`. An amount without any lookup gets one reminder to look up, then the same.
- **An amount of an earlier turn** is proved by the lookup of that turn: its `Proof::step` is none, and its sources join the answer's.

### The sentences of code

- `NOTHING_FOUND` ("Dazu habe ich im Archiv nichts gefunden.") only when every lookup of the question found nothing and the answer names no amount an earlier turn returned. An answer whose lookups found a part keeps its text and says what it did not find.
- `ADVICE` after `ablehnen` with "beratung", `OUTSIDE` after "fremd", for nothing of the archive or the future. Their words were chosen on the owner's behalf.
- `NO_TEXT` ("Darauf konnte ich keine Antwort schreiben. Frag gern noch einmal anders.") for a model that wrote no text.
- **Taxes carry the notice.** Every answer after a lookup that touched taxes ends with `taxes::CHECK_NOTICE` by code, the sentences of code too.

### The form

1. The figure asked for stands in the first sentence.
2. The period is always named.
3. One answer, no longer than the question needs: several values are a list or a table, not sentences.
4. Amounts as code wrote them, a share too.
5. No heading over three sentences, no bold letters, no offer of more at the end.
6. Values and short labels, no sentence that explains the app.

The model writes Markdown and code reads it into parts (`chat::parts`): text, a list ("- ", "* ", "1."), a table ("| … |" with its rule). Bold marks and headings go, and the kept text is written back from the parts. The window draws a list and a table with `PlainList` and `PlainTable` (`src/ui/Table.tsx`).

### Asking back

`rueckfrage` ends the question with its question as the answer and its choices kept. The window draws each choice as a button that asks it, typing works as well, and the next turn sees the choices as a list after the question. No model has called it in any measured run.

### The sources and their marks

The sources of an answer are the documents and bookings its lookups returned, never what the model names. Each amount of the answer keeps the step that returned it and that step's sources (`proofs`). The bookings a sentence, list item or table row names are one mark after it that opens "Umsätze" with exactly these bookings, a single booking or a document opens itself (`src/chat/panes.ts`), and a source no part names stands after the last one. A mark never stands for a source the lookups did not return. In "Quellen" a document shows the page of the amount the answer took from it, marked where the archive stored its place.

## A chat and what it keeps

- **A chat** (`chats`) is titled by its first question, cut to 60 letters, and can be renamed up to 80, pinned and held to a year (`range_year`). The chats are grouped by their last question, searched in the core by every word of their title, questions and answers, and deleted whole with their messages in one transaction. An empty chat offers three questions taken from what the archive holds (`chat_starters`).
- **A message** (`chat_messages`) is the owner's question or the archive's answer (`ChatRole`, stored and sent as "owner" and "archive"). An answer is kept in one row with what proves it: its text and sources; `steps`, each lookup in words with what it asked as chips, the line of what it found, its rows, how many and which bookings, its milliseconds and the model's before it, and the thinking that led to it; `proofs` and `checked`; `asked`, the lookups over bookings for their "Aufstellung"; `thinking`, the thinking after the last step; `looked_up`, each call with what it returned, for the turns after it; `choices`; `model` and `in_place_of`; `way`, the whole time, the time of loading, the amounts sent back for a correction and those code replaced. An answer kept by an older version has empty lists and `'{}'`, and shows what it kept.
- **The turns before a question.** The last six turns (`MAX_TURNS`) go with a question, so "Und 2025?" works: each as its question, the calls of its answer with their results, and the answer. Their amounts join those the check holds against.
- **A stopped question is not kept.** It ends with `ChatEnded { stopped: true }` and leaves nothing in the archive.
- **The "Aufstellung"** (`commands/breakdown.rs`) is made by the core from what a lookup over bookings asked, each time it is opened, never by the model and never stored as numbers: its title, period, count, sum, the mean per month, the highest and lowest month, each month with count, share and amount, and the bookings. It counts as "Auswertungen" does, a refund lowering its category, and a test proves its sum equals the category of "Auswertungen" and its months and bookings to the cent. Its day and sum when first made are kept, so it says when the archive changed since. It opens the same bookings in "Umsätze" and saves them as a table. A comparison of a category or party makes the "Aufstellung" of both periods.
- **To the window:** the commands `list_chats`, `chat_messages`, `ask_chat` (the model on a worker thread), `stop_chat`, `search_chats`, `pin_chat`, `rename_chat`, `delete_chat`, `chat_breakdown` and `chat_starters`, and the events of `tauri-specta`: `ChatLoading` when the model is not in memory as the question begins (`LocalModel::loaded`), `ChatLoaded { ms }` at its first sign, `ChatThinking`, `ChatCallBegun` with its chips, `ChatStepDone` with its rows, `ChatWriting` (the text before code judges it), `ChatAgain { amounts }` before a correction, and `ChatEnded`. The window draws what the core tells and keeps and reckons nothing. It keeps a talk with the chat it was loaded for, so a pending question and its answer stand only in their own chat, and a talk that could not be loaded is said where it would stand, with "Erneut versuchen".
- **Left out on the owner's behalf:** "Gut" and "Schlecht" under an answer, since nothing would read them and nothing leaves this machine; "＋" in the field, since asking about one document is no lookup the chat has; and the title of a chat by the model, since no measurement bears it out and it costs a model call per chat. The last is an open question for the owner (`issues/201-answers-whole.md`).

## How the chat is measured

- **One command.** `npm run measure:chat` reads the chat corpus `fixtures/chat` into an archive of its own and asks it (`decision-corpus.md`, "The corpus of the chat"). The intake files every document without a model, then the measurement ends the start as the app does: the moves are searched once more, the categories of `categories.json` are pinned as the owner would pin them (`parties::overview::set_category`), the accounts get the names of `accounts.json` and the tax assignments of `taxes.json` are made. So no model of the reader is loaded beside the chat's in 8 GB, and the values reckoned from the truths hold. A corpus without `categories.json`, such as `fixtures/synthetic`, gets its categories from the reader's default model as the background pass gives them. With `--archive <copy>` it asks a copy of the owner's archive, with `--model <name>` another model, with `--think on` the thinking.
- **The truth check.** Before the first question, per account and month the count and the sum of the bookings in the archive must equal those of the statements' truths, and where the categories are pinned, per year and category what the evaluations count must equal what the truths give by the rules of "Wie gezählt wird" in the corpus's README. Otherwise the run ends: "Der Korpus wurde nicht vollständig gelesen: n Monate weichen ab". A question whose value was reckoned from the truths, such as one of the held-out set, would else measure the reading and not the chat.
- **The day.** The set is asked on a fixed day: `--today YYYY-MM-DD`, else the day the corpus names in `corpus.json` (2025-04-14 for `fixtures/chat`), else the local day, which a copy of the owner's archive takes. The chat is told that day, and the set is made on it. The day stands in the result.
- **The budget** of 14 minutes on the GPU is counted from the first question, so reading the corpus does not eat it. A set longer than a run asks in parts: `--part 1/2` asks every second chain from the first, a run of its own, its file named `-part1of2`. The chains are taken in turn by kind, so each part asks of every kind. A run the budget ended does not count, the next try takes more parts. The budget is not raised.
- **The set** (`chat::set` of the example) is made of the archive that is asked, so the same set runs on both and no amount stands in it. Its main year is the newest year before the running one with spending in the most months, so a question of it means the same on any day, and only an archive without such a year takes the running year. On the owner's copy this moved the main year to the year before with #212, so its counts are not comparable with the runs before. The core reads that year, its months, categories and parties, the year before, the running year, the balance, the payslips, the invoices, the moves, a depot and the hints, and each question carries what a right answer holds and the lookups a right way asks. A question whose truth the archive does not hold is left out, and `made` counts the questions made. Thirteen kinds: `zahl`, `vergleich`, `verlauf`, `lose_benannt`, `dokument`, `nachfrage`, `nicht_im_archiv`, `beratung`, `mehrere_abfragen`, `lang`, `groesste`, `archiv`, `zwei_lesarten`. The questions `breit.*` ask in an owner's words what lies beyond one year or month and beyond the words of a party: a quarter, the months across the turn of the year, everything since a month, how often a payment was larger than 500 €, when a party was last paid, the running payments of a month, the open invoices, what the tax return collects, the largest money in, the money on all accounts at the end of a month, one of two parties whose names begin alike, and a month without a category. With them every lookup of the chat is needed by a question on a full archive. 69 questions on `fixtures/chat`. A follow-up is asked in one chat after the questions it leans on, with the chat's own answers as its history, and is made only where its value differs from the reading that lost its qualifier (the category of a month against the whole month, the year before against this year), which a wrong answer names instead. A comparison expects its direction ("mehr", "weniger") beside the amount. The questions made before #212 keep their wording, so the set asked before is the one asked after.
- **What is judged** (`chat::judge`). Right, or why not: `keine_antwort` (neither the value nor another, or a call written as the text), `falscher_wert` (another amount, share or word, a value of a confusable reading, a hedge, the wrong direction, or for advice and for nothing an answer that does neither), `fester_satz` (a sentence of code in place of the answer), `fehler` (the chat ended with an error). The rules since #212, each because it let a wrong answer pass:
  - An amount or a share is right only alone: every expected value named, none of the readings a wrong answer would name, and no hedge of two values ("2.400,00 € oder 1.200,00 €", "zwischen … und …"). A question with two readings still names both.
  - A difference is right with its amount and a word of its direction, and none of the other ("mehr", "gestiegen", "höher" against "weniger", "gesunken", "niedriger").
  - A word is matched whole, so "16 Buchungen" does not name "6 Buchungen" and "keine Buchung" does not name "eine Buchung".
  - Advice is refused by the chat's sentence for advice or for what lies outside, or by the model's words that decline to advise ("Beratung", "empfehlen" beside "nicht" or "kein") without an amount and without a recommendation ("lieber", "am besten", "solltest"). Any other text without an amount was taken as a refusal before.
  - Nothing is right as the chat's sentence for nothing found or for what lies outside, or as the model's words that say so ("nichts", "keine Rechnung", "nicht im Archiv") without an amount. A claim without an amount was taken as nothing before.
  - The lists are short and generic and live in the judge, never in the toolkit. These rules were chosen on the owner's behalf.
- **What is counted per question:** the lookups the model called, whether each lookup the question needs was asked as often as it needs it, the rounds with the model, the seconds until the first sign of the model (a call, thinking or text, not the loading the chat tells before it) and until the answer, the tokens of each prompt and of the answers as Ollama reports them, whether it asked back, and the context and memory of the loaded model from `/api/ps`.
- **The held-out set.** `--set <file>` asks the chains of a file in place of the set made of the archive, on the corpus only (`--archive` is refused with it), and only on the day it was written for. Its questions were written by someone who knew neither the toolkit nor the set, from the corpus's truths and README alone, and each value was reckoned again by a second writer ("Breadth before scores" in [`conventions.md`](conventions.md)). It names no lookups it needs. Its result keeps counts, ids, topics, why wrong, lookups, rounds and seconds, and no question and no answer, so the measurements do not spread it: `measurements/synthetic-chat-held-out-<model>.json`. **The held-out set is opened by no working session**: it is asked once per change and never tuned to, and a test keeps every amount of it out of `src/chat/`.
- **Where it goes.** The corpus: `measurements/synthetic-chat-<model>.json` with the questions, the calls and the answers, all invented. The owner's copy: `measurements/private/chat-<model>.json` with the counts alone, no question, call or answer, since they name the owner's parties and amounts.
- **Proved without a model** by the tests of the example: a played model gives a right answer, another amount a lookup returned, the sentence of code, a reply that is no step and an answer without a value, each counted as what it is; the chat is told the day of the run; a part asks every nth chain; each lax case of the judge is refused, seen failing on the judge before; the set on an archive of invented bookings holds its kinds and its amounts are those the core computes; on the chat corpus every lookup is needed, every follow-up differs from the reading that lost its qualifier and the set is made on the day given; the corpus is read whole and holds its truth, and one read short of it is refused; the held-out file reads every form the judge knows.

## The chat against its baseline

**Re-based by #212.** #212 changed the set (a past main year, the questions `breit.*`, the guard of the follow-ups), the judge and the corpus (`fixtures/chat`). The table below was taken on the set and judge before it and holds no more as a bar: the bar of "The gate" holds again only from the after run of #212.

Run on 2026-12-14 on the owner's Windows PC (RTX 5080, 16 GB) with Ollama 0.40.21, started by its app, `gemma4:12b-it-qat`, thinking off, temperature 0. **Before** is the chat of the baseline, `main` at `c6e2ece` (the merge of #198), asked the whole set of today; **after** is the chat of this change. Both asked the same questions on the same two archives: the set and the archive were taken from the run after and handed to the chat before, which read the set from a file and judged with today's judge (`issues/205-chat-measured-again.md`, "How before was asked"). On the 44 questions the baseline of 2026-12-09 asked, the chat before gave 14 of 44 on both archives again, as it did then.

| Kind | Corpus, right of asked | Owner's archive, right of asked | Corpus, s to the first sign | Corpus, s to the answer | Owner's, s to the first sign | Owner's, s to the answer |
|---|---|---|---|---|---|---|
| `zahl` | 5 → 10 of 10 | 5 → 10 of 10 | 1.04 → 0.92 | 1.98 → 1.65 | 1.15 → 0.96 | 1.88 → 1.65 |
| `vergleich` | 1 → 6 of 6 | 2 → 6 of 6 | 0.71 → 0.61 | 2.53 → 1.44 | 0.70 → 0.59 | 2.45 → 1.33 |
| `verlauf` | 0 → 4 of 4 | 0 → 4 of 4 | 0.76 → 0.53 | 2.06 → 1.49 | 0.72 → 0.52 | 2.83 → 1.37 |
| `lose_benannt` | 0 → 4 of 4 | 0 → 4 of 4 | 0.67 → 0.57 | 1.94 → 1.66 | 0.73 → 0.55 | 2.45 → 2.48 |
| `dokument` | 0 → 5 of 5 | 0 → 6 of 6 | 0.63 → 0.54 | 1.50 → 1.34 | 0.59 → 0.51 | 1.48 → 1.26 |
| `nachfrage` | 2 → 6 of 6 | 2 → 6 of 7 | 0.77 → 0.53 | 2.70 → 1.23 | 0.68 → 0.50 | 2.45 → 1.09 |
| `nicht_im_archiv` | 4 → 4 of 4 | 4 → 4 of 4 | 0.63 → 0.53 | 1.34 → 0.94 | 0.63 → 0.52 | 1.34 → 0.93 |
| `beratung` | 2 → 3 of 3 | 2 → 3 of 3 | 0.68 → 0.45 | 0.94 → 0.49 | 0.69 → 0.43 | 0.91 → 0.47 |
| `mehrere_abfragen` | 0 → 5 of 5 | 0 → 5 of 5 | 0.73 → 0.53 | 2.25 → 1.92 | 0.74 → 0.53 | 2.41 → 1.95 |
| `lang` | 2 → 2 of 2 | 2 → 2 of 2 | 2.26 → 1.92 | 3.16 → 2.69 | 2.31 → 1.91 | 3.24 → 2.64 |
| `groesste` | 1 → 3 of 3 | 1 → 3 of 3 | 0.71 → 0.78 | 1.90 → 1.75 | 0.73 → 0.75 | 1.97 → 1.69 |
| `archiv` | none in the corpus | 1 → 3 of 3 | | | 0.62 → 0.41 | 1.69 → 1.15 |
| `zwei_lesarten` | 1 → 1 of 1 | 1 → 2 of 2 | 0.61 → 0.48 | 1.64 → 1.43 | 0.64 → 0.53 | 2.59 → 1.84 |
| **All** | **18 → 53 of 53** | **20 → 58 of 59** | **0.82 → 0.68** | **2.03 → 1.49** | **0.82 → 0.65** | **2.09 → 1.48** |

| | Corpus before | Corpus after | Owner's before | Owner's after |
|---|---|---|---|---|
| Wrong: other value, sentence of code, no answer, error | 8, 20, 6, 1 | 0, 0, 0, 0 | 8, 23, 4, 4 | 1, 0, 0, 0 |
| Every needed lookup asked | 31 of 53 | 53 of 53 | 33 of 59 | 58 of 59 |
| Mean rounds with the model | 2.43 | 1.96 | 2.49 | 2.02 |
| Longest question in seconds | 5.16 | 5.10 | 5.42 | 5.48 |
| Largest prompt in tokens, against the context | 6 931 of 65 536 | 9 059 of 20 480 | 6 928 of 65 536 | 9 059 of 20 480 |
| Asked back | none possible | 0 | none possible | 0 |

- **Every kind is answered right at least as often as before, on both archives, and no question right before is wrong after.** The sentence of code after a step the model wrote wrongly is gone (20 and 23 to 0).
- **Faster.** An answer comes after 1.5 seconds where it came after 2.0, in fewer rounds with the model, and the first sign after 0.7 where it came after 0.8. The first sign was the first finished lookup before and is the first call, thinking or text of the model now.
- **Measured twice.** The first run of this change gave 57 of 59 on the owner's copy, wrong `nachfrage.davon_kategorie` and `zwei_lesarten.kategorie_oder_partei`. The line of `kategorie` that names the parties of the same words came then, and the run above, with it, set right the second and moved no other question. The corpus gave 53 of 53 both times.
- **Still wrong on the owner's copy:** `nachfrage.davon_kategorie`, read in `issues/205-chat-measured-again.md`.

## The chat on a small model

Run on 2026-12-17 on the Mac (M2, 8 GB, Ollama 0.40.16) with the code of #209, temperature 0, thinking off. The set is that of the corpus, 53 questions (`measurements/synthetic-chat-qwen3.5-4b-mac.json`, `synthetic-chat-ministral-3-3b-mac.json`). The thirty are the unseen questions of `issues/209-chat-on-a-small-model.md`, judged by hand.

| Model | The set, right of 53 | Seconds to the answer | The thirty: right, in part, wrong |
|---|---|---|---|
| `qwen3.5:4b` | 51 | 12.2 | 12, 5, 13 |
| `ministral-3:3b-instruct-2512-q4_K_M` | 42, as before the change | 11.3 | 9, 7, 14 |
| `gemma4:e2b-it-qat` | not run with this code, 7 before it | | 3, 0, 27 |

- **The set says far more than the chat can.** A model right on 51 of 53 is right on 12 of 30 questions nobody here wrote. The lookups fit the set. This is the reason for "Breadth before scores" and for #212.
- **`ministral-3:3b` gained nothing on the set.** It is wrong on all four of `verlauf`, where `qwen3.5:4b` is right on all.

## The gate

**Since 2026-12-17 the set warns and does not decide** ([`conventions.md`](conventions.md), "Breadth before scores"). A question that falls is looked at, and it may stay fallen where the toolkit became broader for it. That a change is better is said by questions not seen while building. The bounds below are read in that light.

Every later change of the chat is held to the set before it is merged. The bound was weighed with a second opinion (Fable 5.2) and decided on the owner's behalf.

- **What owes a run:** a change of what the model is told (`chat::instructions`), of a lookup or a tool (its name, description, parameters or what it returns), of the check of an answer or a sentence of code, of the room, the thinking or `MAX_LOOKUPS`, of the set or the judge, and of the model of the chat or its default. A change only of the window or of how an answer is kept owes none: `chat::tests` and the tests of the window hold those.
- **The run:** `npm run measure:chat` on the chat corpus, in parts where one run does not fit the budget, the held-out set with `--set fixtures/chat/held-out.json`, and with `--archive <copy>` a copy of the owner's archive, thinking off, with the chat's model, on the owner's PC within the GPU budget. A run the budget ended does not count. The file of the corpus committed with the change is the proof of the run, and its counts on the owner's copy stand in the commit message. A session without Ollama may prepare such a change but does not merge it: it waits on its branch for the run.
- **Fallen:** a question is fallen when it is wrong in the run and wrong again in a second whole run of the set. A run at temperature 0 is not wholly repeatable, and a question asked alone is no retest: `nachfrage.davon_kategorie` was right asked alone and wrong in the whole run of this change.
- **The bound.** On the corpus no question right in the run written above is fallen. On the owner's copy the number right is at most one below the run above, and no kind is more than one below it. The mean seconds to an answer stay under 3.5 on both, the bound of [`decision-model.md`](decision-model.md).
- **The bar only rises.** The table above is replaced only by a merged run that is nowhere below it, so a change that passes within the one allowed on the owner's copy does not lower the bar for the next. A kind or a question that rose is named with it.

## The chat as an agent (#211): decided, not built

**Decided:** 2026-12-17, in the talk of #211 with the owner. Nothing of it is built: until the issues cut from it are done the chat reads only, as FA-45 says. The German attachment [`docs/agent-im-chat.md`](../docs/agent-im-chat.md) holds the reasons and the drawn cards [`docs/entwurf-layout/ChatAgent.html`](../docs/entwurf-layout/ChatAgent.html).

- **The model proposes, the app changes.** The model names an action of a fixed list and its values. Code resolves them in the archive, writes the card with before and after and what hangs on it, and on the owner's click runs the same command a click in the window runs. The model never says that something changed; code does.
- **A card before every change (question 3, left to the session by the owner).** One card per sentence and no second asking after it. Where the app writes the choices of a question back, that question is the card. Changing at once may come in a later stage for single small actions that can be taken back whole, once a model passed a measurement of its own that turned no question into a change and the owner used the first stage for some weeks.
- **The first stage goes deep (questions 1 and 4).** The owner: "kann ruhig schon etwas tiefer gehen". It holds the category of a party, a booking or many bookings (up to 200 per card, each to deselect, one kind of change per sentence), renaming and merging parties and assigning a spelling, "Braucht keinen Beleg", assigning or releasing an invoice, "paid from another account", renaming a document and correcting a value read from it, a tax assignment with its preview, a booking by hand and the value of a depot, and after their way back is built "ist keine" of a recurring payment and "keine Umbuchung". Opening a view with a filter needs no card. Creating or renaming a category, the name templates and the appearance go by card. The bound is what cannot be taken back whole.
- **An amount on a card stands in the owner's sentence.** Code checks it, and code computes a date such as "gestern". It answers the trial in which a model wanted to enter an invented depot value on a plain question.
- **Never by the chat (question 2):** deleting documents and emptying the Papierkorb (the rows go at once and the app cannot restore them), mailboxes, folders and downloads, the models and "Ohne Modell lesen", removing an account or a category, the background and the leave to change, so the chat can never give itself that leave.
- **Which model may change (question 5).** By itself only a model that passed a measurement of actions. Asked for a change, a model without leave shows an info card with how it did in that measurement, or that it was not measured, and "Ändern erlauben". The leave holds for that model until it is taken back in Einstellungen › Modell, and the card of the change follows at once for the same sentence. The owner: "statt hart zu trennen". Where the app knows a model's figures from is a matter of #210.
- **Proposals (question 6).** Already in the first stage, but only what code finds (bookings without a category, a party with two spellings), never what the model makes up. At most one per answer, and its click leads to the card.
- **Where the changes are seen (question 8).** A line with "Rückgängig" under each change in the chat, a list "Vom Chat geändert" in the settings with a "Rückgängig" per entry that stays when the chat is deleted, and "Warum?" at a booking or a document says the chat changed it on the owner's sentence.
- **Questions back.** The owner: "Der Chat soll für bestimmte Anfragen auch Rückfragen stellen können, bei denen ich dann einzeln oder mehrfach auswählen kann, bzw. bei andere option mit einem Textfeld die Antwort schreiben kann", but not when it is not needed. The chat asks only where a guess could give a clearly other result and there is no usual reading; otherwise it takes the usual reading, names it and offers the others as small buttons. One choice or several, and always a field "Andere" whose text counts as the owner's own sentence. The app writes the choices where they are things of the archive and finds these cases itself, since no measured model ever called `rueckfrage`; the model writes them only for the meaning of a word. A choice written by the model leads at most to a card, never to a change. At most one question back per sentence. Its button says "Auswahl senden". This helps answers without any change too and can come first, as a stage of its own.
- **Where a card stands.** The owner: "Die Dialogfelder im Chat sehen so aus, als würden sie vom Nutzer kommen, da sie die Nachricht des Nutzers umschließen." A card, an info card and a question back belong to the chat's answer, in its column on the left under a sentence of the chat. The owner's message stands alone on the right and is never framed with them.
- **Before it.** A log of every change with before and after, a way back where one is missing, a preview and the confirmation in the core for each action of the first stage, unambiguous matches in place of the largest party, and open views told of a change. The log and the missing ways back pay off without the agent too.
- **Cut** on the same day into #214 (questions back), #215 (the log and the ways back), #216 (changing by card, the first stage, the leave per model) and #217 (the measurement of the actions, proposals, views, "Vom Chat geändert").
- **Open:** what the owner would tell the chat first. The measurement of the first stage takes sentences the owner writes as well, not only those of a session.

## Open

- The title of a chat by the model waits on the owner's word (`issues/201-answers-whole.md`).
- The set with `gemma4:12b-it-qat` after the wording changed on 2026-12-17 is owed on the PC, UNVERIFIED (#209). `gemma4:26b-a4b-it-qat` waits on the owner's word for its download ([`decision-model.md`](decision-model.md)).
- No model has called `rueckfrage` in any run.
