//! The kind of an account and the statements it expects. An account of cooperative shares or a depot
//! gets no monthly statement, so a month or a gap is called missing only where the account's rhythm expects one. The
//! kinds, the rhythms, their German words and the default of each kind stand here and nowhere else.

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;

/// Sent to the window and back as its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase", rename = "AccountKind")]
pub enum Kind {
    Giro,
    Savings,
    Card,
    Shares,
    Depot,
    Cash,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Giro,
        Kind::Savings,
        Kind::Card,
        Kind::Shares,
        Kind::Depot,
        Kind::Cash,
        Kind::Other,
    ];

    /// As `accounts.kind` holds it.
    pub fn code(self) -> &'static str {
        match self {
            Kind::Giro => "giro",
            Kind::Savings => "savings",
            Kind::Card => "card",
            Kind::Shares => "shares",
            Kind::Depot => "depot",
            Kind::Cash => "cash",
            Kind::Other => "other",
        }
    }

    pub fn parse(code: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.code() == code)
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Giro => "Girokonto",
            Kind::Savings => "Tagesgeld oder Sparkonto",
            Kind::Card => "Kreditkarte",
            Kind::Shares => "Geschäftsanteile",
            Kind::Depot => "Depot",
            Kind::Cash => "Bargeld",
            Kind::Other => "Anderes",
        }
    }

    /// What statements an account of this kind expects until the owner says otherwise.
    pub fn default_expects(self) -> Expects {
        match self {
            Kind::Shares | Kind::Depot | Kind::Cash => Expects::None,
            Kind::Giro | Kind::Savings | Kind::Card | Kind::Other => Expects::AsStatements,
        }
    }
}

/// Sent to the window and back as its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase", rename = "AccountExpects")]
pub enum Expects {
    /// As most of its statements show: one month or a quarter.
    #[serde(rename = "statements")]
    AsStatements,
    Monthly,
    Quarterly,
    Yearly,
    None,
}

impl Expects {
    pub const ALL: [Expects; 5] = [
        Expects::AsStatements,
        Expects::Monthly,
        Expects::Quarterly,
        Expects::Yearly,
        Expects::None,
    ];

    /// As `accounts.expects` holds it.
    pub fn code(self) -> &'static str {
        match self {
            Expects::AsStatements => "statements",
            Expects::Monthly => "monthly",
            Expects::Quarterly => "quarterly",
            Expects::Yearly => "yearly",
            Expects::None => "none",
        }
    }

    pub fn parse(code: &str) -> Option<Expects> {
        Expects::ALL.into_iter().find(|one| one.code() == code)
    }

    pub fn label(self) -> &'static str {
        match self {
            Expects::AsStatements => "wie die Auszüge",
            Expects::Monthly => "monatlich",
            Expects::Quarterly => "vierteljährlich",
            Expects::Yearly => "jährlich",
            Expects::None => "keine",
        }
    }

    /// How many months lie between two statements, where the owner fixed it.
    pub fn months(self) -> Option<u8> {
        match self {
            Expects::Monthly => Some(1),
            Expects::Quarterly => Some(3),
            Expects::Yearly => Some(12),
            Expects::AsStatements | Expects::None => None,
        }
    }

    /// Whether a later start of the next statement is a gap: never without expected statements, with yearly ones
    /// only when more than a year lies between the two, otherwise always. Another balance on the same day is told by
    /// the caller, it is no matter of the rhythm.
    pub fn expects_between(self, after: Date, until: Date) -> bool {
        match self {
            Expects::None => false,
            Expects::Yearly => after
                .checked_add(jiff::Span::new().years(1))
                .is_ok_and(|year_on| until > year_on),
            Expects::AsStatements | Expects::Monthly | Expects::Quarterly => true,
        }
    }
}

/// The kind of an account and the statements it expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountKind {
    pub kind: Kind,
    pub expects: Expects,
}

/// An account the archive does not know, or a code a later version wrote, reads as the default of a new account.
pub fn of(conn: &Connection, account: i64) -> rusqlite::Result<AccountKind> {
    let found: Option<(String, String)> = conn
        .query_row(
            "SELECT kind, expects FROM accounts WHERE id = ?1",
            [account],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(found.map_or(
        AccountKind {
            kind: Kind::Giro,
            expects: Expects::AsStatements,
        },
        |(kind, expects)| {
            let kind = Kind::parse(&kind).unwrap_or(Kind::Giro);
            AccountKind {
                kind,
                expects: Expects::parse(&expects).unwrap_or(kind.default_expects()),
            }
        },
    ))
}

/// Returns whether the account exists. An account by hand never expects a statement, whatever its kind: it keeps
/// the expectation it has, and `expects` is set only for an account with statements.
pub fn set(
    conn: &Connection,
    account: i64,
    kind: Kind,
    expects: Expects,
) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE accounts SET kind = ?2, expects = CASE WHEN by_hand = 1 THEN expects ELSE ?3 END WHERE id = ?1",
        params![account, kind.code(), expects.code()],
    )? == 1)
}
