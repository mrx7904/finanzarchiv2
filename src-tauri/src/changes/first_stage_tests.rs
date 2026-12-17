//! Each action of the first stage the chat will be given, changed on an invented archive and taken back: every table
//! stands as before, row by row.

use super::stage_rows::{booking, category, day, depot, giro, invoice, party, taken_back_whole};
use super::tests::{changed, count, made};
use super::{Action, Actor, UndoError, keep, undo};
use crate::money::Cents;
use crate::parties::{self, Choice, overview};
use crate::testing::{every_row, ready_archive, t0};

#[test]
fn the_category_of_a_party_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    booking(conn, giro(conn), -1_250, Some(shop));
    let chosen = category(conn, 9);
    taken_back_whole(conn, Action::SetPartyCategory, |c| {
        overview::set_category(c, shop, Some(chosen), t0())
    });
}

#[test]
fn the_category_of_a_booking_is_taken_back_whole_also_for_all_of_its_party() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, giro(conn), -1_250, Some(shop));
    let chosen = category(conn, 9);
    taken_back_whole(conn, Action::ChooseCategory, |c| {
        parties::choose_category(c, paid, Choice::for_booking(Some(chosen)), t0())
    });
    taken_back_whole(conn, Action::ChooseCategory, |c| {
        parties::choose_category(c, paid, Choice::for_party(None), t0())
    });
}

#[test]
fn the_category_of_many_bookings_is_one_change_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let account = giro(conn);
    let shop = party(conn, "Probe Laden");
    let paid: Vec<i64> = (0..3)
        .map(|_| booking(conn, account, -1_250, Some(shop)))
        .collect();
    let chosen = category(conn, 10);
    taken_back_whole(conn, Action::ChooseCategory, |c| {
        paid.iter().try_for_each(|&one| {
            parties::choose_category(c, one, Choice::for_booking(Some(chosen)), t0())
        })
    });
}

#[test]
fn a_booking_following_its_party_again_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, giro(conn), -1_250, Some(shop));
    let own = Choice::for_booking(Some(category(conn, 9)));
    parties::choose_category(conn, paid, own, t0()).unwrap();
    taken_back_whole(conn, Action::FollowParty, |c| {
        parties::follow_party(c, paid, t0())
    });
}

#[test]
fn renaming_a_party_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    taken_back_whole(conn, Action::RenameParty, |c| {
        overview::rename(c, shop, "Probe Markt")
    });
}

#[test]
fn merging_parties_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let account = giro(conn);
    let from = party(conn, "Probe Laden Nord");
    let into = party(conn, "Probe Laden");
    booking(conn, account, -1_250, Some(from));
    invoice(conn, 1, from, 1_250);
    taken_back_whole(conn, Action::MergeParties, |c| {
        parties::merge(c, from, into, t0())
    });
}

#[test]
fn splitting_a_spelling_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let account = giro(conn);
    let from = party(conn, "Probe Laden Nord");
    let into = party(conn, "Probe Laden");
    booking(conn, account, -1_250, Some(from));
    parties::merge(conn, from, into, t0()).unwrap();
    let spelling = count(
        conn,
        "SELECT id FROM party_aliases WHERE spelling = 'Probe Laden Nord'",
    );
    taken_back_whole(conn, Action::SplitSpelling, |c| {
        parties::split(c, spelling, t0())
    });
}

#[test]
fn needs_no_document_is_taken_back_whole_for_a_booking_and_for_its_party() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, giro(conn), -1_250, Some(shop));
    taken_back_whole(conn, Action::SetNeedsNoDocument, |c| {
        crate::bookings::detail::set_needs_no_document(c, paid, true)
    });
    taken_back_whole(conn, Action::SetNeedsNoDocument, |c| {
        crate::bookings::detail::set_party_needs_no_document(c, paid, true)
    });
}

#[test]
fn linking_an_invoice_and_releasing_it_are_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, giro(conn), -1_250, Some(shop));
    let bill = invoice(conn, 1, shop, 1_250);
    taken_back_whole(conn, Action::LinkToBooking, |c| {
        crate::links::answer(c, bill, Some(paid), t0())
    });
    crate::links::answer(conn, bill, Some(paid), t0()).unwrap();
    let link = count(conn, "SELECT id FROM links WHERE undone_at IS NULL");
    taken_back_whole(conn, Action::UndoLink, |c| {
        crate::links::undo(c, link, t0())
    });
}

