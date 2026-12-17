//! Taking the owner's answer to a question.

use jiff::Timestamp;
use rusqlite::{Connection, params};

use super::questions::{field_of, link_question, readings};
use super::{DATE, HOLD, LINK, PAID_BY, PAIR, Reading, check_of, first_reason, is_implausible};
use crate::checks::{self, ACCEPT, BALANCE, DUPLICATE, KIND, SUM, UNDONE};
use crate::documents::{Gone, kind_of};
use crate::kinds::Kind;
use crate::money::Cents;
use crate::readers::model::{Form, fields_of};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    Reading(usize),
    Typed(String),
    Kind(Kind),
}

/// German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("{0}")]
    Value(String),
    #[error("Diese Antwort passt nicht zu der Frage.")]
    Mismatch,
    /// Who paid an invoice could not be marked, for the reason `paid_by::mark` gives.
    #[error(transparent)]
    PaidBy(#[from] crate::paid_by::Refused),
}

#[derive(Debug, thiserror::Error)]
pub enum AnswerError {
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

impl From<crate::paid_by::MarkError> for AnswerError {
    fn from(error: crate::paid_by::MarkError) -> Self {
        match error {
            crate::paid_by::MarkError::Refused(reason) => Refused::PaidBy(reason).into(),
            crate::paid_by::MarkError::Database(error) => error.into(),
        }
    }
}

const FILED: &str = "filed";
const WAITING: &str = "waiting";

/// The state of a document after its checks, as the archive stores it.
pub(crate) fn state_of(verdict: &checks::Verdict) -> &'static str {
    if verdict.filed() { FILED } else { WAITING }
}

/// Takes the owner's answer to the question of a group about a document. Returns the document's state after it,
/// "filed" or "waiting".
pub fn answer(
    conn: &Connection,
    document: i64,
    key: &str,
    answer: &Answer,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let answered = Answered {
        conn,
        document,
        key,
        now,
    };
    if key == LINK {
        answered.link(answer)
    } else if key == PAIR {
        answered.pair(answer)
    } else if key == PAID_BY {
        answered.paid_by(answer)
    } else if key == DATE || is_implausible(key) {
        answered.date(answer)
    } else {
        answered.check(answer)
    }
}

/// The question an answer is given to.
#[derive(Clone, Copy)]
struct Answered<'a> {
    conn: &'a Connection,
    document: i64,
    key: &'a str,
    now: Timestamp,
}

