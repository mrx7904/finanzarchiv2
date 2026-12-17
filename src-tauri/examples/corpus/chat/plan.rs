//! What the chat corpus holds, drawn from the seed before anything is written: the bookings of both accounts, the
//! payslips and the invoices.

use jiff::civil::{Date, date};

use super::payees::{
    BANK, CLOTHES, EMPLOYER, INSURANCE, ONCE, Once, PAYEES, Payee, REFUND_MONTH, Rhythm,
    SALARY_DAY, SWEEP, TELECOM,
};
use super::{FIRST, LAST, Month, Own};
use crate::invoices::Invoice;
use crate::payslips::{Deductions, deductions_of};
use crate::statements::Booking;
use crate::{MONTHS, Rng, iban};

/// The money moved by standing order from the Girokonto to the Tagesgeld each month, and once back.
const SAVINGS_RATE: i64 = 20_000;
const MOVED_BACK: (Month, i8, i64) = ((2024, 8), 12, 100_000);
const PAYMENT_DAYS: i64 = 14;

/// A booking and the account it stands on.
pub struct Planned {
    pub own: Own,
    pub booking: Booking,
}

pub struct Payslip {
    pub month: Month,
    pub gross: i64,
    pub deductions: Deductions,
}

pub struct Plan {
    /// The IBAN of the Girokonto, then of the Tagesgeld.
    pub ibans: [String; 2],
    pub openings: [i64; 2],
    pub bookings: Vec<Planned>,
    pub payslips: Vec<Payslip>,
    pub invoices: Vec<Invoice>,
}

/// The whole corpus of a seed, the same for the same seed.
pub fn plan(seed: u64) -> Plan {
    let mut rng = Rng(seed.max(1));
    let ibans = [iban(&mut rng), iban(&mut rng)];
    let openings = [rng.cents(150_000, 250_000), rng.cents(500_000, 700_000)];
    let mut bookings = Vec::new();
    let payslips = salaries(&mut rng, &mut bookings);
    for month in months() {
        for payee in PAYEES {
            by_rhythm(&mut rng, payee, month, &mut bookings);
        }
        moves(&ibans, month, &mut bookings);
        interest(&mut rng, month, &mut bookings);
    }
    refund(&mut bookings);
    let invoices = invoices(&mut rng, &mut bookings);
    Plan {
        ibans,
        openings,
        bookings,
        payslips,
        invoices,
    }
}

/// Every month from the first statement to the last.
pub fn months() -> impl Iterator<Item = Month> {
    let (from, to) = (index(FIRST), index(LAST));
    (from..=to).map(|at| (at.div_euclid(12) as i16, (at.rem_euclid(12) + 1) as i8))
}

fn index((year, month): Month) -> i32 {
    i32::from(year) * 12 + i32::from(month) - 1
}

fn day((year, month): Month, at: i8) -> Date {
    date(year, month, at)
}

impl Own {
    /// `booking` on this account.
    fn holds(self, booking: Booking) -> Planned {
        Planned { own: self, booking }
    }
}

/// Money out, with a purpose that follows from the day and the amount until one is given.
fn paid(on: Date, party: &'static str, cents: i64, kind: &'static str) -> Booking {
    Booking {
        on,
        party,
        amount: -cents,
        kind,
        purpose: format!("Vorgang {}{:06}", on.strftime("%y%m%d"), cents % 1_000_000),
    }
}

fn received(on: Date, party: &'static str, cents: i64, kind: &'static str) -> Booking {
    Booking {
        amount: cents,
        ..paid(on, party, cents, kind)
    }
}

fn with_purpose(mut planned: Planned, purpose: String) -> Planned {
    planned.booking.purpose = purpose;
    planned
}

