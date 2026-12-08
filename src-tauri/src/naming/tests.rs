use super::*;
use proptest::prelude::*;

fn filled(pairs: &[(&'static str, &str)]) -> BTreeMap<&'static str, String> {
    pairs
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect()
}

#[test]
fn an_invoice_is_named_date_first_without_the_legal_form() {
    let name = render(
        "{datum}_{absender}_{thema}",
        &filled(&[
            ("datum", "2026-11-20"),
            ("absender", &without_legal_form("Beispiel Stadtwerke GmbH")),
            ("thema", "Rechnung R-2026/0042"),
        ]),
    );
    assert_eq!(
        name.as_deref(),
        Some("2026-11-20_Beispiel Stadtwerke_Rechnung R-2026 0042")
    );
}

fn chosen(pairs: &[(&str, &str)]) -> BTreeMap<String, Seen> {
    pairs
        .iter()
        .map(|(field, value)| {
            (
                (*field).to_owned(),
                Seen {
                    family: "code",
                    printed: (*value).to_owned(),
                    value: (*value).to_owned(),
                    on_a_line: true,
                },
            )
        })
        .collect()
}

#[test]
fn a_marketplace_invoice_is_named_by_its_seller_and_its_item() {
    let template = default_template(Kind::Invoice).unwrap();
    for (sender, named) in [
        ("Beispiel Händler GmbH", "Beispiel Händler"),
        ("Beispiel Marktplatz S.à r.l.", "Beispiel Marktplatz"),
    ] {
        let name = render(
            template,
            &filling(
                Kind::Invoice,
                &chosen(&[
                    ("invoice_date", "2026-11-10"),
                    ("sender", sender),
                    ("invoice_number", "DE6ABCDEFGH"),
                    ("item", "Beispiel Grafikkarte 16 GB"),
                ]),
            ),
        );
        assert_eq!(
            name,
            Some(format!("2026-11-10_{named}_Beispiel Grafikkarte 16 GB"))
        );
    }
    let one_word = render(
        template,
        &filling(Kind::Invoice, &chosen(&[("item", "Grafikkarte")])),
    );
    assert_eq!(
        one_word.as_deref(),
        Some("Grafikkarte"),
        "an item of one word is a value"
    );
    let without_item = render(
        template,
        &filling(
            Kind::Invoice,
            &chosen(&[
                ("invoice_date", "2026-11-20"),
                ("sender", "Beispiel Stadtwerke GmbH"),
                ("invoice_number", "R-1"),
            ]),
        ),
    );
    assert_eq!(
        without_item.as_deref(),
        Some("2026-11-20_Beispiel Stadtwerke_Rechnung R-1"),
        "an invoice without a table keeps the kind with its number"
    );
}

#[test]
fn a_sender_stored_with_its_contact_data_or_its_branch_is_named_clean() {
    let template = default_template(Kind::Invoice).unwrap();
    let named = |family: &'static str, sender: &str| {
        let mut chosen = chosen(&[("invoice_date", "2026-11-10"), ("item", "Zahnreinigung")]);
        chosen.insert(
            "sender".into(),
            Seen {
                family,
                printed: sender.to_owned(),
                value: sender.to_owned(),
                on_a_line: true,
            },
        );
        render(template, &filling(Kind::Invoice, &chosen))
    };
    assert_eq!(
        named(
            "model",
            "Beispiel Dental AG  T +49 40 000000-000  service@example.com"
        )
        .as_deref(),
        Some("2026-11-10_Beispiel Dental_Zahnreinigung")
    );
    assert_eq!(
        named(
            "code",
            "Beispiel Marktplatz EU S.à r.l., Niederlassung Deutschland"
        )
        .as_deref(),
        Some("2026-11-10_Beispiel Marktplatz EU_Zahnreinigung"),
        "a branch after the legal form goes"
    );
    assert_eq!(
        named("owner", "Praxis Beispiel · Musterstadt").as_deref(),
        Some("2026-11-10_Praxis Beispiel · Musterstadt_Zahnreinigung"),
        "the owner's sender stays as typed"
    );
}

#[test]
fn legal_forms_go_and_the_name_stays() {
    assert_eq!(without_legal_form("Muster Bau GmbH & Co. KG"), "Muster Bau");
    assert_eq!(without_legal_form("Beispielverein e.V."), "Beispielverein");
    assert_eq!(without_legal_form("Kirchengemeinde"), "Kirchengemeinde");
    assert_eq!(without_legal_form("Beispielverein e. V."), "Beispielverein");
    assert_eq!(without_legal_form("Muster AG,"), "Muster");
    assert_eq!(without_legal_form("Agentur Muster"), "Agentur Muster");
    assert_eq!(
        without_legal_form("GmbH"),
        "GmbH",
        "nothing left keeps the name"
    );
}

#[test]
fn a_missing_value_leaves_its_part_out_and_no_value_gives_no_name() {
    let name = render(
        "{datum}_{absender}_{thema}",
        &filled(&[("absender", "Muster Shop"), ("thema", "Rechnung")]),
    );
    assert_eq!(name.as_deref(), Some("Muster Shop_Rechnung"));
    assert_eq!(render("{datum}_{absender}_Kontoauszug", &filled(&[])), None);
    assert_eq!(
        render(
            "{datum}_{absender}_{thema}",
            &filled(&[("thema", "Rechnung")])
        ),
        None
    );
}

#[test]
fn a_template_with_an_unknown_placeholder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let conn = Connection::open(dir.path().join("t.db")).unwrap();
    conn.execute_batch(include_str!("../../migrations/0001_settings.sql"))
        .unwrap();
    let error = set_template(&conn, Kind::Invoice, "{datum}_{firma}").unwrap_err();
    assert!(
        error.to_string().contains("„{firma}“ ist kein Platzhalter"),
        "{error}"
    );
    assert_eq!(
        set_template(&conn, Kind::Invoice, "Rechnung"),
        Err(TemplateError::Empty)
    );
    set_template(&conn, Kind::Invoice, "{absender}_{datum}").unwrap();
    assert_eq!(
        template(&conn, Kind::Invoice).unwrap().as_deref(),
        Some("{absender}_{datum}")
    );
    set_template(&conn, Kind::Invoice, "").unwrap();
    assert_eq!(
        template(&conn, Kind::Invoice).unwrap().as_deref(),
        default_template(Kind::Invoice)
    );
}

proptest! {
    #[test]
    fn a_name_never_holds_a_separator_of_a_path(sender in "\\PC{0,40}", number in "\\PC{0,20}") {
        let name = render("{datum}_{absender}_{thema}", &filled(&[("datum", "2026-01-02"), ("absender", &sender), ("thema", &format!("Rechnung {number}"))]));
        if let Some(name) = name {
            prop_assert!(!name.contains('/') && !name.contains('\\'), "{}", name);
            prop_assert!(!name.chars().any(|c| c.is_control() || ":*?\"<>|".contains(c)), "{}", name);
            prop_assert!(!name.ends_with('.') && !name.ends_with(' '));
        }
    }
}

#[test]
fn a_paper_is_named_by_its_date_sender_and_title() {
    for kind in [Kind::Payroll, Kind::Delivery, Kind::Notice, Kind::Contract] {
        let template = default_template(kind).unwrap();
        assert_eq!(
            render(
                template,
                &filling(
                    kind,
                    &chosen(&[
                        ("date", "2025-01-24"),
                        ("sender", "Beispielwerk GmbH"),
                        ("title", "SV-Meldung"),
                    ])
                )
            )
            .as_deref(),
            Some("2025-01-24_Beispielwerk_SV-Meldung")
        );
    }
    assert_eq!(NAMED_KINDS.len(), 8);
}

#[test]
fn a_trademarks_sign_is_no_part_of_a_name() {
    assert_eq!(
        safe_for_a_file("BEISPIEL KING®_Rechnung"),
        "BEISPIEL KING _Rechnung"
    );
    assert_eq!(
        render(
            "{datum}_{absender}_{thema}",
            &filling(
                Kind::Invoice,
                &chosen(&[("invoice_date", "2026-10-30"), ("sender", "BEISPIEL KING®")])
            )
        )
        .as_deref(),
        Some("2026-10-30_BEISPIEL KING_Rechnung")
    );
}

#[test]
fn a_template_names_again_only_the_filed_documents_of_its_kind_the_owner_did_not_name() {
    let (_dir, ready) = crate::testing::ready_archive();
    let conn = ready.connection();
    for (number, kind, state, by_owner) in [
        (1, "invoice", "filed", 0),
        (2, "invoice", "filed", 1),
        (3, "invoice", "waiting", 0),
        (4, "receipt", "filed", 0),
        (5, "invoice", "filed", 0),
    ] {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, name_by_owner)
             VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', '2026-12-01T08:00:00Z', ?4, ?5)",
            params![format!("{number:064x}"), kind, format!("d{number}.pdf"), state, by_owner],
        )
        .unwrap();
    }
    assert_eq!(filed_by_template(conn, Kind::Invoice).unwrap(), [1, 5]);
}
