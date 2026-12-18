//! The reading an answer took where a word has a usual one, named by code under it with the others offered as
//! questions to ask anew, never as a question back.

use super::asking_back::{BAKERIES, archive_of};
use super::*;

/// The reading of `question` where the model looked up the one bakery with the period `period`, asked as `asking`
/// puts it.
fn read_as(period: Value, asking: Asking<'_>) -> Answer {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = archive_of(dir.path(), &BAKERIES);
    let mut call = json!({ "action": "lookup", "tool": "partei", "query": "Bäckerei Nord" });
    for (name, value) in period.as_object().unwrap() {
        call[name] = value.clone();
    }
    let model = Scripted::new(&[
        call,
        json!({ "action": "answer", "text": "Das habe ich gefunden." }),
    ]);
    answer(&conn, &model, &asking).unwrap()
}

fn offered(answer: &Answer) -> Vec<(&str, &str)> {
    answer
        .reading
        .iter()
        .flat_map(|reading| &reading.offers)
        .map(|offer| (offer.label.as_str(), offer.question.as_str()))
        .collect()
}

fn taken(answer: &Answer) -> Option<&str> {
    answer
        .reading
        .as_ref()
        .map(|reading| reading.taken.as_str())
}

#[test]
fn summer_read_as_june_to_august_offers_the_months_a_month_later_and_the_year_before() {
    let answered = read_as(
        json!({ "from": "2026-06", "to": "2026-08" }),
        asked("Was ging im Sommer an die Bäckerei?"),
    );
    assert_eq!(taken(&answered), Some("Sommer als Juni bis August 2026"));
    assert_eq!(
        offered(&answered),
        [
            ("3. Quartal 2026", "Und für 3. Quartal 2026?"),
            ("Juni bis August 2025", "Und für Juni bis August 2025?"),
        ]
    );
    assert!(answered.choices.is_empty() && answered.choosing.is_none());
}

#[test]
fn a_season_read_otherwise_offers_its_usual_months() {
    let answered = read_as(
        json!({ "from": "2026-07", "to": "2026-09" }),
        asked("Was ging im Sommer an die Bäckerei?"),
    );
    assert_eq!(taken(&answered), Some("Sommer als 3. Quartal 2026"));
    assert_eq!(
        offered(&answered),
        [
            ("Juni bis August 2026", "Und für Juni bis August 2026?"),
            ("3. Quartal 2025", "Und für 3. Quartal 2025?"),
        ]
    );
}

#[test]
fn winter_reaches_back_into_the_december_before() {
    let answered = read_as(
        json!({ "from": "2025-12", "to": "2026-02" }),
        asked("Was ging im Winter an die Bäckerei?"),
    );
    assert_eq!(
        offered(&answered),
        [
            ("1. Quartal 2026", "Und für 1. Quartal 2026?"),
            (
                "Dezember 2024 bis Februar 2025",
                "Und für Dezember 2024 bis Februar 2025?"
            ),
        ]
    );
}

#[test]
fn a_word_that_only_begins_as_a_season_names_no_season() {
    let answered = read_as(
        json!({ "year": 2025 }),
        asked("Was kosteten die Sommerreifen bei der Bäckerei?"),
    );
    assert_eq!(answered.reading, None);
}

#[test]
fn a_missing_year_is_named_as_the_running_one_with_the_year_before_offered() {
    let answered = read_as(
        json!({ "month": 3 }),
        asked("Was ging im März an die Bäckerei?"),
    );
    assert_eq!(taken(&answered), Some("ohne Jahr als März 2026"));
    assert_eq!(offered(&answered), [("März 2025", "Und für März 2025?")]);
}

#[test]
fn a_question_that_names_its_year_is_read_as_it_says() {
    let answered = read_as(
        json!({ "year": 2026, "month": 3 }),
        asked("Was ging im März 2026 an die Bäckerei?"),
    );
    assert_eq!(answered.reading, None);
}

