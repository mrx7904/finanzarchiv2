//! The owner's reply sent through the card as the window sends it: the choices it names ticked, else its text under
//! "Andere". Every label here is written for the test.

use finanzarchiv2_lib::chat::{By, Choice, Choosing, Thing};

use super::super::replied::through_card;

/// A choice of the app for the party `id`.
fn of_a_party(label: &str, id: i64) -> Choice {
    Choice {
        label: label.into(),
        detail: String::new(),
        count: Some(2),
        cents: Some(6_000),
        sides: None,
        within: None,
        by: By::App,
        thing: Some(Thing::Party(id)),
        first_month: None,
        last_month: None,
        preselected: false,
    }
}

fn shops() -> Vec<Choice> {
    vec![
        of_a_party("Beispiel Laden Nord", 1),
        of_a_party("Beispiel Laden Süd", 2),
        of_a_party("Muster Kiosk", 3),
    ]
}

#[test]
fn a_reply_that_names_a_choice_by_every_word_ticks_it_and_is_kept_as_meant() {
    let reply = through_card(&shops(), Choosing::One, "den beispiel laden SÜD bitte");
    assert_eq!(
        (reply.chosen.picked.as_slice(), reply.chosen.other.as_str()),
        (&[1][..], "")
    );
    assert_eq!(reply.sentence(), "Gemeint: Beispiel Laden Süd");
    assert_eq!(reply.asking().chosen.picked, [1]);
}

#[test]
fn a_reply_that_names_no_choice_goes_under_andere() {
    let reply = through_card(&shops(), Choosing::One, " den beim Bahnhof ");
    assert!(reply.chosen.picked.is_empty());
    assert_eq!(reply.chosen.other, "den beim Bahnhof");
    assert_eq!(reply.sentence(), "den beim Bahnhof");
}

#[test]
fn a_card_of_one_choice_ticks_none_where_the_reply_names_two() {
    let text = "Beispiel Laden Nord und Beispiel Laden Süd";
    let one = through_card(&shops(), Choosing::One, text);
    assert!(one.chosen.picked.is_empty());
    assert_eq!(one.chosen.other, text);
    let several = through_card(&shops(), Choosing::Several, text);
    assert_eq!(several.chosen.picked, [0, 1]);
    assert_eq!(
        several.sentence(),
        "Gemeint: Beispiel Laden Nord, Beispiel Laden Süd"
    );
}
