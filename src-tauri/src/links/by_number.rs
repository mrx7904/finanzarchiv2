//! The first pass: numbers in a purpose. A booking pays the documents it names, when their amounts make its own.

use std::collections::BTreeMap;

use serde_json::json;

use super::open::Document;
use super::run::Run;
use super::{Link, RULE_NUMBER, alnum, parameters};

impl<'a> Run<'a> {
    /// The bookings in their order, each against the documents it names that no booking before it paid: an order's
    /// shipments are charged one by one, each naming the order.
    pub(super) fn link_by_number(&mut self) -> rusqlite::Result<()> {
        let named_by_booking = self.documents_named_by_bookings();
        let mut used: Vec<i64> = Vec::new();
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            let (id, cents, day) = (booking.id, booking.cents, booking.day);
            let Some(named) = named_by_booking.get(&id) else {
                continue;
            };
            let unpaid: Vec<&Document> = named
                .iter()
                .copied()
                .filter(|document| !self.is_linked(document))
                .collect();
            let Some(paid) = making_the_amount(&unpaid, cents) else {
                continue;
            };
            for document in paid {
                self.store(&Link {
                    document: document.id,
                    booking: id,
                    cents: document.cents,
                    rule: RULE_NUMBER,
                    inputs: json!({ "number": document.number, "cents": document.cents, "day": day.to_string() }),
                })?;
                self.settle(document.id)?;
            }
            used.push(id);
        }
        self.bookings.retain(|booking| !used.contains(&booking.id));
        Ok(())
    }

    /// Per booking the documents whose invoice or order number stands in its purpose and that have it in their
    /// days.
    fn documents_named_by_bookings(&self) -> BTreeMap<i64, Vec<&'a Document>> {
        let mut named: BTreeMap<i64, Vec<&'a Document>> = BTreeMap::new();
        for document in self.documents {
            let numbers = document.numbers(0);
            if numbers.is_empty() {
                continue;
            }
            for booking in &self.bookings {
                let purpose = alnum(&booking.purpose);
                if numbers
                    .iter()
                    .any(|number| purpose.contains(number.as_str()))
                    && document.has_in_its_days(booking)
                {
                    named.entry(booking.id).or_default().push(document);
                }
            }
        }
        named
    }
}

/// The documents among those a booking names whose amounts make its own: one invoice of an order with several, or
/// some of them. The fewest documents win, then the earliest, so the same archive gives the same links.
fn making_the_amount<'d>(named: &[&'d Document], cents: i64) -> Option<Vec<&'d Document>> {
    // More documents are matched only as all of them or as one: every choice of some of them is tried, and their
    // number doubles with each document.
    if named.len() > parameters::MAX_NAMED {
        let all: i64 = named.iter().map(|document| document.cents).sum();
        return if all == cents {
            Some(named.to_vec())
        } else {
            named
                .iter()
                .find(|document| document.cents == cents)
                .map(|document| vec![*document])
        };
    }
    let mut best: Option<Vec<usize>> = None;
    for chosen in 1_u32..(1_u32 << named.len()) {
        let picked: Vec<usize> = (0..named.len())
            .filter(|index| (chosen >> *index) & 1 == 1)
            .collect();
        let sum: i64 = picked.iter().map(|index| named[*index].cents).sum();
        if sum != cents {
            continue;
        }
        let better = match &best {
            Some(have) => (picked.len(), &picked) < (have.len(), have),
            None => true,
        };
        if better {
            best = Some(picked);
        }
    }
    best.map(|picked| picked.into_iter().map(|index| named[index]).collect())
}
