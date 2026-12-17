//! The payslips of the corpus, and apart from it the payslips that carry the faults supposed in the reader.

use serde_json::{Value, json};

use crate::pdf::{Text, bytes, pages_pdf, text};
use crate::{EMPLOYER, MONTHS, Rng, Writer, printed};

/// A deduction as the payslip prints it, with the key of its truth.
type Deduction = (&'static str, i64, &'static str);

/// What the employer deducts from a gross, and the Netto left.
pub struct Deductions {
    rows: [Deduction; 6],
    pub net: i64,
}

/// One month of the payslips with faults: the gross with its payment once a year, and what is deducted.
struct Slip {
    month: usize,
    label: &'static str,
    base: i64,
    once: i64,
    gross: i64,
    deductions: Deductions,
}

pub fn write_payslips(rng: &mut Rng, writer: &Writer) {
    let base = rng.cents(320_000, 520_000);
    for month in 1..=12_usize {
        let gross = base + if month == 11 { base / 2 } else { 0 };
        let deductions = deductions_of(gross, rng);
        write_payslip(writer, Month { year: 2026, month }, gross, &deductions);
    }
}

/// A month of a year, 1 for January.
#[derive(Clone, Copy)]
pub struct Month {
    pub year: i16,
    pub month: usize,
}

/// The payslip of `gross` in `of`, in the layout the code reads whole, with its truth.
pub fn write_payslip(writer: &Writer, of: Month, gross: i64, deductions: &Deductions) {
    let Month { year, month } = of;
    let label = MONTHS[month - 1];
    let mut texts = payslip_head(format!("Verdienstabrechnung {label} {year}"));
    let [wage_tax, church, health, pension, unemployment, care] = deductions.rows;
    rows_at(
        &mut texts,
        &[
            ("Gesamtbrutto", gross),
            (wage_tax.0, wage_tax.1),
            ("Solidaritätszuschlag", 0),
            (church.0, church.1),
            (health.0, health.1),
            (pension.0, pension.1),
            (unemployment.0, unemployment.1),
            (care.0, care.1),
            ("Auszahlungsbetrag", deductions.net),
        ],
        680,
    );
    let truth = payslip_truth(&format!("{label} {year}"), gross, deductions);
    writer.write(
        "gehalt",
        &format!("gehalt-{year}-{month:02}"),
        &bytes(pages_pdf(&[texts])),
        truth,
    );
}

/// The payslips of the faults supposed in the reader, each layout in two months but the payment once a year, which
/// stands in December alone: a table with the rate, the month and the sum of the year in one line; the label and its
/// amount in two lines; a deduction after the Netto, so the amount paid out differs from it; a corrected payslip of a
/// month that has one. Written apart from the corpus (`--payslip-faults`), so its measurements stay as they are.
pub fn write_payslip_faults(rng: &mut Rng, writer: &Writer) {
    let base = rng.cents(320_000, 520_000);
    for month in 1..=12_usize {
        let label = MONTHS[month - 1];
        let once = if month == 12 { base / 2 } else { 0 };
        let gross = base + once;
        let deductions = deductions_of(gross, rng);
        let slip = Slip {
            month,
            label,
            base,
            once,
            gross,
            deductions,
        };
        let mut truth = payslip_truth(&format!("{label} 2026"), gross, &slip.deductions);
        let (layout, texts) = match month {
            1 | 2 => ("tabelle", table_layout(&slip)),
            3 | 4 => ("zwei-zeilen", two_lines_layout(&slip)),
            5 | 6 => (
                "abzug-nach-netto",
                deduction_after_net_layout(&slip, &mut truth),
            ),
            7 | 8 => ("korrektur", correction_layout(&slip, &mut truth)),
            12 => ("einmalzahlung", once_a_year_layout(&slip, &mut truth)),
            _ => continue,
        };
        truth["layout"] = json!(layout);
        writer.write(
            "gehalt",
            &format!("gehalt-{layout}-2026-{month:02}"),
            &bytes(pages_pdf(&[texts])),
            truth,
        );
    }
}

/// The deductions of a gross. Draws the rate of the wage tax from the seed.
pub fn deductions_of(gross: i64, rng: &mut Rng) -> Deductions {
    let share = |tenths: i64| (gross * tenths + 500) / 1000;
    let wage_tax = (gross * i64::try_from(120 + rng.below(40)).unwrap_or(140) + 500) / 1000;
    let church = (wage_tax * 8 + 50) / 100;
    let rows = [
        ("Lohnsteuer", wage_tax, "lohnsteuer"),
        ("Kirchensteuer", church, "kirchensteuer"),
        ("Krankenversicherung", share(87), "krankenversicherung"),
        ("Rentenversicherung", share(93), "rentenversicherung"),
        (
            "Arbeitslosenversicherung",
            share(13),
            "arbeitslosenversicherung",
        ),
        ("Pflegeversicherung", share(18), "pflegeversicherung"),
    ];
    let net = gross - rows.iter().map(|(_, cents, _)| cents).sum::<i64>();
    Deductions { rows, net }
}

/// The truth of a payslip of `period`, such as "März 2026".
fn payslip_truth(period: &str, gross: i64, deductions: &Deductions) -> Value {
    let mut fields = json!({ "employer": EMPLOYER, "period": period, "brutto": printed(gross), "netto": printed(deductions.net) });
    for (_, cents, key) in &deductions.rows {
        fields[*key] = json!(printed(*cents));
    }
    json!({ "kind": "payslip", "text_layer": true, "fields": fields, "cents": { "brutto": gross, "netto": deductions.net } })
}

