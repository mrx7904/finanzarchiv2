//! The bound for a question back: which of the things a word names give answers so far apart that a guess matters.

use super::super::choosing::{MAX_CHOICES, among, clearly_other};

/// Euros and cents as cents, so the table reads as amounts.
fn euros(euros: i64, cents: i64) -> i64 {
    euros * 100 + cents
}

#[test]
fn a_tenth_of_the_larger_and_ten_euros_differ_clearly() {
    assert!(clearly_other(euros(100, 0), euros(10, 0)));
    assert!(clearly_other(euros(10, 0), euros(100, 0)));
}

#[test]
fn less_than_ten_euros_never_differs_clearly() {
    assert!(!clearly_other(euros(100, 0), euros(9, 99)));
    assert!(!clearly_other(euros(9, 50), euros(9, 50)));
    assert!(clearly_other(euros(50, 0), euros(10, 0)));
    assert!(!clearly_other(euros(50, 0), euros(9, 99)));
}

#[test]
fn less_than_a_tenth_of_the_larger_never_differs_clearly() {
    assert!(clearly_other(euros(200, 0), euros(20, 0)));
    assert!(!clearly_other(euros(200, 0), euros(19, 99)));
}

#[test]
fn the_signs_are_ignored() {
    assert!(clearly_other(euros(500, 0), -euros(60, 0)));
    assert!(clearly_other(-euros(500, 0), euros(60, 0)));
    assert!(!clearly_other(-euros(500, 0), -euros(40, 0)));
}

#[test]
fn the_choices_are_those_clearly_other_against_the_largest_the_largest_first() {
    assert_eq!(among(&[euros(100, 0), euros(400, 0), euros(20, 0)]), [1, 0]);
    assert_eq!(
        among(&[-euros(60, 0), euros(500, 0)]),
        [1, 0],
        "spending and income alike"
    );
}

#[test]
fn equal_sums_keep_their_order() {
    assert_eq!(
        among(&[euros(400, 0), euros(240, 0), euros(240, 0)]),
        [0, 1, 2]
    );
}

#[test]
fn sums_that_do_not_differ_clearly_from_each_other_give_no_choice() {
    assert!(among(&[euros(240, 0), euros(240, 0)]).is_empty());
    assert!(among(&[euros(39, 99); 8]).is_empty());
    assert!(among(&[euros(240, 0), euros(235, 0)]).is_empty());
    assert_eq!(among(&[euros(240, 0), euros(200, 0)]), [0, 1]);
}

#[test]
fn fewer_than_two_give_no_choice() {
    assert!(among(&[euros(500, 0)]).is_empty());
    assert!(among(&[euros(100, 0), euros(9, 99)]).is_empty());
    assert!(among(&[euros(9, 50), euros(9, 50)]).is_empty());
    assert!(among(&[]).is_empty());
}

#[test]
fn more_than_the_choices_a_question_back_holds_keep_the_largest() {
    let sums: Vec<i64> = (1..=12).map(|at| euros(100 * at, 0)).collect();
    let chosen = among(&sums);
    assert_eq!(chosen.len(), MAX_CHOICES);
    assert_eq!(chosen.first(), Some(&11));
    assert!(chosen.iter().all(|at| *at >= sums.len() - MAX_CHOICES));
}
