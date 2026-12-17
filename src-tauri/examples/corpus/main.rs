//! Writes the generated corpus: invoices, payslips and bank statements with invented senders,
//! numbers and IBANs, each beside a JSON file with the right values as printed.
//!
//!   cargo run --example corpus -- --seed 2026 --out ../fixtures/synthetic
//!   cargo run --example corpus -- --payslip-faults --out ../fixtures/payslip-faults
//!   cargo run --example corpus -- --chat --seed 2025 --out ../fixtures/chat
//!
//! The same seed gives the same bytes, so the corpus in the repository can be checked against a
//! fresh run. Nothing here is real: every name is made up and every IBAN has a valid check sum
//! only so that a reader treats it as an IBAN.

#![expect(
    clippy::print_stdout,
    reason = "an example speaks on the console, the app does not"
)]

mod chat;
mod invoices;
mod payslips;
mod pdf;
mod statements;

use std::fs;
use std::path::{Path, PathBuf};

use finanzarchiv2_lib::money::Cents;
use finanzarchiv2_lib::pdf::{self as engine_pdf, Pdfium};
use jiff::civil::Date;
use serde_json::Value;

const SENDERS: [&str; 10] = [
    "Beispiel Stadtwerke GmbH",
    "Muster Versicherung AG",
    "Fiktiv Telekom GmbH",
    "Erfunden Möbel KG",
    "Probe Handwerk GmbH",
    "Demo Online-Shop GmbH",
    "Testhaus Energie AG",
    "Platzhalter Verlag GmbH",
    "Modell Werkstatt e.K.",
    "Exempel Fitness GmbH",
];
const EMPLOYER: &str = "Beispiel Arbeitgeber GmbH";
const BANK: &str = "Musterbank";
const MONTHS: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];
const FOLDERS: [&str; 3] = ["rechnungen", "gehalt", "kontoauszuege"];
/// "DE00" as the check of an IBAN reads it: D is 13, E is 14, the check digits 00.
const DE_AS_DIGITS: &str = "131400";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|index| args.get(index + 1))
            .cloned()
    };
    let seed = value("--seed")
        .and_then(|seed| seed.parse().ok())
        .unwrap_or(2026);
    let out = PathBuf::from(value("--out").unwrap_or_else(|| "fixtures/synthetic".into()));
    if args.iter().any(|arg| arg == "--payslip-faults") {
        // A folder that is not there yet is nothing to empty.
        let _ = fs::remove_dir_all(out.join("gehalt"));
        payslips::write_payslip_faults(&mut Rng(seed.max(1)), &Writer { root: out.clone() });
        println!(
            "Gehaltsabrechnungen der Fehlerbilder von #85 geschrieben nach {}",
            out.display()
        );
        return;
    }
    if args.iter().any(|arg| arg == "--chat") {
        let out = value("--out").map_or_else(|| PathBuf::from("fixtures/chat"), PathBuf::from);
        chat::generate(seed, &out);
        println!(
            "Korpus des Chats mit Startwert {seed} für den {} geschrieben nach {}",
            chat::CHAT_DAY,
            out.display()
        );
        return;
    }
    generate(seed, &out, engine());
    println!(
        "Korpus mit Startwert {seed} geschrieben nach {}",
        out.display()
    );
}

/// Writes the whole corpus for a seed into `root`, which it empties first.
fn generate(seed: u64, root: &Path, pdfium: &Pdfium) {
    for folder in FOLDERS {
        // A folder that is not there yet is nothing to empty.
        let _ = fs::remove_dir_all(root.join(folder));
    }
    let writer = Writer {
        root: root.to_path_buf(),
    };
    let mut rng = Rng(seed.max(1));
    invoices::write_invoices(&mut rng, pdfium, &writer);
    payslips::write_payslips(&mut rng, &writer);
    statements::write_statements(&mut rng, &writer);
}

fn engine() -> &'static Pdfium {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdfium");
    engine_pdf::init(&[engine_pdf::platform_folder(&root)])
        .unwrap_or_else(|_| panic!("PDFium is missing, run `node scripts/fetch-pdfium.mjs`"))
}

/// xorshift64, so a seed fixes every value.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn cents(&mut self, from: i64, to: i64) -> i64 {
        from + i64::try_from(self.below(u64::try_from(to - from).unwrap_or(1))).unwrap_or(0)
    }
}

struct Writer {
    root: PathBuf,
}

impl Writer {
    /// The PDF and its truth beside it, under `folder` of the corpus.
    fn write(&self, folder: &str, name: &str, pdf: &[u8], truth: Value) {
        let dir = self.root.join(folder);
        fs::create_dir_all(&dir)
            .unwrap_or_else(|_| panic!("{} could not be created", dir.display()));
        fs::write(dir.join(format!("{name}.pdf")), pdf)
            .unwrap_or_else(|_| panic!("{name}.pdf could not be written"));
        let json = serde_json::to_string_pretty(&truth).unwrap_or_default();
        fs::write(dir.join(format!("{name}.json")), format!("{json}\n"))
            .unwrap_or_else(|_| panic!("{name}.json could not be written"));
    }
}