fn payslip_head(title: String) -> Vec<Text> {
    vec![
        text(60, 780, 14, EMPLOYER),
        text(60, 740, 12, title),
        text(60, 722, 9, "Personalnummer 00042, Steuerklasse 1"),
    ]
}

/// Each row a line from `top` down, its name at the left and its amount at the right.
fn rows_at(texts: &mut Vec<Text>, rows: &[(&str, i64)], top: i64) {
    for (index, (name, cents)) in rows.iter().enumerate() {
        let y = top - 20 * i64::try_from(index).unwrap_or(0);
        texts.push(text(60, y, 10, *name));
        texts.push(text(420, y, 10, printed(*cents)));
    }
}

fn rows_with(slip: &Slip, last: &[(&'static str, i64)]) -> Vec<(&'static str, i64)> {
    std::iter::once(("Gesamtbrutto", slip.gross))
        .chain(
            slip.deductions
                .rows
                .iter()
                .map(|(name, cents, _)| (*name, *cents)),
        )
        .chain(last.iter().copied())
        .collect()
}

/// A table: the rate, the month and the sum of the year in one line.
fn table_layout(slip: &Slip) -> Vec<Text> {
    let factor = i64::try_from(slip.month).unwrap_or(1);
    let rows = &slip.deductions.rows;
    let mut texts = payslip_head(format!("Entgeltabrechnung {} 2026", slip.label));
    for (index, (name, rate, cents)) in [
        ("Gesamtbrutto", "", slip.gross),
        ("Lohnsteuer", "", rows[0].1),
        ("Kirchensteuer", "8,00 %", rows[1].1),
        ("Krankenversicherung", "8,70 %", rows[2].1),
        ("Rentenversicherung", "9,30 %", rows[3].1),
        ("Arbeitslosenversicherung", "1,30 %", rows[4].1),
        ("Pflegeversicherung", "1,80 %", rows[5].1),
        ("Auszahlungsbetrag", "", slip.deductions.net),
    ]
    .iter()
    .enumerate()
    {
        let y = 680 - 20 * i64::try_from(index).unwrap_or(0);
        texts.push(text(60, y, 10, *name));
        texts.push(text(250, y, 10, *rate));
        texts.push(text(340, y, 10, printed(*cents)));
        texts.push(text(450, y, 10, printed(cents * factor)));
    }
    texts.insert(3, text(250, 700, 9, "Satz          Monat          Jahr"));
    texts
}

/// The label in one line, its amount in the line under it.
fn two_lines_layout(slip: &Slip) -> Vec<Text> {
    let mut texts = payslip_head(format!("Verdienstabrechnung {} 2026", slip.label));
    for (index, (name, cents)) in rows_with(slip, &[("Auszahlungsbetrag", slip.deductions.net)])
        .iter()
        .enumerate()
    {
        let y = 690 - 30 * i64::try_from(index).unwrap_or(0);
        texts.push(text(60, y, 10, *name));
        texts.push(text(60, y - 12, 10, printed(*cents)));
    }
    texts
}

/// A saving deducted after the Netto: what is paid out is less than the Netto.
fn deduction_after_net_layout(slip: &Slip, truth: &mut Value) -> Vec<Text> {
    const SAVING: i64 = 4_000;
    let net = slip.deductions.net;
    let mut texts = payslip_head(format!("Verdienstabrechnung {} 2026", slip.label));
    let rows = rows_with(
        slip,
        &[
            ("Nettoverdienst", net),
            ("Vermögenswirksame Sparleistung", -SAVING),
            ("Auszahlungsbetrag", net - SAVING),
        ],
    );
    rows_at(&mut texts, &rows, 680);
    truth["fields"]["auszahlung"] = json!(printed(net - SAVING));
    texts
}

/// The first payslip of July and its correction, both of July.
fn correction_layout(slip: &Slip, truth: &mut Value) -> Vec<Text> {
    let corrected = slip.month == 8;
    let title = if corrected {
        "Korrekturabrechnung Juli 2026".to_owned()
    } else {
        "Verdienstabrechnung Juli 2026".to_owned()
    };
    truth["fields"]["period"] = json!("Juli 2026");
    truth["corrected"] = json!(corrected);
    let mut texts = payslip_head(title);
    let rows = rows_with(slip, &[("Auszahlungsbetrag", slip.deductions.net)]);
    rows_at(&mut texts, &rows, 680);
    texts
}

/// A payment once a year in December, in the gross of its month.
fn once_a_year_layout(slip: &Slip, truth: &mut Value) -> Vec<Text> {
    let mut texts = payslip_head(format!("Verdienstabrechnung {} 2026", slip.label));
    let rows: Vec<(&str, i64)> = [
        ("Gehalt", slip.base),
        ("Weihnachtsgeld (Einmalzahlung)", slip.once),
        ("Gesamtbrutto", slip.gross),
    ]
    .into_iter()
    .chain(
        slip.deductions
            .rows
            .iter()
            .map(|(name, cents, _)| (*name, *cents)),
    )
    .chain(std::iter::once(("Auszahlungsbetrag", slip.deductions.net)))
    .collect();
    rows_at(&mut texts, &rows, 680);
    truth["fields"]["einmalzahlung"] = json!(printed(slip.once));
    texts
}
