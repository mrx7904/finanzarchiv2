//! The mark of a row of Dokumente, of an order and of an account: its tone and its word, in the vocabulary of rule 11
//! of knowledge/decision-views.md. The list, its filter "Zustand" and the export say the state of a document with it,
//! the menu of a document asks how an invoice was paid where its mark says it is not, and Konten says with it how an
//! account stands against its bank.

use std::collections::BTreeSet;

use serde::Serialize;
use specta::Type;

use crate::accounts::ListedAccount;
use crate::documents::DocumentState;
use crate::invoices::Payment;
use crate::orders::ListedOrder;
use crate::recurring::{Change, Recurring};

/// How a mark is coloured: green, amber, red or gray.
#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Ok,
    Warn,
    Danger,
    Neutral,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
pub struct Mark {
    pub tone: Tone,
    /// A word of rule 11, German.
    pub label: &'static str,
}

const fn mark(tone: Tone, label: &'static str) -> Mark {
    Mark { tone, label }
}

/// The state of a document alone: filed, waiting for the owner or set aside by the owner, else on its way.
pub fn of_state(state: DocumentState) -> Mark {
    match state {
        DocumentState::Filed => mark(Tone::Ok, "bestätigt"),
        DocumentState::Waiting | DocumentState::Held => mark(Tone::Warn, "prüfen"),
        DocumentState::Open => mark(Tone::Neutral, "läuft"),
    }
}

/// The payment of a filed invoice, else the state of the document.
pub fn of_document(state: DocumentState, payment: Option<&Payment>) -> Mark {
    payment
        .filter(|_| state == DocumentState::Filed)
        .and_then(of_payment)
        .unwrap_or_else(|| of_state(state))
}

/// None where no booking is to be expected.
fn of_payment(payment: &Payment) -> Option<Mark> {
    let tone = match payment {
        Payment::Open { .. } => Tone::Neutral,
        Payment::Overdue { .. } => Tone::Danger,
        _ => Tone::Ok,
    };
    payment.word().map(|word| mark(tone, word))
}

/// Whether the owner may say how a filed invoice not paid yet was paid: by another person, or over an account
/// without statements.
pub fn asks_how_paid(state: DocumentState, payment: Option<&Payment>) -> bool {
    state == DocumentState::Filed && payment.is_some_and(Payment::is_unpaid)
}

/// An account against its bank: "prüfen" where something does not match, "von Hand" where the owner keeps it, "ohne
/// Bank" without a balance the bank printed, else "stimmt".
pub fn of_account(account: &ListedAccount) -> Mark {
    if !account.findings.is_empty() {
        mark(Tone::Warn, "prüfen")
    } else if account.by_hand {
        mark(Tone::Neutral, "von Hand")
    } else if account.bank_balance.is_none() {
        mark(Tone::Neutral, "ohne Bank")
    } else {
        mark(Tone::Ok, "stimmt")
    }
}

/// A recurring payment: "beendet", "doppelt?" when a savings hint names one of its bookings among two running
/// payments of one kind (`doubled`), "gestiegen" when its amount rose, else "läuft".
pub fn of_recurring(payment: &Recurring, doubled: &BTreeSet<i64>) -> Mark {
    if payment.ended {
        mark(Tone::Neutral, "beendet")
    } else if payment
        .bookings
        .iter()
        .any(|booking| doubled.contains(booking))
    {
        mark(Tone::Danger, "doppelt?")
    } else if payment.change.is_some_and(Change::rose) {
        mark(Tone::Warn, "gestiegen")
    } else {
        mark(Tone::Neutral, "läuft")
    }
}

