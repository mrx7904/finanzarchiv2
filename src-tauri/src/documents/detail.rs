//! What the detail of a document reads beside its values: its type and kind, the fields the checks agreed on, where a
//! value stands on its page, and the bookings that paid it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::checks;

pub struct TypeAndKind {
    /// The type of its file as stored.
    pub file_type: String,
    /// The code of its kind as stored.
    pub kind: String,
}

/// None for a document that is gone.
pub fn type_and_kind(conn: &Connection, document: i64) -> rusqlite::Result<Option<TypeAndKind>> {
    conn.query_row(
        "SELECT file_type, kind FROM documents WHERE id = ?1",
        [document],
        |row| {
            Ok(TypeAndKind {
                file_type: row.get(0)?,
                kind: row.get(1)?,
            })
        },
    )
    .optional()
}

/// The fields whose value the archive checked: two readers agreed on it, or the sum of the amounts went up.
pub fn checked_fields(conn: &Connection, document: i64) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT field FROM field_checks WHERE document_id = ?1 AND passed = 1 AND field IS NOT NULL AND check_id IN (?2, ?3)")?
        .query_map(params![document, checks::AGREE, checks::SUM], |row| row.get(0))?
        .collect()
}

/// Where a value stands, the first place the archive stored for it.
pub struct Placed {
    pub page: Option<i64>,
    /// None where the box or the size of its page was not stored.
    pub on_page: Option<OnPage>,
}

/// The box of a value on its page, in PDF points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnPage {
    /// left, bottom, right, top from the lower left corner.
    pub rect: [f64; 4],
    pub width: f64,
    pub height: f64,
}

/// None where no place of the value on a page was stored.
pub fn place_of(
    conn: &Connection,
    document: i64,
    field: &str,
    value: &str,
) -> rusqlite::Result<Option<Placed>> {
    conn.query_row(
        "SELECT fv.page, fv.left, fv.bottom, fv.right, fv.top, p.width, p.height FROM field_values fv
             LEFT JOIN pages p ON p.document_id = fv.document_id AND p.number = fv.page
             WHERE fv.document_id = ?1 AND fv.field = ?2 AND fv.value = ?3 AND fv.page IS NOT NULL
             ORDER BY fv.top IS NULL, fv.id LIMIT 1",
        params![document, field, value],
        |row| {
            let edges: [Option<f64>; 6] = [
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ];
            Ok(Placed {
                page: row.get(0)?,
                on_page: on_page(edges),
            })
        },
    )
    .optional()
}

/// left, bottom, right, top, width and height, each as stored.
fn on_page(edges: [Option<f64>; 6]) -> Option<OnPage> {
    match edges {
        [
            Some(left),
            Some(bottom),
            Some(right),
            Some(top),
            Some(width),
            Some(height),
        ] if width > 0.0 && height > 0.0 => Some(OnPage {
            rect: [left, bottom, right, top],
            width,
            height,
        }),
        _ => None,
    }
}

/// A booking that paid a document, with the amount it counts for it: in positive, out negative.
pub struct PaidWith {
    pub booking: i64,
    pub account: i64,
    pub account_name: String,
    /// ISO day.
    pub day: String,
    pub cents: i64,
}

/// By their day.
pub fn paid_with(conn: &Connection, document: i64) -> rusqlite::Result<Vec<PaidWith>> {
    conn.prepare(
        // A transfer to the person who paid the invoice shows the part it gives this invoice.
        // So does a settlement of a credit card the owner chose for an invoice: the invoice's own amount.
        "SELECT b.id, b.account_id, a.name, b.day,
                    iif(l.rule = 'reimbursement' OR (l.rule = 'link.owner:1' AND abs(l.cents) < abs(b.amount_cents)), l.cents, b.amount_cents) FROM links l
             JOIN bookings b ON b.id = l.booking_id JOIN accounts a ON a.id = b.account_id
             WHERE l.document_id = ?1 AND l.undone_at IS NULL ORDER BY b.day",
    )?
    .query_map([document], |row| {
        Ok(PaidWith {
            booking: row.get(0)?,
            account: row.get(1)?,
            account_name: row.get(2)?,
            day: row.get(3)?,
            cents: row.get(4)?,
        })
    })?
    .collect()
}

#[cfg(test)]
mod tests;
