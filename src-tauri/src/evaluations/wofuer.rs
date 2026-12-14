//! "Wofür" of Auswertungen: the categories of the grid with what each was spent in the period, its share of all
//! spending and its change from the period before.

use super::steps::GridRow;
use super::{Part, Side};
use crate::shares::{self, BetterWhen, Change};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryShare {
    /// None is "Ohne Kategorie".
    pub id: Option<i64>,
    pub name: String,
    pub cents: i64,
    pub count: u32,
    pub before: i64,
    pub months: Vec<i64>,
    /// Of all spending of the period, none without spending.
    pub percent: Option<i64>,
    pub change: Option<Change>,
}

/// The rows of the grid in its order, each with its sum of the period; a category spent on in neither period is left
/// out.
pub fn of(grid: &[GridRow], categories: &[Part], spending: i64) -> Vec<CategoryShare> {
    grid.iter()
        .map(|row| {
            let sum = categories
                .iter()
                .find(|part| part.side == Side::Spending && part.id == row.id)
                .map(|part| part.sum)
                .unwrap_or_default();
            CategoryShare {
                id: row.id,
                name: row
                    .name
                    .clone()
                    .unwrap_or_else(|| "Ohne Kategorie".to_owned()),
                cents: sum.cents,
                count: sum.count,
                before: row.before,
                months: row.months.clone(),
                percent: shares::percent(sum.cents, spending),
                change: shares::change(sum.cents, row.before, BetterWhen::Down),
            }
        })
        .filter(|one| one.cents != 0 || one.before != 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evaluations::Sum;
    use crate::shares::ChangeTone;

    fn grid(id: Option<i64>, name: Option<&str>, before: i64) -> GridRow {
        GridRow {
            id,
            name: name.map(str::to_owned),
            months: vec![1, 2],
            before,
        }
    }

    fn part(id: Option<i64>, side: Side, cents: i64, count: u32) -> Part {
        Part {
            id,
            name: None,
            side,
            sum: Sum { cents, count },
        }
    }

    #[test]
    fn a_category_of_wofuer_has_its_sum_its_share_and_its_change() {
        let rows = of(
            &[
                grid(Some(1), Some("Lebensmittel"), 10_000),
                grid(Some(2), Some("Freizeit"), 0),
                grid(Some(3), Some("Urlaub"), 0),
                grid(None, None, 500),
            ],
            &[
                part(Some(1), Side::Income, 99, 1),
                part(Some(1), Side::Spending, 9_877, 12),
                part(Some(2), Side::Spending, 2_900, 3),
            ],
            20_000,
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].cents, 9_877);
        assert_eq!(rows[0].count, 12);
        assert_eq!(rows[0].percent, Some(49));
        let change = rows[0].change.clone().unwrap();
        assert_eq!(
            (change.text.as_str(), change.tone),
            ("-1,2 %", ChangeTone::Better)
        );
        assert_eq!(
            (rows[1].name.as_str(), rows[1].percent),
            ("Freizeit", Some(15)),
            "2 900 of 20 000 is 14,5 %, a half rounded up"
        );
        assert_eq!(rows[1].change, None);
        assert_eq!(
            (rows[2].name.as_str(), rows[2].cents),
            ("Ohne Kategorie", 0)
        );
        assert_eq!(rows[2].percent, Some(0));
    }
}
