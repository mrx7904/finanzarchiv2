use super::*;

/// Fees of a course: two bookings name them, one with its umlaut written out, a third only the number of its invoice.
fn course_fees(conn: &Connection) {
    let account = crate::statements::account_of(conn, GIRO, None, testing::t0()).unwrap();
    let party = crate::parties::party_of(conn, "Beispielhochschule", None, testing::t0()).unwrap();
    for (day, purpose) in [
        ("2026-04-01", "Studiengebühren April"),
        ("2026-05-01", "Studiengebuehren Mai"),
        ("2026-06-01", "AR 100200"),
    ] {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, ?2, -40000, 'Buchung', 'Beispielhochschule', ?3, ?4)",
            params![account, day, purpose, party],
        )
        .unwrap();
    }
}

#[test]
fn bookings_are_found_with_an_umlaut_written_out_and_after_them_the_others_of_their_one_party() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    course_fees(ready.connection());
    let found = |query: &str| {
        let asked = Step {
            query: Some(query.into()),
            year: Some(2026),
            ..step("buchungen")
        };
        lookup(&conn, &asked, today()).unwrap()
    };
    for query in ["Studiengebühren", "studiengebuehren"] {
        let found = found(query);
        assert_eq!(
            found.lines[0],
            format!(
                "2 Buchungen 2026 mit „{query}“: Ausgaben 800,00 € in 2 Buchungen, erste am 01.04.2026, letzte am 01.05.2026"
            )
        );
        assert_eq!(
            found.lines.last().unwrap(),
            "Dazu 1 Buchungen von Beispielhochschule ohne diese Wörter: 400,00 €, alle zusammen 1.200,00 €"
        );
    }
    let all = found("Beispielhochschule");
    assert!(
        !all.lines.iter().any(|line| line.contains("Dazu")),
        "the words found them all"
    );
}

#[test]
fn a_word_is_found_where_its_letters_only_look_like_a_written_umlaut() {
    let wanted = words(Some("Ersatzteile"));
    assert!(contains_all("Autoersatzteile", &wanted));
    assert!(contains_all(
        "Müller und Söhne",
        &words(Some("mueller soehne"))
    ));
}

#[test]
fn a_category_not_known_is_looked_up_by_its_words_in_the_bookings() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    course_fees(ready.connection());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "kategorie", "query": "Studiengebühren", "year": 2026 }),
        json!({ "action": "answer", "text": "2026 gingen 1.200,00 € an die Beispielhochschule." }),
    ]);
    let answer = answer(&conn, &model, &asked("Was kosteten die Studiengebühren?")).unwrap();
    assert_eq!(
        answer.text,
        "2026 gingen 1.200,00 € an die Beispielhochschule."
    );
    assert!(model.prompts()[1].contains("Buchungen mit diesen Wörtern: 2 Buchungen"));
}

#[test]
fn the_salary_names_what_the_employer_gave_back_in_a_year_and_a_month() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let (payslip, _) = with_documents(ready.connection());
    ready
        .connection()
        .execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, 'erstattung', '330,00', '33000', 'code:5', 1, 700.0, 'x')",
            [payslip],
        )
        .unwrap();
    for (month, line) in [
        (
            None,
            "2026 Erstattung des Arbeitgebers (mit dem Gehalt ausgezahlt) zusammen, Zahl der Monate 1: 330,00 €",
        ),
        (
            Some(12),
            "  Erstattung des Arbeitgebers (mit dem Gehalt ausgezahlt): 330,00 €",
        ),
    ] {
        let asked = Step {
            year: Some(2026),
            month,
            ..step("gehalt")
        };
        let found = lookup(&conn, &asked, today()).unwrap();
        assert!(found.lines.contains(&line.to_owned()), "{:?}", found.lines);
        assert!(holds(&found, 33_000));
    }
}

#[test]
fn the_later_period_stands_first_and_words_for_the_whole_name_no_part() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let compared = |year, other_year, query: Option<&str>| {
        let asked = Step {
            year: Some(year),
            other_year: Some(other_year),
            query: query.map(Into::into),
            ..step("vergleich")
        };
        lookup(&conn, &asked, today()).unwrap().lines
    };
    let forward = compared(2026, 2025, None);
    assert_eq!(compared(2025, 2026, None), forward);
    assert_eq!(compared(2026, 2025, Some("Ausgaben")), forward);
}

#[test]
fn words_that_only_join_others_are_no_words_of_a_query() {
    assert_eq!(words(Some("Strom oder Heizung")), ["strom", "heizung"]);
}