/// "1.234,56" as a German document prints it.
fn printed(cents: i64) -> String {
    Cents::new(cents)
        .to_string()
        .trim_end_matches(" €")
        .to_owned()
}

/// "31.01.2026" as a German document prints a day.
fn printed_day(value: Date) -> String {
    value.strftime("%d.%m.%Y").to_string()
}

/// A German IBAN with a valid check sum around an invented bank code and account.
fn iban(rng: &mut Rng) -> String {
    let bban = format!(
        "{:08}{:010}",
        10_000_000 + rng.below(89_999_999),
        rng.below(9_999_999_999)
    );
    let digits = format!("{bban}{DE_AS_DIGITS}");
    let remainder = digits.bytes().fold(0_u64, |rest, digit| {
        (rest * 10 + u64::from(digit - b'0')) % 97
    });
    let check = 98 - remainder;
    let raw = format!("DE{check:02}{bban}");
    raw.as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut found = Vec::new();
        for folder in ["rechnungen", "gehalt", "kontoauszuege"] {
            let mut names: Vec<_> = fs::read_dir(dir.join(folder))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            names.sort();
            for path in names {
                found.push((
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    fs::read(&path).unwrap(),
                ));
            }
        }
        found
    }

    #[test]
    fn the_same_seed_gives_the_same_files() {
        let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        generate(2026, first.path(), engine());
        generate(2026, second.path(), engine());
        let (a, b) = (files(first.path()), files(second.path()));
        assert_eq!(a.len(), 2 * (30 + 12 + 6));
        assert!(a == b, "two runs with one seed differ");
        let other = tempfile::tempdir().unwrap();
        generate(7, other.path(), engine());
        assert!(
            files(other.path()) != a,
            "another seed gives the same corpus"
        );
    }

    #[test]
    fn the_amounts_add_up() {
        let dir = tempfile::tempdir().unwrap();
        generate(2026, dir.path(), engine());
        for (name, bytes) in files(dir.path())
            .into_iter()
            .filter(|(name, _)| name.ends_with(".json"))
        {
            let truth: Value = serde_json::from_slice(&bytes).unwrap();
            let cents = &truth["cents"];
            match truth["kind"].as_str().unwrap() {
                "invoice" => assert_eq!(
                    cents["net"].as_i64().unwrap() + cents["vat"].as_i64().unwrap(),
                    cents["gross"].as_i64().unwrap(),
                    "{name}"
                ),
                "statement" => {
                    let sum: i64 = truth["bookings"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|b| b["cents"].as_i64().unwrap())
                        .sum();
                    assert_eq!(
                        cents["opening"].as_i64().unwrap() + sum,
                        cents["closing"].as_i64().unwrap(),
                        "{name}"
                    );
                }
                _ => assert!(
                    cents["netto"].as_i64().unwrap() < cents["brutto"].as_i64().unwrap(),
                    "{name}"
                ),
            }
        }
    }

    #[test]
    fn a_statement_in_the_unknown_layout_prints_the_period_of_its_truth() {
        let dir = tempfile::tempdir().unwrap();
        generate(2026, dir.path(), engine());
        let mut unknown = 0;
        for (name, bytes) in files(dir.path())
            .into_iter()
            .filter(|(name, _)| name.starts_with("kontoauszug") && name.ends_with(".json"))
        {
            let truth: Value = serde_json::from_slice(&bytes).unwrap();
            if !truth["layout"].is_null() {
                continue;
            }
            unknown += 1;
            let fields = &truth["fields"];
            let period = format!(
                "Zeitraum {} bis {}",
                fields["period_from"].as_str().unwrap(),
                fields["period_to"].as_str().unwrap()
            );
            let pdf = fs::read(
                dir.path()
                    .join("kontoauszuege")
                    .join(name.replace(".json", ".pdf")),
            )
            .unwrap();
            assert!(
                pdf.windows(period.len())
                    .any(|window| window == period.as_bytes()),
                "{name} does not print {period}"
            );
        }
        assert_eq!(unknown, 3);
    }

    #[test]
    fn every_iban_has_a_valid_check_sum() {
        let mut rng = Rng(99);
        for _ in 0..50 {
            let value = iban(&mut rng).replace(' ', "");
            let moved = format!("{}{}", &value[4..], &value[..4]);
            let digits: String = moved
                .chars()
                .map(|c| {
                    if c.is_ascii_digit() {
                        c.to_string()
                    } else {
                        (u32::from(c) - 55).to_string()
                    }
                })
                .collect();
            let remainder = digits.bytes().fold(0_u64, |rest, digit| {
                (rest * 10 + u64::from(digit - b'0')) % 97
            });
            assert_eq!(remainder, 1, "{value}");
        }
    }
}