/// Complete with its invoice or when the owner said it needs none, else its invoice is missing.
pub fn of_order(order: &ListedOrder) -> Mark {
    if order.lacks_invoice() {
        mark(Tone::Danger, "fehlt")
    } else {
        mark(Tone::Ok, "vollständig")
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn the_state_of_a_document_is_said_in_the_words_of_rule_11() {
        assert_eq!(of_state(DocumentState::Filed), mark(Tone::Ok, "bestätigt"));
        assert_eq!(of_state(DocumentState::Waiting), mark(Tone::Warn, "prüfen"));
        assert_eq!(of_state(DocumentState::Held), mark(Tone::Warn, "prüfen"));
        assert_eq!(of_state(DocumentState::Open), mark(Tone::Neutral, "läuft"));
    }

    #[test]
    fn a_filed_invoice_is_marked_by_its_payment() {
        let day = Some(date(2026, 3, 10));
        let paid = Payment::Paid { day };
        let by_other = Payment::PaidBy {
            party: 1,
            name: "Erika Beispiel".into(),
            day,
            share: 25_000,
        };
        let outside = Payment::Outside { day };
        let credited = Payment::Credited { day };
        let open = Payment::Open {
            due: date(2026, 12, 4),
        };
        let overdue = Payment::Overdue {
            due: date(2026, 10, 31),
        };
        let paid_mark = mark(Tone::Ok, "bezahlt");
        assert_eq!(of_document(DocumentState::Filed, Some(&paid)), paid_mark);
        assert_eq!(
            of_document(DocumentState::Filed, Some(&by_other)),
            paid_mark
        );
        assert_eq!(of_document(DocumentState::Filed, Some(&outside)), paid_mark);
        assert_eq!(
            of_document(DocumentState::Filed, Some(&credited)),
            mark(Tone::Ok, "erstattet")
        );
        assert_eq!(
            of_document(DocumentState::Filed, Some(&open)),
            mark(Tone::Neutral, "offen")
        );
        assert_eq!(
            of_document(DocumentState::Filed, Some(&overdue)),
            mark(Tone::Danger, "überfällig")
        );
    }

    #[test]
    fn a_document_without_a_payment_to_show_is_marked_by_its_state() {
        let open = Payment::Open {
            due: date(2026, 12, 4),
        };
        assert_eq!(
            of_document(DocumentState::Waiting, Some(&open)),
            of_state(DocumentState::Waiting)
        );
        assert_eq!(
            of_document(DocumentState::Filed, Some(&Payment::NotExpected)),
            of_state(DocumentState::Filed)
        );
        assert_eq!(
            of_document(DocumentState::Filed, None),
            of_state(DocumentState::Filed)
        );
    }

    #[test]
    fn only_a_filed_invoice_not_paid_yet_asks_how_it_was_paid() {
        let open = Payment::Open {
            due: date(2026, 12, 4),
        };
        let overdue = Payment::Overdue {
            due: date(2026, 10, 31),
        };
        let paid = Payment::Paid {
            day: Some(date(2026, 3, 10)),
        };
        assert!(asks_how_paid(DocumentState::Filed, Some(&open)));
        assert!(asks_how_paid(DocumentState::Filed, Some(&overdue)));
        assert!(!asks_how_paid(DocumentState::Filed, Some(&paid)));
        assert!(!asks_how_paid(
            DocumentState::Filed,
            Some(&Payment::NotExpected)
        ));
        assert!(!asks_how_paid(DocumentState::Filed, None));
        assert!(!asks_how_paid(DocumentState::Waiting, Some(&open)));
    }

    #[test]
    fn an_account_agrees_with_its_bank_without_findings_and_with_a_balance_the_bank_printed() {
        use crate::accounts::Finding;
        use crate::money::Cents;
        let printed = Some(crate::accounts::Printed {
            day: date(2026, 3, 31),
            balance: Cents::new(100),
        });
        let account = |bank_balance, findings| ListedAccount {
            id: 1,
            name: "Girokonto".into(),
            iban: None,
            balance: Some(Cents::new(100)),
            bank_balance,
            findings,
            by_hand: false,
        };
        let differs = Finding::Differs {
            day: date(2026, 3, 1),
            bank: Cents::new(100),
            counted: Cents::new(0),
        };
        assert_eq!(
            of_account(&account(printed, Vec::new())),
            mark(Tone::Ok, "stimmt")
        );
        assert_eq!(
            of_account(&account(printed, vec![differs])),
            mark(Tone::Warn, "prüfen")
        );
        assert_eq!(
            of_account(&account(None, Vec::new())),
            mark(Tone::Neutral, "ohne Bank")
        );
        let kept = ListedAccount {
            by_hand: true,
            ..account(None, Vec::new())
        };
        assert_eq!(of_account(&kept), mark(Tone::Neutral, "von Hand"));
    }

    #[test]
    fn a_recurring_payment_says_beendet_doppelt_gestiegen_or_laeuft() {
        let day = date(2026, 3, 2);
        let payment = Recurring {
            party: 1,
            name: "Beispiel Musik".into(),
            incoming: false,
            rhythm: crate::recurring::Rhythm::Monthly,
            since: day,
            last: day,
            next: None,
            count: 3,
            cents: -1_099,
            per_year: -13_188,
            change: None,
            ended: false,
            bookings: vec![1, 2, 3],
            early: 0,
            late: 0,
            least: -1_099,
            most: -1_099,
        };
        let none = BTreeSet::new();
        let rose = Some(Change {
            day,
            more_cents: 200,
        });
        let fell = Some(Change {
            day,
            more_cents: -200,
        });
        let ended = Recurring {
            ended: true,
            ..payment.clone()
        };
        assert_eq!(of_recurring(&ended, &none), mark(Tone::Neutral, "beendet"));
        assert_eq!(
            of_recurring(&payment, &BTreeSet::from([2])),
            mark(Tone::Danger, "doppelt?")
        );
        let risen = Recurring {
            change: rose,
            ..payment.clone()
        };
        assert_eq!(of_recurring(&risen, &none), mark(Tone::Warn, "gestiegen"));
        let fallen = Recurring {
            change: fell,
            ..payment.clone()
        };
        assert_eq!(of_recurring(&fallen, &none), mark(Tone::Neutral, "läuft"));
        assert_eq!(of_recurring(&payment, &none), mark(Tone::Neutral, "läuft"));
    }

    fn order(invoice: Option<(i64, &str)>, no_invoice: bool) -> ListedOrder {
        ListedOrder {
            id: 1,
            shop: "Amazon".into(),
            number: "028-0000000-0000000".into(),
            day: None,
            total: None,
            invoice: invoice.map(|(document, name)| crate::orders::OrderInvoice {
                document,
                name: name.into(),
            }),
            no_invoice,
        }
    }

    #[test]
    fn an_order_lacks_its_invoice_until_one_is_linked_or_the_owner_needs_none() {
        assert!(order(None, false).lacks_invoice());
        assert!(!order(Some((4, "Rechnung")), false).lacks_invoice());
        assert!(!order(None, true).lacks_invoice());
    }

    #[test]
    fn an_order_is_complete_with_an_invoice_or_when_it_needs_none() {
        let complete = mark(Tone::Ok, "vollständig");
        assert_eq!(of_order(&order(Some((4, "Rechnung")), false)), complete);
        assert_eq!(of_order(&order(None, true)), complete);
        assert_eq!(of_order(&order(None, false)), mark(Tone::Danger, "fehlt"));
    }
}
