use std::collections::{BTreeMap, BTreeSet};

use super::payees::{CAFE, CAFE_CLOSED, ONCE, REFUND_MONTH};
use super::plan::{months, net_of};
use super::*;

/// The category a payee belongs to, as `categories.json` names it.
fn category_of(name: &str) -> &'static str {
    PAYEES
        .iter()
        .find(|payee| payee.name == name)
        .map(|payee| payee.category)
        .or_else(|| {
            ONCE.iter()
                .find(|once| once.name == name)
                .map(|once| once.category)
        })
        .unwrap_or("Sonstige Ausgaben")
}

/// Every file under `dir` by its path within it, with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            for (name, bytes) in files(&path) {
                found.insert(
                    format!("{}/{name}", path.file_name().unwrap().to_string_lossy()),
                    bytes,
                );
            }
        } else {
            found.insert(
                path.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read(&path).unwrap(),
            );
        }
    }
    found
}

/// The spending of each category in each month: what went out, less what came back.
fn spending_by_month() -> BTreeMap<Month, BTreeMap<&'static str, i64>> {
    let mut spent: BTreeMap<Month, BTreeMap<&'static str, i64>> = BTreeMap::new();
    for planned in plan(2025).bookings {
        let booking = &planned.booking;
        let category = category_of(booking.party);
        let moved = [Own::Giro.party(), Own::Savings.party()].contains(&booking.party);
        let income = [super::payees::EMPLOYER, super::payees::BANK].contains(&booking.party);
        if moved || income {
            continue;
        }
        *spent
            .entry((booking.on.year(), booking.on.month()))
            .or_default()
            .entry(category)
            .or_default() -= booking.amount;
    }
    spent
}

#[test]
fn the_same_seed_gives_the_same_chat_corpus() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    generate(2025, first.path());
    generate(2025, second.path());
    let (a, b) = (files(first.path()), files(second.path()));
    let pdfs = a.keys().filter(|name| name.ends_with(".pdf")).count();
    assert_eq!(pdfs, 2 * 27 + 27 + 30);
    assert!(a == b, "two runs with one seed differ");
}

#[test]
fn the_chat_corpus_has_bookings_in_every_month_of_the_two_years_before_its_day() {
    let booked: BTreeSet<Month> = plan(2025)
        .bookings
        .iter()
        .map(|planned| (planned.booking.on.year(), planned.booking.on.month()))
        .collect();
    let every: BTreeSet<Month> = months().collect();
    assert_eq!(booked, every);
    assert!(every.contains(&(2023, 1)) && every.contains(&(2024, 12)));
}

#[test]
fn the_chat_corpus_has_no_booking_on_or_after_its_day() {
    assert!(
        plan(2025)
            .bookings
            .iter()
            .all(|planned| planned.booking.on < CHAT_DAY)
    );
}

#[test]
fn no_category_is_the_whole_spending_of_a_month() {
    for (month, categories) in spending_by_month() {
        let spending = categories.values().filter(|cents| **cents > 0).count();
        assert!(spending >= 3, "{month:?} spends on {spending} categories");
    }
}

#[test]
fn two_parties_share_their_first_word() {
    let first_words: Vec<&str> = PAYEES
        .iter()
        .filter_map(|payee| payee.name.split_whitespace().next())
        .collect();
    let shared: BTreeSet<&str> = first_words
        .iter()
        .filter(|word| first_words.iter().filter(|other| other == word).count() == 2)
        .copied()
        .collect();
    assert_eq!(shared.len(), 2, "{shared:?}");
    for word in shared {
        let alike: Vec<_> = PAYEES
            .iter()
            .filter(|payee| payee.name.starts_with(word))
            .collect();
        assert_ne!(alike[0].category, alike[1].category, "{word}");
    }
}

#[test]
fn one_month_has_more_refunds_than_spending_in_a_category() {
    let spent = spending_by_month();
    let refunded: Vec<(&Month, &&str)> = spent
        .iter()
        .flat_map(|(month, categories)| {
            categories
                .iter()
                .filter(|(_, cents)| **cents < 0)
                .map(move |(category, _)| (month, category))
        })
        .collect();
    assert_eq!(refunded, vec![(&REFUND_MONTH, &"Kleidung")]);
}

#[test]
fn one_month_of_the_year_before_has_no_booking_of_a_category_booked_in_every_other_month() {
    let spent = spending_by_month();
    let cafe = category_of(CAFE);
    let without: Vec<&Month> = spent
        .iter()
        .filter(|(_, categories)| !categories.contains_key(cafe))
        .map(|(month, _)| month)
        .collect();
    assert_eq!(without, vec![&CAFE_CLOSED]);
}

#[test]
fn every_invoice_adds_up_at_19_per_cent() {
    for invoice in plan(2025).invoices {
        assert_eq!(invoice.net + invoice.vat, invoice.gross);
        assert_eq!(
            (invoice.net * 19 + 50) / 100,
            invoice.vat,
            "{}",
            invoice.number
        );
    }
    assert_eq!(net_of(41_280), 34_689);
}

#[test]
fn some_invoices_are_open_on_the_day_and_one_is_overdue() {
    let planned = plan(2025);
    let paid: BTreeSet<String> = planned
        .bookings
        .iter()
        .filter_map(|planned| {
            planned
                .booking
                .purpose
                .strip_prefix("Rechnung ")
                .map(str::to_owned)
        })
        .collect();
    let unpaid: Vec<_> = planned
        .invoices
        .iter()
        .filter(|invoice| !paid.contains(&invoice.number))
        .collect();
    let open = unpaid
        .iter()
        .filter(|invoice| invoice.due >= CHAT_DAY)
        .count();
    let overdue = unpaid
        .iter()
        .filter(|invoice| invoice.due < CHAT_DAY)
        .count();
    assert_eq!((unpaid.len(), open, overdue), (3, 2, 1));
}