#[test]
fn assigning_an_order_invoice_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let bill = invoice(conn, 1, shop, 1_250);
    conn.execute(
        "INSERT INTO orders (shop, order_number, total_cents, found_at, no_invoice_at) VALUES ('Probe Laden', 'P-1', 1250, 'x', 'x')",
        [],
    )
    .unwrap();
    let order = conn.last_insert_rowid();
    taken_back_whole(conn, Action::AssignOrderInvoice, |c| {
        crate::orders::assign(c, order, bill)
    });
}

#[test]
fn paid_outside_and_paid_by_are_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Handwerk");
    let erika = party(conn, "Erika Beispiel");
    booking(conn, giro(conn), -5_000, Some(erika));
    let bill = invoice(conn, 1, shop, 5_000);
    taken_back_whole(conn, Action::MarkPaidOutside, |c| {
        crate::paid_outside::mark(c, bill, t0())
    });
    taken_back_whole(conn, Action::MarkPaidBy, |c| {
        crate::paid_by::mark(c, bill, crate::paid_by::by(erika, &[]), t0())
    });
}

#[test]
fn renaming_a_document_and_correcting_a_value_are_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let bill = invoice(conn, 1, party(conn, "Probe Laden"), 1_250);
    taken_back_whole(conn, Action::RenameDocument, |c| {
        crate::naming::rename(c, bill, "Probe Rechnung")
    });
    taken_back_whole(conn, Action::CorrectValue, |c| {
        crate::corrections::correct(c, bill, "gross", "13,50", t0())
    });
}

#[test]
fn an_own_name_comes_back_after_renaming() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let bill = invoice(conn, 1, party(conn, "Probe Laden"), 1_250);
    crate::naming::rename(conn, bill, "Eigene Probe").unwrap();
    taken_back_whole(conn, Action::RenameDocument, |c| {
        crate::naming::rename(c, bill, "")
    });
    let name: String = conn
        .query_row("SELECT name FROM documents WHERE id = ?1", [bill], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(name, "Eigene Probe");
}

#[test]
fn a_tax_assignment_and_a_tax_rule_are_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let school = party(conn, "Probe Akademie");
    let paid = booking(conn, giro(conn), -9_000, Some(school));
    invoice(conn, 1, school, 4_000);
    let assignment = crate::taxes::Assignment {
        category: "arbeitsmittel".into(),
        share_percent: 100,
        refunded_cents: 0,
        labour_cents: None,
    };
    taken_back_whole(conn, Action::AssignTax, |c| {
        crate::taxes::assign(c, crate::taxes::On::Booking(paid), &assignment, t0())
    });
    let rule = crate::taxes::rules::Rule {
        party: school,
        category: "fortbildung".into(),
        share_percent: 100,
        refunded: crate::taxes::rules::Share::NONE,
        period: crate::taxes::rules::Period {
            from: None,
            until: None,
        },
        with_bookings: true,
    };
    taken_back_whole(conn, Action::SaveTaxRule, |c| {
        crate::taxes::rules::add(c, &rule, t0())
    });
}

#[test]
fn a_booking_by_hand_added_changed_and_removed_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let cash =
        crate::testing::account_by_hand(conn, "Probekasse", crate::hand::HandKind::Cash, day(1, 1));
    let mut entered = crate::hand::Booking {
        day: "2026-03-02".into(),
        cents: -1_250,
        party: "Probe Markt".into(),
        purpose: "Probe".into(),
        category: None,
    };
    taken_back_whole(conn, Action::AddHandBooking, |c| {
        crate::hand::add(c, cash, &entered, t0())
    });
    let added = crate::hand::add(conn, cash, &entered, t0()).unwrap();
    entered.cents = -2_500;
    taken_back_whole(conn, Action::ChangeHandBooking, |c| {
        crate::hand::change(c, added, &entered, t0())
    });
    taken_back_whole(conn, Action::RemoveHandBooking, |c| {
        crate::hand::remove(c, added, t0())
    });
}

