use super::*;

/// "Testhaus" three times in 2025 and once in 2026, and "Testhaus Süd" twice in 2026: over both years "Testhaus" is
/// booked most, in 2026 alone "Testhaus Süd".
fn namesakes(dir: &std::path::Path) -> (crate::archive::Archive, Connection) {
    let ready = ready_at(dir);
    book(
        ready.connection(),
        &[
            ("2025-02-03", -1_000, "Testhaus", None),
            ("2025-05-03", -1_000, "Testhaus", None),
            ("2025-08-03", -1_000, "Testhaus", None),
            ("2026-02-03", -2_000, "Testhaus", None),
            ("2026-04-07", -500, "Testhaus Süd", None),
            ("2026-06-07", -500, "Testhaus Süd", None),
        ],
    );
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

fn compared(conn: &Connection) -> LookedUp {
    lookup(
        conn,
        &Step {
            query: Some("Testhaus".into()),
            year: Some(2026),
            ..step("vergleich")
        },
        today(),
    )
    .unwrap()
}

#[test]
fn a_comparison_names_the_second_party_of_the_same_words() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = namesakes(dir.path());
    let found = compared(&conn);
    assert_eq!(
        found.lines,
        [
            "Ausgaben Testhaus: 2026 20,00 €, 2025 30,00 €, Unterschied 10,00 € (2026 weniger), Veränderung -33,3 %",
            "Auch passend: Testhaus Süd (Partner). Nenne genauer, welcher gemeint ist.",
        ]
    );
}

#[test]
fn the_aufstellung_of_a_comparison_opens_the_party_compared_and_not_its_namesake() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = namesakes(dir.path());
    let found = compared(&conn);
    let of_2026 = &found.over_bookings[0];
    assert_eq!(of_2026.year, Some(2026));
    let by_words = Asked {
        chosen: None,
        ..of_2026.clone()
    };
    let named_by = |asked: &Asked| {
        crate::chat::breakdown::named(&conn, asked, &crate::chat::breakdown::Range::of(asked))
            .unwrap()
            .unwrap()
            .title()
    };
    assert_eq!(
        named_by(&by_words),
        "Testhaus Süd",
        "the words alone choose by 2026"
    );
    assert_eq!(named_by(of_2026), "Testhaus");
}