#[test]
fn a_chat_held_to_a_year_names_no_missing_year() {
    let answered = read_as(
        json!({ "month": 3 }),
        Asking {
            range: Some(2026),
            ..asked("Was ging im März an die Bäckerei?")
        },
    );
    assert_eq!(answered.reading, None);
}

#[test]
fn a_period_outside_the_running_year_names_no_missing_year() {
    let answered = read_as(
        json!({ "year": 2025 }),
        asked("Was ging letztes Jahr an die Bäckerei?"),
    );
    assert_eq!(answered.reading, None);
}

#[test]
fn a_period_named_by_a_word_the_instructions_reckon_names_no_missing_year() {
    let reckoned = [
        (
            json!({ "month": 11 }),
            "Was ging diesen Monat an die Bäckerei?",
        ),
        (
            json!({ "month": 10 }),
            "Was ging im letzten Monat an die Bäckerei?",
        ),
        (
            json!({ "quarter": 4 }),
            "Was ging dieses Quartal an die Bäckerei?",
        ),
        (
            json!({ "quarter": 3 }),
            "Was ging letztes Quartal an die Bäckerei?",
        ),
        (
            json!({ "year": 2026 }),
            "Was ging dieses Jahr an die Bäckerei?",
        ),
        (
            json!({ "month": 11 }),
            "Was ging bis heute an die Bäckerei?",
        ),
    ];
    for (period, question) in reckoned {
        let answered = read_as(period, asked(question));
        assert_eq!(answered.reading, None, "{question}");
    }
}

#[test]
fn a_season_of_this_year_is_still_named_with_its_reading() {
    let answered = read_as(
        json!({ "from": "2026-06", "to": "2026-08" }),
        asked("Was ging im Sommer dieses Jahres an die Bäckerei?"),
    );
    assert_eq!(taken(&answered), Some("Sommer als Juni bis August 2026"));
}

#[test]
fn a_winter_whose_months_taken_hold_a_december_begins_in_that_december() {
    let answered = read_as(
        json!({ "from": "2026-10", "to": "2026-12" }),
        Asking {
            today: jiff::civil::date(2026, 12, 17),
            ..asked("Was ging diesen Winter an die Bäckerei?")
        },
    );
    assert_eq!(
        offered(&answered)[0],
        (
            "Dezember 2026 bis Februar 2027",
            "Und für Dezember 2026 bis Februar 2027?"
        )
    );
}

#[test]
fn a_chat_held_to_a_year_offers_only_readings_within_it() {
    let answered = read_as(
        json!({ "from": "2026-06", "to": "2026-08" }),
        Asking {
            range: Some(2026),
            ..asked("Was ging im Sommer an die Bäckerei?")
        },
    );
    assert_eq!(
        offered(&answered),
        [("3. Quartal 2026", "Und für 3. Quartal 2026?")]
    );
}

#[test]
fn a_reply_to_a_question_back_names_no_reading() {
    let chosen = Chosen {
        picked: Vec::new(),
        other: "die im Norden".into(),
    };
    let answered = read_as(
        json!({ "month": 3 }),
        Asking {
            reply: Some(CardReply {
                choices: &[],
                chosen: &chosen,
            }),
            ..asked("Gemeint: die im Norden")
        },
    );
    assert_eq!(answered.reading, None);
}

#[test]
fn a_season_word_that_is_a_name_and_no_period_names_no_season() {
    let answered = read_as(
        json!({ "month": 3 }),
        asked("Was ging im März an Elektro Winter?"),
    );
    assert_eq!(taken(&answered), Some("ohne Jahr als März 2026"));
}

#[test]
fn an_amount_is_no_year() {
    for question in [
        "Was kostete im März der Fernseher für 2000€?",
        "Was kostete im März der Fernseher für 2000 Euro?",
    ] {
        let answered = read_as(json!({ "month": 3 }), asked(question));
        assert_eq!(
            taken(&answered),
            Some("ohne Jahr als März 2026"),
            "{question}"
        );
    }
}

