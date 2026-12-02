# #159 An account says what statements it expects

**Goal:** An account whose bank sends no monthly statement, such as an account of cooperative shares, shows no missing month and no step on Start, while a current account still shows every month that is missing.
**Requirements**: FA-93, FA-91, FA-27, FA-43 · **Depends on**: #68, #91, #132

Seen by the owner on 2026-12-02: an account of cooperative shares at their bank ("Geschäftsanteile") shows a missing statement every month, though such an account has no monthly statements.

## What the code does today (read on 2026-12-02)

- `accounts.kind` exists (`giro`, `savings`, `cash`, `other`, migration 0011) but no query reads it. Every account made from a statement is `giro` (`statements/mod.rs`, `account_of`).
- The months of Konten take their state from a rhythm that is the median of the months a statement covers, rounded to 1 or 3 (`account_months.rs`, `months`). There is no yearly rhythm and no "none". An account with one statement gets the rhythm 1, so every month after it is "fehlt".
- Start says "Im <Konto> fehlt ein Kontoauszug" from `accounts::findings` (`Finding::Gap`), which knows no kind either.
- The owner can choose no kind for an account that came from a statement.

## Required

1. **The kind of an account.** An account has one of: Girokonto, Tagesgeld oder Sparkonto, Kreditkarte, Geschäftsanteile, Depot, Bargeld, Anderes. An account made from a statement starts as Girokonto, as today. The kinds go into the CHECK of `accounts` by a migration that builds the table anew (the pattern of 0012).
2. **What statements it expects.** Each account has an expected rhythm: "wie die Auszüge" (today's median, the default for Girokonto, Tagesgeld and Kreditkarte), monatlich, vierteljährlich, jährlich or keine. Geschäftsanteile and Depot default to keine. The owner may change it per account.
3. **No gap where none is expected.** With "keine" no month of the account is "fehlt" and `accounts::findings` raises no gap between two statements. Its months that a statement covers keep their state "stimmt" or "weicht ab". With "jährlich" a month is missing only 12 months after the last one covered.
4. **Where the owner sets it.** In the menu of the account in Konten (beside "Konto umbenennen …"): "Kontoart …", a dialog with the kind and the rhythm (rule 18 of `decision-views.md`: one short input). The rhythm label above the months says the rhythm in use ("jährlich", "ohne Auszüge").
5. **Start and the sum follow.** A step "fehlt ein Kontoauszug" on Start comes only from a gap the rhythm expects. The sum of all accounts stays as it is (every account with an opening).

## Done when

- [x] Tests in `account_months/tests.rs` with invented accounts, failing on the code before: an account with one statement and the rhythm "keine" has no month "fehlt"; with "jährlich" the 11 months after its statement are not "fehlt" and the 13th is; a Girokonto with a gap of one month between two statements still shows it.
- [x] A test of `accounts::findings`: no `Gap` for an account with "keine".
- [x] The migration keeps every account and booking (test on a database of the schema before).
- [x] `knowledge/decision-statements.md` has a section "Kinds of accounts (#159)", FA-91 and FA-93 say it.
- [ ] On the owner's archive: the account of shares shows no "fehlt" after its kind was set, and no step for it stands on Start (checked in the installed app).
- [x] The check passes (2026-12-02, on main with #163: 748 files, 0 errors; cargo test 489 passed, 5 ignored, plus 3; vitest 303). The new tests pass; on the code before they do not compile, as the rhythm did not exist.

## Out of scope

- An account of the kind Depot with its value and its deposits, belongs to #160.
- Reading a yearly statement of shares or of a depot as a kind of document of its own, belongs to #160 (Out of scope there, later).
