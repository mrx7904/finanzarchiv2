//! What the owner has, by what it is for: the current accounts, the savings, what is invested, and the sum of all.
//! Each account with its last known balance, so a pot is as old as its youngest day and says so.

use jiff::civil::Date;
use rusqlite::Connection;

use crate::accounts::kinds::Kind;
use crate::balances;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotKind {
    Giro,
    Cash,
    Card,
    Savings,
    /// Cooperative shares and depots.
    Invested,
    Other,
}

impl PotKind {
    /// In the order they are shown: what is at hand first.
    const ALL: [PotKind; 6] = [
        PotKind::Giro,
        PotKind::Cash,
        PotKind::Card,
        PotKind::Savings,
        PotKind::Invested,
        PotKind::Other,
    ];

    fn of(kind: Kind) -> PotKind {
        match kind {
            Kind::Giro => PotKind::Giro,
            Kind::Cash => PotKind::Cash,
            Kind::Card => PotKind::Card,
            Kind::Savings => PotKind::Savings,
            Kind::Shares | Kind::Depot => PotKind::Invested,
            Kind::Other => PotKind::Other,
        }
    }

    fn label(self, accounts: usize) -> &'static str {
        match (self, accounts) {
            (PotKind::Giro, 1) => "Girokonto",
            (PotKind::Giro, _) => "Girokonten",
            (PotKind::Cash, _) => "Bargeld",
            (PotKind::Card, 1) => "Kreditkarte",
            (PotKind::Card, _) => "Kreditkarten",
            (PotKind::Savings, _) => "Gespart",
            (PotKind::Invested, _) => "Angelegt",
            (PotKind::Other, _) => "Anderes",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pot {
    pub kind: PotKind,
    pub name: &'static str,
    pub cents: i64,
    /// The last day an account of it knows, never after today.
    pub known: Date,
}

/// The pots that hold an account with an opening, as of `today`.
pub fn pots(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Pot>> {
    let accounts: Vec<(i64, String)> = conn
        .prepare("SELECT id, kind FROM accounts ORDER BY id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut held = Vec::new();
    for (id, kind) in accounts {
        if let Some(last) = balances::on(&balances::of_account(conn, id)?, today) {
            // A kind this version does not know is another one.
            let kind = PotKind::of(Kind::parse(&kind).unwrap_or(Kind::Other));
            held.push((kind, last));
        }
    }
    Ok(PotKind::ALL
        .into_iter()
        .filter_map(|kind| {
            let of_kind: Vec<_> = held.iter().filter(|(of, _)| *of == kind).collect();
            Some(Pot {
                kind,
                name: kind.label(of_kind.len()),
                cents: of_kind.iter().map(|(_, day)| day.shown().value()).sum(),
                known: of_kind.iter().map(|(_, day)| day.day).max()?,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::hand::{HandKind, account, create_account};
    use crate::money::Cents;
    use crate::testing;

    #[test]
    fn the_pots_sum_the_accounts_by_what_they_are_for_and_name_their_last_day() {
        let (_dir, ready) = testing::ready_archive();
        let conn = ready.connection();
        let made = |name: &str, kind: HandKind, cents: i64, day: Date| {
            create_account(
                conn,
                &account(name, kind, Cents::new(cents), day),
                testing::t0(),
            )
            .unwrap()
        };
        made("Geldbörse", HandKind::Cash, 4_000, date(2026, 10, 1));
        let fund = made("Beispielfonds", HandKind::Depot, 120_000, date(2026, 9, 1));
        let shares = made("Anteile", HandKind::Depot, 50_000, date(2026, 10, 5));
        conn.execute(
            "UPDATE accounts SET kind = 'shares' WHERE id = ?1",
            [shares],
        )
        .unwrap();
        // Opened after the day asked for: not yet the owner's.
        made("Später", HandKind::Cash, 99_900, date(2026, 12, 1));
        let shown = pots(conn, date(2026, 10, 31)).unwrap();
        assert_eq!(
            shown
                .iter()
                .map(|pot| (pot.name, pot.cents, pot.known))
                .collect::<Vec<_>>(),
            [
                ("Bargeld", 4_000, date(2026, 10, 1)),
                ("Angelegt", 170_000, date(2026, 10, 5)),
            ]
        );
        assert!(fund != shares);
        assert_eq!(PotKind::Giro.label(1), "Girokonto");
        assert_eq!(PotKind::Giro.label(2), "Girokonten");
    }
}