impl Answered<'_> {
    fn link(&self, answer: &Answer) -> Result<String, AnswerError> {
        let index = match answer {
            Answer::Yes => Some(0),
            Answer::Reading(index) => Some(*index),
            Answer::No => None,
            _ => return Err(Refused::Mismatch.into()),
        };
        let booking = match index {
            Some(index) => {
                let question = link_question(self.conn, self.document)?.ok_or(Refused::Mismatch)?;
                let reading = question.readings.get(index).ok_or(Refused::Mismatch)?;
                Some(
                    reading
                        .value
                        .parse::<i64>()
                        .map_err(|_| Refused::Mismatch)?,
                )
            }
            None => None,
        };
        crate::links::answer(self.conn, self.document, booking, self.now)?;
        Ok(FILED.into())
    }

    fn pair(&self, answer: &Answer) -> Result<String, AnswerError> {
        let belongs = match answer {
            Answer::Yes => true,
            Answer::No => false,
            _ => return Err(Refused::Mismatch.into()),
        };
        if !crate::payments::answer_pair(self.conn, self.document, belongs, self.now)? {
            return Err(Refused::Mismatch.into());
        }
        Ok(FILED.into())
    }

    fn paid_by(&self, answer: &Answer) -> Result<String, AnswerError> {
        let asked = crate::paid_by::questions(self.conn, crate::days::local_today())?
            .into_iter()
            .find(|asked| asked.document == self.document)
            .ok_or(Refused::Mismatch)?;
        match answer {
            // "Ja" takes the transfers the archive ticked. The dialog of the window, which lets the owner tick
            // others, calls `paid_by::mark` itself.
            Answer::Yes => {
                let ticked: Vec<i64> = asked
                    .transfers
                    .iter()
                    .filter(|transfer| transfer.ticked)
                    .map(|transfer| transfer.booking)
                    .collect();
                let who = crate::paid_by::WhoPaid {
                    party: asked.party,
                    transfers_back: &ticked,
                };
                crate::paid_by::mark(self.conn, self.document, who, self.now)?;
                Ok(FILED.into())
            }
            // "Nein": it stays overdue and is not asked again.
            Answer::No => {
                self.store(
                    crate::paid_by::NOT_OTHER,
                    "nicht von jemand anderem bezahlt",
                )?;
                Ok(FILED.into())
            }
            _ => Err(Refused::Mismatch.into()),
        }
    }

    fn date(&self, answer: &Answer) -> Result<String, AnswerError> {
        let (conn, document) = (self.conn, self.document);
        let asked = if self.key == DATE {
            crate::dates::undated(conn)?.contains(&document)
        } else {
            first_reason(conn, document)?.as_deref() == Some(self.key)
        };
        if !asked {
            return Err(Refused::Mismatch.into());
        }
        match answer {
            Answer::Typed(text) => crate::dates::set(conn, document, text, self.now),
            Answer::Reading(index) => {
                let offered = crate::dates::candidates(conn, document)?;
                let chosen = offered.get(*index).ok_or(Refused::Mismatch)?;
                crate::dates::set(conn, document, &chosen.printed(), self.now)
            }
            // "Ohne Datum": the document stays as it is and is not asked again.
            Answer::No if self.key == DATE => {
                self.store(crate::links::NO_DATE, "ohne Datum")?;
                Ok(FILED.into())
            }
            _ => Err(Refused::Mismatch.into()),
        }
    }

    /// The answer to the question of a failed check: a value of the owner, then the checks decide again.
    fn check(&self, answer: &Answer) -> Result<String, AnswerError> {
        let tx = crate::archive::atomic(self.conn)?;
        let inside = Answered { conn: &tx, ..*self };
        let kind = kind_of(&tx, self.document)?;
        let check = check_of(self.key);
        match (check, answer) {
            (KIND, Answer::Kind(chosen)) => {
                crate::documents::set_kind(&tx, self.document, *chosen, &["owner"])?;
                if *chosen == Kind::Other {
                    inside.accept(check)?;
                }
                // The owner's answers stay.
                crate::readers::read_document(&tx, self.document, *chosen, self.now)?;
            }
            (KIND, _) => return Err(Refused::Mismatch.into()),
            (UNDONE | DUPLICATE | BALANCE, Answer::Yes) => inside.accept(check)?,
            // "Nein, nicht ablegen": the document is set aside, unfiled, and leaves "Prüfen".
            (UNDONE | BALANCE, Answer::No) => inside.store(HOLD, "zurückgehalten")?,
            // A duplicate is answered with "Nein" by deleting it, `delete_duplicate`.
            (DUPLICATE, _) => return Err(Refused::Mismatch.into()),
            (SUM, Answer::Yes) => inside.accept(check)?,
            // "Nein" to a value alone stores nothing, the checks run again on what is there.
            (_, Answer::No) => {}
            (_, answer) => inside.value(kind, answer)?,
        }
        let verdict = checks::decide(&tx, self.document, self.now)?;
        tx.commit()?;
        Ok(state_of(&verdict).into())
    }

    /// The owner's value for the field the question is about: the first reading, another one, or a typed one.
    fn value(&self, kind: Kind, answer: &Answer) -> Result<(), AnswerError> {
        let field = field_of(self.key, kind).ok_or(Refused::Mismatch)?;
        let readings = readings(self.conn, self.document, &field)?;
        let form = fields_of(kind)
            .iter()
            .find(|known| known.name == field)
            .map_or(Form::Text, |known| known.form);
        let (printed, value, from) = match answer {
            Answer::Yes => {
                let first = readings.first().ok_or(Refused::Mismatch)?;
                (first.printed.clone(), first.value.clone(), Some(first))
            }
            Answer::Reading(index) => {
                let reading = readings.get(*index).ok_or(Refused::Mismatch)?;
                (
                    reading.printed.clone(),
                    reading.value.clone(),
                    Some(reading),
                )
            }
            Answer::Typed(text) => {
                let (printed, value) = typed(form, text)?;
                (printed, value, None)
            }
            _ => return Err(Refused::Mismatch.into()),
        };
        let owners = OwnersValue {
            field: &field,
            printed: &printed,
            value: &value,
            from,
        };
        store_owner(self.conn, self.document, &owners, self.now)?;
        Ok(())
    }

    fn accept(&self, check: &str) -> rusqlite::Result<()> {
        let field = format!("{ACCEPT}{check}");
        let owners = OwnersValue::said(&field, "ja", "1");
        store_owner(self.conn, self.document, &owners, self.now)
    }

    /// A yes of the owner under a field of its own, with the German word the document shows for it.
    fn store(&self, field: &str, printed: &str) -> rusqlite::Result<()> {
        let owners = OwnersValue::said(field, printed, "1");
        store_owner(self.conn, self.document, &owners, self.now)
    }
}

