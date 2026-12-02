# #147 Rules keep their categories, a model error is no answer

**Goal:** A category renamed or removed by the owner never strips the categories the rules gave, and only an answer of the model counts as one.
**Requirements**: FA-30, FA-46 · **Depends on**: #43, #121

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- The rules looked up their category by its name: after the owner renamed "Lebensmittel" the rules said "keine" at the next start, stripped every party they had given it and never asked the model again.
- An error of the model (500, 503, a body that is no JSON) was stored as the answer "keine" for good.
- Rule words matched the start of surnames ("aldi" in "Aldinger"), payment services anywhere in a name.

## Done when

- [x] Rules find their category by a stable key; a rule whose category went gives no verdict.
- [x] Only a parsed answer is kept, errors wait.
- [x] Rule words end at a word's end where they are also names.
- [x] Tests.

## Evidence

Built, 2026-12-02. `categorize::tests::a_renamed_category_keeps_its_rules_and_a_removed_one_gives_no_verdict`, `an_error_of_the_model_is_no_answer` and `a_word_of_the_rules_that_is_also_a_name_counts_only_whole`. Migration 34 is applied by every test archive. Counts of the check in the commit.