#[test]
fn moving_to_an_account_by_hand_always_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let account = giro(conn);
    let fund = party(conn, "Probe Fonds");
    let first = booking(conn, account, -10_000, Some(fund));
    booking(conn, account, -10_000, Some(fund));
    let asked = crate::depot::MoveAsked {
        booking: first,
        account: depot(conn),
        moving: crate::depot::Moving::Always,
    };
    taken_back_whole(conn, Action::MoveToHandAccount, |c| {
        crate::depot::move_by_owner(c, asked, t0())
    });
}

#[test]
fn a_depot_value_set_and_changed_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let fund = depot(conn);
    let worth = |cents| Cents::new(cents);
    let set = crate::depot::Valued {
        day: day(3, 31),
        worth: worth(100_000),
    };
    taken_back_whole(conn, Action::SetDepotValue, |c| {
        crate::depot::set_value(c, fund, set, t0())
    });
    crate::depot::set_value(conn, fund, set, t0()).unwrap();
    let moved = crate::depot::Changed {
        from: day(3, 31),
        to: crate::depot::Valued {
            day: day(4, 30),
            worth: worth(120_000),
        },
    };
    taken_back_whole(conn, Action::ChangeDepotValue, |c| {
        crate::depot::change_value(c, fund, moved, t0())
    });
}

#[test]
fn not_recurring_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let key = crate::recurring::RecurringKey {
        party: party(conn, "Probe Verlag"),
        incoming: false,
        rhythm: crate::recurring::Rhythm::Monthly,
        since: day(1, 5),
    };
    taken_back_whole(conn, Action::NotRecurring, |c| {
        crate::recurring::reject(c, &key, t0())
    });
}

#[test]
fn no_move_is_taken_back_and_the_move_is_made_again() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let account = giro(conn);
    let out = booking(conn, account, -10_000, None);
    let into = booking(conn, account, 10_000, None);
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'probe', '{}', 'x')",
        [out, into],
    )
    .unwrap();
    let pair = conn.last_insert_rowid();
    taken_back_whole(conn, Action::UndoMove, |c| {
        crate::moves::undo(c, pair, t0())
    });
    let standing = count(
        conn,
        &format!("SELECT count(*) FROM booking_pairs WHERE id = {pair} AND undone_at IS NULL"),
    );
    assert_eq!(standing, 1, "the move stands again");
}

#[test]
fn changing_the_kind_of_one_and_of_several_documents_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let first = invoice(conn, 1, shop, 1_250);
    let second = invoice(conn, 2, shop, 2_500);
    taken_back_whole(conn, Action::ChangeKind, |c| {
        crate::corrections::change_kind(c, first, crate::kinds::Kind::Receipt, t0())
    });
    taken_back_whole(conn, Action::ChangeKinds, |c| {
        crate::corrections::change_kinds(c, &[first, second], crate::kinds::Kind::Delivery, t0())
    });
}

#[test]
fn adding_and_renaming_a_category_are_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    taken_back_whole(conn, Action::AddCategory, |c| {
        parties::add_category(c, "Haustiere", "out")
    });
    let pets = parties::add_category(conn, "Haustiere", "out").unwrap();
    taken_back_whole(conn, Action::RenameCategory, |c| {
        parties::rename_category(c, pets, "Tiere")
    });
}

#[test]
fn a_name_template_is_taken_back_whole() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    invoice(conn, 1, party(conn, "Probe Laden"), 1_250);
    taken_back_whole(conn, Action::SetNameTemplate, |c| {
        crate::naming::apply_template(c, crate::kinds::Kind::Invoice, "{absender} {betrag}")
    });
}

#[test]
fn a_deleted_document_is_kept_but_not_undoable() {
    let (dir, ready) = ready_archive();
    let conn = ready.connection();
    let bill = invoice(conn, 1, party(conn, "Probe Laden"), 1_250);
    let root = crate::documents::archive_root(&dir.path().join(crate::archive::FILE_NAME));
    let deleted = changed(keep(conn, made(Action::DeleteDocument), |c| {
        crate::documents::delete_rows(c, &root, bill).map(|_| ())
    }));
    let after = every_row(conn);
    assert!(matches!(
        undo(conn, deleted, Actor::Window, t0()),
        Err(UndoError::NotUndoable)
    ));
    assert_eq!(every_row(conn), after);
    let about = count(
        conn,
        &format!(
            "SELECT subject FROM change_subjects WHERE change_id = {deleted} AND kind = 'document'"
        ),
    );
    assert_eq!(about, bill);
}