#[test]
fn a_winter_read_as_a_whole_year_offers_the_winter_the_year_holds_most_of() {
    let answered = read_as(
        json!({ "year": 2026 }),
        asked("Was ging im Winter an die Bäckerei?"),
    );
    assert_eq!(
        offered(&answered),
        [
            (
                "Dezember 2025 bis Februar 2026",
                "Und für Dezember 2025 bis Februar 2026?"
            ),
            ("1. Quartal 2026", "Und für 1. Quartal 2026?"),
            ("2025", "Und für 2025?"),
        ]
    );
}

#[test]
fn a_reading_that_begins_after_today_is_not_offered() {
    let answered = read_as(
        json!({ "from": "2026-10", "to": "2026-12" }),
        asked("Was ging diesen Winter an die Bäckerei?"),
    );
    assert_eq!(
        offered(&answered),
        [
            (
                "Dezember 2025 bis Februar 2026",
                "Und für Dezember 2025 bis Februar 2026?"
            ),
            ("1. Quartal 2026", "Und für 1. Quartal 2026?"),
            ("4. Quartal 2025", "Und für 4. Quartal 2025?"),
        ],
        "the winter beginning in December 2026 lies after today"
    );
}

#[test]
fn only_a_month_a_quarter_or_a_season_without_a_year_names_a_missing_year() {
    let unnamed = [
        (
            json!({ "from": "2026-09", "to": "2026-11" }),
            "Was ging in den letzten drei Monaten an die Bäckerei?",
        ),
        (
            json!({ "month": 10 }),
            "Was ging vorigen Monat an die Bäckerei?",
        ),
        (
            json!({ "month": 10 }),
            "Was ging im Vormonat an die Bäckerei?",
        ),
        (json!({ "month": 11 }), "Was ging gestern an die Bäckerei?"),
        (
            json!({ "year": 2026 }),
            "Was ging im laufenden Jahr an die Bäckerei?",
        ),
        (json!({ "year": 2026 }), "Was ging bisher an die Bäckerei?"),
    ];
    for (period, question) in unnamed {
        assert_eq!(read_as(period, asked(question)).reading, None, "{question}");
    }
    let named = [
        (
            json!({ "quarter": 2 }),
            "Was ging im 2. Quartal an die Bäckerei?",
            "ohne Jahr als 2. Quartal 2026",
        ),
        (
            json!({ "from": "2026-03", "to": "2026-11" }),
            "Was ging seit März an die Bäckerei?",
            "ohne Jahr als März bis November 2026",
        ),
    ];
    for (period, question, reading) in named {
        assert_eq!(
            taken(&read_as(period, asked(question))),
            Some(reading),
            "{question}"
        );
    }
}

#[test]
fn a_quarter_names_a_missing_year_only_by_its_number() {
    let by_an_adjective = [
        (3, "Was ging im vorigen Quartal an die Bäckerei?"),
        (3, "Was ging im vergangenen Quartal an die Bäckerei?"),
        (4, "Was ging im laufenden Quartal an die Bäckerei?"),
        (4, "Was ging im aktuellen Quartal an die Bäckerei?"),
        (2, "Was ging im vorletzten Quartal an die Bäckerei?"),
    ];
    for (quarter, question) in by_an_adjective {
        let answered = read_as(json!({ "quarter": quarter }), asked(question));
        assert_eq!(answered.reading, None, "{question}");
    }
    let by_its_number = [
        "Was ging im 2. Quartal an die Bäckerei?",
        "Was ging in Q2 an die Bäckerei?",
        "Was ging im zweiten Quartal an die Bäckerei?",
        "Was ging im Quartal 2 an die Bäckerei?",
    ];
    for question in by_its_number {
        let answered = read_as(json!({ "quarter": 2 }), asked(question));
        assert_eq!(
            taken(&answered),
            Some("ohne Jahr als 2. Quartal 2026"),
            "{question}"
        );
    }
}