/// A payslip for each month, a raise each January and the Weihnachtsgeld in November, and the Netto transferred on
/// the salary day.
fn salaries(rng: &mut Rng, bookings: &mut Vec<Planned>) -> Vec<Payslip> {
    let mut base = rng.cents(410_000, 440_000);
    let mut payslips = Vec::new();
    for month in months() {
        if month.1 == 1 && month != FIRST {
            base += base * 3 / 100;
        }
        let gross = base + if month.1 == 11 { base / 2 } else { 0 };
        let deductions = deductions_of(gross, rng);
        let label = format!("Lohn {} {}", MONTHS[month.1 as usize - 1], month.0);
        bookings.push(with_purpose(
            Own::Giro.holds(received(
                day(month, SALARY_DAY),
                EMPLOYER,
                deductions.net,
                "Lohn/Gehalt",
            )),
            label,
        ));
        payslips.push(Payslip {
            month,
            gross,
            deductions,
        });
    }
    payslips
}

fn by_rhythm(rng: &mut Rng, payee: &Payee, month: Month, bookings: &mut Vec<Planned>) {
    match payee.rhythm {
        Rhythm::Monthly {
            day: at,
            cents,
            raised,
        } => {
            let raise = raised.filter(|(from, _)| index(month) >= index(*from));
            let cents = cents + raise.map_or(0, |(_, by)| by);
            bookings.push(Own::Giro.holds(paid(day(month, at), payee.name, cents, payee.kind)));
        }
        Rhythm::Yearly {
            month: of,
            day: at,
            cents,
        } if of == month.1 => {
            bookings.push(Own::Giro.holds(paid(day(month, at), payee.name, cents, payee.kind)));
        }
        Rhythm::Yearly { .. } => {}
        Rhythm::Drawn {
            times,
            cents,
            except,
        } => {
            let count = times.0 + rng.below(times.1 - times.0 + 1);
            for _ in 0..count {
                let at = i8::try_from(1 + rng.below(27)).unwrap_or(1);
                let drawn = rng.cents(cents.0, cents.1);
                // The draws are made in every month, so a month left out changes no other month.
                if !except.contains(&month) {
                    bookings.push(Own::Giro.holds(paid(
                        day(month, at),
                        payee.name,
                        drawn,
                        payee.kind,
                    )));
                }
            }
        }
    }
}

/// The standing order to the Tagesgeld on the 2nd, each half naming the IBAN of the other account, and once money
/// moved back.
fn moves(ibans: &[String; 2], month: Month, bookings: &mut Vec<Planned>) {
    let [giro, savings] = ibans;
    let pair = |from: Own, to: Own, on: Date, cents: i64| {
        let (from_iban, to_iban) = if from == Own::Giro {
            (savings, giro)
        } else {
            (giro, savings)
        };
        [
            with_purpose(
                from.holds(paid(on, to.party(), cents, "Dauerauftragsbelast")),
                format!("Sparrate IBAN {from_iban}"),
            ),
            with_purpose(
                to.holds(received(on, from.party(), cents, "Gutschrift")),
                format!("Sparrate IBAN {to_iban}"),
            ),
        ]
    };
    bookings.extend(pair(Own::Giro, Own::Savings, day(month, 2), SAVINGS_RATE));
    let (back, at, cents) = MOVED_BACK;
    if back == month {
        bookings.extend(pair(Own::Savings, Own::Giro, day(month, at), cents));
    }
}

/// The interest of the Tagesgeld at the end of each quarter.
fn interest(rng: &mut Rng, month: Month, bookings: &mut Vec<Planned>) {
    if month.1 % 3 != 0 {
        return;
    }
    let on = day(month, 1).last_of_month();
    let cents = rng.cents(1_500, 6_000);
    bookings.push(with_purpose(
        Own::Savings.holds(received(on, BANK, cents, "Abschluss")),
        format!("Zinsen {}. Quartal {}", month.1 / 3, month.0),
    ));
}

/// A coat bought in the month before the refund month and given back in it, beside a smaller purchase, so the clothes
/// of that month are a refund.
fn refund(bookings: &mut Vec<Planned>) {
    let kind = "Kartenzahlung girocard";
    bookings.extend([
        Own::Giro.holds(paid(day((2024, 2), 17), CLOTHES, 14_900, kind)),
        Own::Giro.holds(received(
            day(REFUND_MONTH, 8),
            CLOTHES,
            14_900,
            "Gutschrift",
        )),
        Own::Giro.holds(paid(day(REFUND_MONTH, 21), CLOTHES, 3_995, kind)),
    ]);
}

