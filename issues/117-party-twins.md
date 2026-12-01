# #117 Parties that are one stand as one

**Goal:** In "Partner" each shop, firm and person stands once, under a name that reads well: the stores of a chain are the chain, a short and a long form of one name are one party, a person with and without a middle name is one, and a document belongs to its sender as read now.
**Requirements**: FA-30 · **Depends on**: #98, #110, #116

Asked by the owner on 2026-12-01: "Kannst du die Partner bitte einmal durchgehen? Da sind so viele Dopplungen". On a read-only copy of the archive 327 parties had bookings or documents. 31 groups started with the same word, most of them one party:

1. **Stores of a chain** with their owner or place: a supermarket chain nine times with the names of its merchants, discounters, fast food and drugstores with their town or airport.
2. **A short and a long form**: "<firm>" beside "<firm> Deutschland", "<firm> AB" beside "<firm> Limited", the sender of the invoices beside the other side of the bookings, an HTML entity an export left ("+amp,").
3. **A person** with and without a middle name, once with the umlaut written out and once dropped.
4. **A name that is none**: the first spelling read named the party ("Herrn", "<firm> AG +49 …", an IBAN with a time); the documents were read better since (#110), their party stayed.

## Done when

- [x] A store of a chain folds to the chain (`parties::near::CHAINS`), never another business of it ("Lidl Connect", "ALDI TALK"); the chain's party takes the chain's name unless the owner named it.
- [x] An entity an export left is its sign before folding.
- [x] At each start parties whose names are alike are merged (`merge_alike`): the shorter is the start of the longer word by word and starts with no word of a trade, or a long cut name the joined longer begins with, or a person with the same first and last name. Never two categories, two categories by rule, a payment service with a shop, a party the owner parted or a merge the owner took back. The merged party keeps the group's category; a longer form takes the shortest name, a store's name without card word and store number.
- [x] At each start a document belongs to the party of its sender as read now (`follow_senders`), and a party whose name is no spelling in use is named by the most frequent one (`name_by_use`); never a name the owner gave.
- [x] Every merge is a correction "Rückgängig" takes back.
- [x] Tests with invented names; the chain tests fail without the chain folding.

## Evidence

Built, 2026-12-01. `parties::tests::the_stores_of_a_chain_fold_to_the_chain_but_not_its_other_businesses`, `a_chain_merged_at_start_takes_the_chains_name_unless_the_owner_named_it`, `names_that_are_one_are_merged_with_their_category_and_the_shortest_name`, `names_alike_stay_apart_with_two_categories_or_a_merge_taken_back`, `a_document_follows_its_sender_as_read_now`, `a_party_is_named_by_a_spelling_in_use_unless_the_owner_named_it`. On the copy: 9 documents followed their sender, 37 parties merged by folding, 13 by likeness, 20 named by their chain, 4 by a spelling in use; 280 parties instead of 327. Counts of the checks in the commit.

## Out of scope

- A bank and its cash machine with two categories by the model stay two parties; the owner merges them in "Partner" if wanted.
- Names a reader takes from a wrong line (an employee's line read as the sender, a payroll certificate's title read as the employer): readers, not parties.
- A name written last name first ("Muster, Erika") beside the same name cut by a card.