/// The value the owner typed, parsed as the field's form, as `(printed, value)`.
pub(crate) fn typed(form: Form, text: &str) -> Result<(String, String), Refused> {
    let text = text.trim();
    match form {
        Form::Amount => Cents::parse_de(text.trim_end_matches('€').trim())
            .map(|cents| (text.to_owned(), cents.value().to_string()))
            .map_err(|error| Refused::Value(error.to_string())),
        Form::Date => crate::readers::parse::first_date(text)
            .map(|(printed, date)| (printed, date.to_string()))
            .ok_or_else(|| {
                Refused::Value(format!(
                    "„{text}“ ist kein Datum. Erwartet wird etwa „20.11.2026“."
                ))
            }),
        _ if text.is_empty() => Err(Refused::Value("Kein Wert angegeben.".into())),
        _ => Ok((text.to_owned(), text.to_owned())),
    }
}

/// A value of the owner for a field: as it is shown and as it is stored, and the reading it was taken from where
/// the owner took one, whose place on the page it keeps.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OwnersValue<'a> {
    pub field: &'a str,
    pub printed: &'a str,
    pub value: &'a str,
    pub from: Option<&'a Reading>,
}

impl<'a> OwnersValue<'a> {
    /// A value the owner typed or said, taken from no reading.
    pub fn said(field: &'a str, printed: &'a str, value: &'a str) -> Self {
        Self {
            field,
            printed,
            value,
            from: None,
        }
    }
}

/// The owner's value of a field replaces an earlier one. `from` is the reading it was taken from, whose place on
/// the page it keeps.
pub(crate) fn store_owner(
    conn: &Connection,
    document: i64,
    owners: &OwnersValue<'_>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let OwnersValue {
        field,
        printed,
        value,
        from,
    } = *owners;
    conn.execute(
        "DELETE FROM field_values WHERE document_id = ?1 AND field = ?2 AND reader = 'owner'",
        params![document, field],
    )?;
    let rect = from.and_then(|reading| reading.rect);
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, left, bottom, right, top, read_at)
         VALUES (?1, ?2, ?3, ?4, 'owner', ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            document,
            field,
            printed,
            value,
            from.and_then(|reading| reading.page),
            rect.map(|r| r[0]),
            rect.map(|r| r[1]),
            rect.map(|r| r[2]),
            rect.map(|r| r[3]),
            now.to_string()
        ],
    )?;
    Ok(())
}

/// "Nein, das ist ein Doppel": the rows of the document leave the archive, and the documents that waited as its
/// duplicate are checked again. Its original goes to the `Papierkorb` by [`Gone::to_trash`] once the caller's change
/// holds, so a change taken back never leaves a document without its file.
pub fn delete_duplicate(
    conn: &Connection,
    root: &std::path::Path,
    document: i64,
    now: Timestamp,
) -> Result<Gone, AnswerError> {
    if first_reason(conn, document)?.as_deref() != Some(DUPLICATE) {
        return Err(Refused::Mismatch.into());
    }
    let gone = crate::documents::delete_rows(conn, root, document)?;
    let twins: Vec<i64> = conn
        .prepare(
            "SELECT DISTINCT document_id FROM field_checks WHERE check_id = ?1 AND passed = 0",
        )?
        .query_map([DUPLICATE], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for twin in twins {
        checks::decide(conn, twin, now)?;
    }
    Ok(gone)
}
