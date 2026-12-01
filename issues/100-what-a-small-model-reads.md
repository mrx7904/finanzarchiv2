# #100 What a small model reads is taken kindly and checked by rules

**Goal:** On a computer with little memory the small model's answers are read where a person would read them, its plain mistakes are caught, and a well-known name takes its category by rule before the model is asked.
**Requirements**: FA-19, FA-46 · **Depends on**: #14, #43, #76

Found on 2026-12-01 on the owner's archive of the Mac with 8 GB, which reads with the small model of #76: invoices waited because the model wrote an amount with a space inside ("112 ,98 €") or a date with a short month ("15/ Mrz 2026"), and gave the net and the tax as one amount of one line, so a receipt failed its sum. The model gave a savings account the category of groceries and well-known shops categories they never have; the measurement of 31 of 31 in `decision-parties.md` was of the large model.

## Done when

- [x] An amount the model copied with a space around its comma or point is read (`parse::loose_amount`); a date with a short month ("Mrz", "Sept", "Okt") or a slash after the day is read (`parse::first_date`).
- [x] A net and a tax given as the same amount of the same line are both dropped, with a finding that says so.
- [x] A rule gives well-known names their category before the model is asked: groceries, drugstores, restaurants and fast food, filling stations and parking, trains, subscriptions, games and cinemas, telephone, clothing, pharmacies, savings and universities (`categorize::RULES`). A rule whose category does not fit the direction of the bookings gives none, and the model is not asked.
- [x] At each start the rules stand above what the model gave before them; the owner's choice is never touched (`categorize::rules_over_model`).
- [x] Tests with invented names and values.

## Evidence

Built, 2026-12-01. `readers::parse::tests::what_a_small_model_copies_loosely_is_still_read`, `categorize::tests::a_well_known_name_takes_its_category_by_rule_and_never_against_its_direction`. Counts of the checks in the commit.

## Out of scope

- Measuring the small model on the categories: open, the owner looks at "Partner" after the next start.
- The chosen model itself: #76.
