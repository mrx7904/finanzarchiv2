//! Each command that answered "ok" when nothing changed, run on what already stands: the log keeps nothing, so the
//! window is told that nothing changed.

use rusqlite::Connection;

use super::stage_rows::{booking, category, day, depot, giro, invoice, party};
use super::tests::{count, made};
use super::{Action, Kept, keep};
use crate::money::Cents;
use crate::parties::{self, Choice, overview};
use crate::testing::{ready_archive, t0};

/// Runs `change` as one change of the window and checks that it changed nothing the log keeps.
fn changes_nothing<T: std::fmt::Debug, E: std::fmt::Debug>(
    conn: &Connection,
    action: Action,
    change: impl FnOnce(&Connection) -> Result<T, E>,
) {
    let kept = keep(conn, made(action), change).unwrap();
    assert!(
        matches!(kept, Kept::Unchanged { .. }),
        "{action:?}: {kept:?}"
    );
    assert_eq!(count(conn, "SELECT count(*) FROM changes"), 0);
}

#[test]
fn undoing_an_undone_link_or_move_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let account = giro(conn);
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, account, -1_250, Some(shop));
    let bill = invoice(conn, 1, shop, 1_250);
    crate::links::answer(conn, bill, Some(paid), t0()).unwrap();
    let link = count(conn, "SELECT id FROM links");
    crate::links::undo(conn, link, t0()).unwrap();
    changes_nothing(conn, Action::UndoLink, |c| {
        crate::links::undo(c, link, t0())
    });
    let into = booking(conn, account, 1_250, None);
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at, undone_at) VALUES (?1, ?2, 'probe', '{}', 'x', 'x')",
        [paid, into],
    )
    .unwrap();
    let pair = conn.last_insert_rowid();
    changes_nothing(conn, Action::UndoMove, |c| {
        crate::moves::undo(c, pair, t0())
    });
}

#[test]
fn undoing_an_undone_paid_by_paid_outside_or_filing_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let bill = invoice(conn, 1, party(conn, "Probe Handwerk"), 5_000);
    changes_nothing(conn, Action::UndoPaidBy, |c| {
        crate::paid_by::undo(c, bill, t0())
    });
    changes_nothing(conn, Action::UndoPaidOutside, |c| {
        crate::paid_outside::undo(c, bill, t0())
    });
    changes_nothing(conn, Action::UndoFiling, |c| {
        crate::checks::undo(c, bill, t0())
    });
}

#[test]
fn a_hint_never_dismissed_or_dismissed_again_with_its_numbers_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    changes_nothing(conn, Action::UndismissHint, |c| {
        crate::hints::undismiss(c, "probe")
    });
    crate::hints::dismiss(conn, "probe", "1", t0()).unwrap();
    changes_nothing(conn, Action::DismissHint, |c| {
        crate::hints::dismiss(c, "probe", "1", t0())
    });
}

#[test]
fn not_recurring_twice_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let key = crate::recurring::RecurringKey {
        party: party(conn, "Probe Verlag"),
        incoming: false,
        rhythm: crate::recurring::Rhythm::Monthly,
        since: day(1, 5),
    };
    crate::recurring::reject(conn, &key, t0()).unwrap();
    changes_nothing(conn, Action::NotRecurring, |c| {
        crate::recurring::reject(c, &key, t0())
    });
}

#[test]
fn a_deposit_declined_twice_or_asked_again_unasked_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let fund = depot(conn);
    let paid = booking(conn, giro(conn), -10_000, None);
    changes_nothing(conn, Action::AskDepotDepositAgain, |c| {
        crate::depot::deposits::ask_again(c, fund, paid)
    });
    crate::depot::deposits::decline(conn, fund, paid, t0()).unwrap();
    changes_nothing(conn, Action::DeclineDepotDeposit, |c| {
        crate::depot::deposits::decline(c, fund, paid, t0())
    });
}

