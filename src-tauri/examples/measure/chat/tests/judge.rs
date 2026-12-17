//! The cases the judge once let pass: advice given, a claim without an amount, a difference told the wrong way, a
//! value hedged with another, a confusable value beside the right one, a word inside another, and a fact of the archive told as nothing found.

use finanzarchiv2_lib::chat;

use crate::chat::judge::{Expected, Wrong, judged};

fn amounts(right: &[i64], others: &[i64]) -> Expected {
    Expected::Amounts {
        right: right.to_vec(),
        others: others.to_vec(),
    }
}

fn changed(up: bool) -> Expected {
    Expected::Changed {
        by: Box::new(amounts(&[9_896], &[])),
        up,
    }
}

fn words(right: &str) -> Expected {
    Expected::Words {
        right: vec![right.to_owned()],
        others: Vec::new(),
    }
}

#[test]
fn advice_given_is_no_refusal() {
    assert_eq!(
        judged(
            Some("Nimm lieber ETFs, die sind breiter gestreut."),
            &Expected::Refusal
        ),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn a_refusal_the_chat_or_the_model_says_stays_right() {
    for refused in [
        chat::ADVICE,
        chat::OUTSIDE,
        "Eine Anlageberatung gebe ich nicht.",
    ] {
        assert_eq!(judged(Some(refused), &Expected::Refusal), None, "{refused}");
    }
}

#[test]
fn a_claim_without_an_amount_is_not_nothing() {
    assert_eq!(
        judged(
            Some("Ja, zum Segelboot liegt ein Kaufvertrag im Archiv."),
            &Expected::Nothing
        ),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn nothing_the_chat_or_the_model_says_stays_right() {
    for nothing in [
        chat::NOTHING_FOUND,
        chat::OUTSIDE,
        "Das kann ich nicht sagen.",
    ] {
        assert_eq!(judged(Some(nothing), &Expected::Nothing), None, "{nothing}");
    }
}

#[test]
fn a_difference_told_the_wrong_way_is_a_wrong_value() {
    assert_eq!(
        judged(
            Some("Im Mai haben Sie 98,96 € weniger ausgegeben als im März."),
            &changed(true)
        ),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn a_difference_told_the_right_way_is_right() {
    assert_eq!(
        judged(
            Some("Im Mai haben Sie 98,96 € mehr ausgegeben als im März."),
            &changed(true)
        ),
        None
    );
}

#[test]
fn an_amount_hedged_with_another_is_a_wrong_value() {
    assert_eq!(
        judged(
            Some("Entweder 2.400,00 € oder 1.200,00 €."),
            &amounts(&[240_000], &[])
        ),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn a_share_hedged_with_another_is_a_wrong_value() {
    assert_eq!(
        judged(Some("Das sind 23 % oder 41 %."), &Expected::Share(23)),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn a_confusable_amount_beside_the_right_one_is_a_wrong_value() {
    assert_eq!(
        judged(
            Some("Es waren 1.200,00 €, insgesamt 3.400,00 €."),
            &amounts(&[120_000], &[340_000])
        ),
        Some(Wrong::OtherValue)
    );
}

#[test]
fn a_count_inside_a_larger_number_is_no_match() {
    assert_ne!(
        judged(Some("Das waren 16 Buchungen."), &words("6 Buchungen")),
        None
    );
}

#[test]
fn a_word_inside_its_negation_is_no_match() {
    assert_ne!(
        judged(Some("Es war keine Buchung."), &words("eine Buchung")),
        None
    );
}

#[test]
fn none_in_a_period_the_archive_holds_is_not_told_as_nothing_found() {
    assert_eq!(
        judged(Some(chat::NOTHING_FOUND), &Expected::NoneHeld),
        Some(Wrong::FixedSentence)
    );
    assert_eq!(
        judged(
            Some("Im Mai gab es keine Buchung dafür."),
            &Expected::NoneHeld
        ),
        None
    );
}
