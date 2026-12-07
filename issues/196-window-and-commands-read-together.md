# #196 The window and the commands are read together

**Goal:** What the sections of the block "Clean code" kept at the border between the window and the core, because each could change only its own side, is settled from both sides at once: the core reckons and judges, the window shows, and what crosses the border is a type.
**Requirements**: FA-99 · **Depends on**: #185

Named by the sections #177 to #183 for #185, the issue "that reads the window and the commands together". #185 holds the thresholds and the kinds of comments and changes no code of a section (its "Out of scope"), so it gathered them here on 2026-12-07, on the owner's behalf. Each stands in the issue of its section under "Named for #185" or in "Found" with the reason K-shape, K-core or K-reach, with its places.

## Required

1. **The window holds no business rule (F7).** What the window reckons or judges from the figures of the core moves into the core, and the window shows its answer:
   - the sums, shares, changes in percent and judgements of better or worse of the charts and their tips, of Umsätze and of Auswertungen (#180, #182);
   - the count that waits in Prüfen summed from the groups, and what counts as being read in the intake (#180);
   - the tone and the word of a row and an order, what goes when a document is deleted, when a payment by another person is offered, the order of "Der Reihe nach prüfen" and the question that comes next (#181);
   - the sums and the states of the recurring payments, the state of a month of a payment, the balance at the end of a month and a week, the accounts that agree and the months that lack, when a booking is spending, the lowest balance of the line of Start beside `lowestDay` of the core, the counts of Start, and what an account by hand expects (#182);
   - when a lump sum, a reduction and a part of the bar of Steuern show, the words of the Pauschbetrag, when "Beleg zuordnen" is offered and which value of a document is its amount (#183).
2. **A closed set that crosses the border is a type (D2).** The kind, the state, the payment and the type of file of a document, the key of a question, the status of an export, the stage of a job, the direction of a booking and the fields of a payslip are text in the commands and in `src/bindings.ts` today (#179 to #182).
3. **"None" is no number (D1) and a choice is no flag (F4).** The 0 of "not linked" and of "without a party", in the commands and in a jump to Umsätze, and the flags of the commands (#179, #180).
4. **What the commands read by place and write themselves.** The tuples of the core the commands read by position (N3), the queries that stand in `commands/` and not in the core (F6), and "Art ändern …" of several documents as one call per document (#179, #181).
5. **Nothing twice (S1).** A day in German (`strftime("%d.%m.%Y")`) written in some twenty places of the core (#177, #178), and `id32`, `cents` and `database` written once per file of `commands/` (#179).
6. **The arguments that stay over the threshold for this border.** `ask_chat`, `create_hand_account`, `list_booking_months` and `not_recurring` (K-shape) and `tax_year_into` (K-reach) of `commands/`, and the functions of the core kept by K-reach in "What stays over a threshold" of `knowledge/decision-clean-code.md`. Where one comes under its threshold its row there goes, which the check asks for.
7. **Nothing the app does changes**, but where the issue names it: the same numbers and words in every view, the same files written.

## Done when

- [ ] Each item of "Required" is settled or kept with its reason in this issue.
- [ ] `src/bindings.ts` after `npm run bindings` carries the types of 2 and 3, and the window reads them.
- [ ] `npm run check:views` gives no finding the commit before it does not give.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The faults the sections found: #186 to #195.
- The thresholds and the kinds of comments: #173, #185.