#[test]
fn renaming_to_the_same_name_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    overview::rename(conn, shop, "Probe Markt").unwrap();
    changes_nothing(conn, Action::RenameParty, |c| {
        overview::rename(c, shop, "Probe Markt")
    });
    let (account, _) = giro(conn);
    changes_nothing(conn, Action::RenameAccount, |c| {
        crate::accounts::rename(c, account, "Probekonto")
    });
    let first = category(conn, 0);
    let name: String = conn
        .query_row(
            "SELECT name FROM categories WHERE id = ?1",
            [first],
            |row| row.get(0),
        )
        .unwrap();
    changes_nothing(conn, Action::RenameCategory, |c| {
        parties::rename_category(c, first, &name)
    });
    let bill = invoice(conn, 1, shop, 1_250);
    crate::naming::rename(conn, bill, "Eigene Probe").unwrap();
    changes_nothing(conn, Action::RenameDocument, |c| {
        crate::naming::rename(c, bill, "Eigene Probe")
    });
}

#[test]
fn setting_the_same_opening_balance_or_depot_value_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let fund = depot(conn);
    let opening = Cents::new(5_000);
    crate::accounts::set_owners_opening(conn, fund, day(1, 1), opening).unwrap();
    changes_nothing(conn, Action::SetOpeningBalance, |c| {
        crate::accounts::set_owners_opening(c, fund, day(1, 1), opening)
    });
    let value = crate::depot::Valued {
        day: day(3, 31),
        worth: Cents::new(100_000),
    };
    crate::depot::set_value(conn, fund, value, t0()).unwrap();
    changes_nothing(conn, Action::SetDepotValue, |c| {
        crate::depot::set_value(c, fund, value, t0())
    });
}

#[test]
fn unassigning_what_was_never_assigned_or_assigning_it_again_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let paid = booking(conn, giro(conn), -9_000, None);
    let on = crate::taxes::On::Booking(paid);
    changes_nothing(conn, Action::UnassignTax, |c| {
        crate::taxes::unassign(c, on, t0())
    });
    let assignment = crate::taxes::Assignment {
        category: "arbeitsmittel".into(),
        share_percent: 100,
        refunded_cents: 0,
        labour_cents: None,
    };
    crate::taxes::assign(conn, on, &assignment, t0()).unwrap();
    changes_nothing(conn, Action::AssignTax, |c| {
        crate::taxes::assign(c, on, &assignment, t0())
    });
}

#[test]
fn changing_to_the_same_kind_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let bill = invoice(conn, 1, party(conn, "Probe Laden"), 1_250);
    changes_nothing(conn, Action::ChangeKind, |c| {
        crate::corrections::change_kind(c, bill, crate::kinds::Kind::Invoice, t0())
    });
    changes_nothing(conn, Action::ChangeKinds, |c| {
        crate::corrections::change_kinds(c, &[bill], crate::kinds::Kind::Invoice, t0())
    });
}

#[test]
fn choosing_the_same_category_again_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, giro(conn), -1_250, Some(shop));
    let chosen = category(conn, 9);
    for choice in [
        Choice::for_booking(Some(chosen)),
        Choice::for_booking(None),
        Choice::for_party(Some(chosen)),
    ] {
        parties::choose_category(conn, paid, choice, t0()).unwrap();
        changes_nothing(conn, Action::ChooseCategory, |c| {
            parties::choose_category(c, paid, choice, t0())
        });
    }
    changes_nothing(conn, Action::SetPartyCategory, |c| {
        overview::set_category(c, shop, Some(chosen), t0())
    });
}

#[test]
fn linking_a_document_already_linked_or_its_order_again_changes_nothing() {
    let (_dir, ready) = ready_archive();
    let conn = ready.connection();
    let shop = party(conn, "Probe Laden");
    let paid = booking(conn, giro(conn), -1_250, Some(shop));
    let bill = invoice(conn, 1, shop, 1_250);
    crate::links::answer(conn, bill, Some(paid), t0()).unwrap();
    changes_nothing(conn, Action::LinkToBooking, |c| {
        crate::links::answer(c, bill, Some(paid), t0())
    });
    conn.execute(
        "INSERT INTO orders (shop, order_number, found_at, document_id) VALUES ('Probe Laden', 'P-1', 'x', ?1)",
        [bill],
    )
    .unwrap();
    let order = conn.last_insert_rowid();
    changes_nothing(conn, Action::AssignOrderInvoice, |c| {
        crate::orders::assign(c, order, bill)
    });
}