/// The invoices: of the insurance and the chimney sweep each year, of the telephone each month since 2024, and of the
/// payments once. A paid invoice gives its number to the purpose of the booking that pays it.
fn invoices(rng: &mut Rng, bookings: &mut Vec<Planned>) -> Vec<Invoice> {
    let mut accounts: Vec<(&'static str, String)> = Vec::new();
    let mut made = Vec::new();
    let mut invoice = |rng: &mut Rng, name: &'static str, issued: Date, due: Date, gross: i64| {
        let account = match accounts.iter().find(|(known, _)| *known == name) {
            Some((_, account)) => account.clone(),
            None => {
                let account = iban(rng);
                accounts.push((name, account.clone()));
                account
            }
        };
        let net = net_of(gross);
        Invoice {
            sender: name,
            number: format!("RE-{}-{:05}", issued.year(), 10_000 + rng.below(90_000)),
            issued,
            due,
            account,
            rate: 19,
            net,
            vat: gross - net,
            gross,
        }
    };
    for (name, months, at, cents) in by_rhythm_invoiced() {
        for month in months {
            let issued = day(month, at);
            let due = plus_days(issued, PAYMENT_DAYS);
            let made_one = invoice(rng, name, issued, due, cents);
            name_on_payment(bookings, &made_one, month);
            made.push(made_one);
        }
    }
    for once in ONCE {
        made.extend(once_invoiced(rng, once, bookings, &mut invoice));
    }
    made
}

/// A payment once, and its invoice where it has one.
fn once_invoiced(
    rng: &mut Rng,
    once: &Once,
    bookings: &mut Vec<Planned>,
    invoice: &mut impl FnMut(&mut Rng, &'static str, Date, Date, i64) -> Invoice,
) -> Option<Invoice> {
    let made = once.invoiced.map(|((y, m, d), (dy, dm, dd))| {
        invoice(rng, once.name, date(y, m, d), date(dy, dm, dd), once.cents)
    });
    if let Some((y, m, d)) = once.paid {
        let paying = Own::Giro.holds(paid(
            date(y, m, d),
            once.name,
            once.cents,
            "Überweisungsauftrag",
        ));
        let purpose = made.as_ref().map_or_else(
            || format!("Einkauf {}", printed_short(date(y, m, d))),
            |invoice| format!("Rechnung {}", invoice.number),
        );
        bookings.push(with_purpose(paying, purpose));
    }
    made
}

/// The payees of a rhythm with an invoice for each payment: who, the months, the day of the invoice, its gross.
fn by_rhythm_invoiced() -> [(&'static str, Vec<Month>, i8, i64); 3] {
    let telephone: Vec<Month> = months()
        .filter(|month| index(*month) >= index((2024, 1)))
        .collect();
    [
        (INSURANCE, vec![(2023, 1), (2024, 1), (2025, 1)], 2, 41_280),
        (SWEEP, vec![(2023, 9), (2024, 9)], 4, 8_644),
        (TELECOM, telephone, 6, 3_995),
    ]
}

/// The booking of `invoice`'s sender in `month` pays it and names its number.
fn name_on_payment(bookings: &mut [Planned], invoice: &Invoice, month: Month) {
    if let Some(paying) = bookings.iter_mut().find(|planned| {
        planned.booking.party == invoice.sender
            && (planned.booking.on.year(), planned.booking.on.month()) == month
            && -planned.booking.amount == invoice.gross
    }) {
        paying.booking.purpose = format!("Rechnung {}", invoice.number);
    }
}

/// The net of a gross with 19 % Umsatzsteuer, so that net and its tax, rounded to the cent, give the gross again.
pub fn net_of(gross: i64) -> i64 {
    let near = gross * 100 / 119;
    (near - 3..=near + 3)
        .find(|net| net + (net * 19 + 50) / 100 == gross)
        .unwrap_or(near)
}

fn plus_days(from: Date, days: i64) -> Date {
    from.checked_add(jiff::Span::new().days(days))
        .unwrap_or(from)
}

/// "14.03." as a purpose writes a day.
fn printed_short(on: Date) -> String {
    on.strftime("%d.%m.").to_string()
}
