use super::*;
use crate::archive;
use crate::readers::model::tests::Scripted;
use crate::testing;

fn opened(dir: &std::path::Path) -> Mutex<Opened> {
    Mutex::new(archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap())
}

fn with_conn<T>(archive: &Mutex<Opened>, run: impl FnOnce(&Connection) -> T) -> T {
    let guard = archive.lock().unwrap();
    let Opened::Ready(ready) = &*guard else {
        panic!("not ready")
    };
    run(ready.connection())
}

fn party_with_bookings(
    conn: &Connection,
    name: &str,
    cents: i64,
    days: &[&str],
    purpose: &str,
) -> i64 {
    let party = crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    for day in days {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', ?4, ?5)",
            params![account, day, cents, purpose, party],
        )
        .unwrap();
    }
    party
}

fn answer(name: &str) -> Result<String, ModelError> {
    Ok(format!(r#"{{"category":"{name}"}}"#))
}

#[test]
fn the_model_learns_name_bookings_rhythm_and_purposes() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let party = party_with_bookings(
            conn,
            "Beispiel Musik AB",
            -999,
            &["2026-01-05", "2026-02-05", "2026-03-05", "2026-04-05"],
            "Beispiel Musik   Premium   Abo",
        );
        let context = context_of(conn, party).unwrap();
        assert_eq!((context.outgoing, context.incoming), (4, 0));
        assert_eq!(context.typical, Some((Cents::new(-999), 4)));
        assert_eq!(context.rhythm, Some("monatlich"));
        assert_eq!(context.purposes, ["Beispiel Musik Premium Abo"]);
        let text = prompt(&context, &categories(conn).unwrap());
        assert!(text.contains("Partei: Beispiel Musik"), "{text}");
        assert!(text.contains("4 Ausgänge, 0 Eingänge"));
        assert!(text.contains("monatlich"));
        assert!(text.contains("- Abos und Medien (aus): Spotify"));
        assert!(text.contains("- Gehalt und Lohn (ein)"));
    });
}

#[test]
fn every_party_is_asked_once_and_the_owner_choice_stays() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    let (music, owned, unclear) = with_conn(&archive, |conn| {
        let music = party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
        let owned = party_with_bookings(conn, "Beispiel Laden", -2_000, &["2026-01-06"], "Einkauf");
        let unclear = party_with_bookings(conn, "Max Muster", -5_000, &["2026-01-07"], "Danke");
        // The owner chose none for the shop: that stays.
        let booking: i64 = conn
            .query_row(
                "SELECT id FROM bookings WHERE party_id = ?1",
                [owned],
                |row| row.get(0),
            )
            .unwrap();
        crate::parties::choose_category(conn, booking, None, true, testing::t0()).unwrap();
        (music, owned, unclear)
    });
    let model = Scripted::new(vec![answer("Abos und Medien"), answer("keine")]);
    assert_eq!(
        pass(&archive, &model, 40),
        Some(2),
        "the owner's party is not asked"
    );
    assert_eq!(pass(&archive, &model, 40), Some(0), "once");
    with_conn(&archive, |conn| {
        let category = |party: i64| -> (Option<String>, Option<String>) {
            conn.query_row(
                "SELECT c.name, p.category_by FROM parties p LEFT JOIN categories c ON c.id = p.category_id WHERE p.id = ?1",
                [party],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
        };
        assert_eq!(
            category(music),
            (Some("Abos und Medien".into()), Some("model".into()))
        );
        assert_eq!(
            category(unclear),
            (None, None),
            "none fits: none, asked once"
        );
        assert_eq!(category(owned), (None, Some("owner".into())));
        assert!(by_model(conn, music).unwrap());
        // The owner changes the model's choice: it is the owner's now and stays.
        let booking: i64 = conn
            .query_row(
                "SELECT id FROM bookings WHERE party_id = ?1",
                [music],
                |row| row.get(0),
            )
            .unwrap();
        let other: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Freizeit und Hobby'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        crate::parties::choose_category(conn, booking, Some(other), true, testing::t0()).unwrap();
        keep(conn, music, None, testing::t0()).unwrap();
        assert_eq!(
            category(music),
            (Some("Freizeit und Hobby".into()), Some("owner".into()))
        );
    });
}

#[test]
fn without_an_answer_the_parties_wait() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
    });
    let away = Scripted::new(vec![Err(ModelError::Unreachable("127.0.0.1:11434".into()))]);
    assert_eq!(pass(&archive, &away, 40), None);
    let model = Scripted::new(vec![answer("Abos und Medien")]);
    assert_eq!(pass(&archive, &model, 40), Some(1), "asked again later");
}

#[test]
fn a_booking_of_paypal_belongs_to_its_payee() {
    let purpose = "1043123456789/PP.1234.PP/. Beispiel Musik AB, Ihr Einkauf bei Beispiel Musik AB EREF: 1043 MREF: ABC CRED: DE99 IBAN: DE99 BIC: X";
    assert_eq!(
        crate::parties::payee_of("PayPal Europe S.a.r.l. et Cie S.C.A", purpose).as_deref(),
        Some("Beispiel Musik AB")
    );
    assert_eq!(
        crate::parties::payee_of(
            "PayPal Europe",
            "PP.1234.PP . , Ihr Einkauf bei Beispiel Kino EREF: 1"
        )
        .as_deref(),
        Some("Beispiel Kino"),
        "the name only after the words"
    );
    assert_eq!(
        crate::parties::payee_of("Beispiel Laden", purpose),
        None,
        "only a payment service"
    );
    assert_eq!(
        crate::parties::payee_of("PayPal Europe", "Rückzahlung"),
        None
    );
    assert_eq!(
        crate::parties::payee_of(
            "PayPal Europe",
            "1031234567890/PP.1234.PP/. , Ihr Einkauf bei EREF: 103 1234567890 MREF: ABC CRED: DE99"
        ),
        None,
        "a purpose without the payee's name gives no payee, never its reference (#101)"
    );
    assert_eq!(
        crate::parties::fold("EREF: 103 1234567890"),
        "",
        "a reference is no party"
    );

    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let account = crate::statements::account_of(
            conn,
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            testing::t0(),
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-02', -999, 'Lastschrift', 'PayPal Europe S.a.r.l. et Cie S.C.A', ?2)",
            params![account, purpose],
        )
        .unwrap();
        crate::parties::assign(conn, testing::t0()).unwrap();
        let party: String = conn
            .query_row(
                "SELECT p.name FROM bookings b JOIN parties p ON p.id = b.party_id",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(party, "Beispiel Musik AB", "the payee");
        // A booking given PayPal as its party before is moved to its payee once.
        let paypal = crate::parties::party_of(
            conn,
            "PayPal Europe S.a.r.l. et Cie S.C.A",
            None,
            testing::t0(),
        )
        .unwrap()
        .unwrap();
        conn.execute("UPDATE bookings SET party_id = ?1", [paypal])
            .unwrap();
        assert_eq!(crate::parties::payees(conn, testing::t0()).unwrap(), 1);
        assert_eq!(crate::parties::payees(conn, testing::t0()).unwrap(), 0);
    });
}

#[test]
fn a_well_known_name_takes_its_category_by_rule_and_never_against_its_direction() {
    let categories = vec![
        (1, "Lebensmittel".to_owned(), "out".to_owned()),
        (2, "Sparen und Anlegen".to_owned(), "out".to_owned()),
        (3, "Restaurant und Café".to_owned(), "out".to_owned()),
    ];
    assert_eq!(
        by_rule("REWE Beispielmarkt", false, &categories),
        Some(Some(1))
    );
    assert_eq!(
        by_rule("VISA BEISPIEL BURGER KING", false, &categories),
        Some(Some(3))
    );
    assert_eq!(
        by_rule("Kleingeld Beispiel - Sparen", false, &categories),
        Some(Some(2))
    );
    assert_eq!(
        by_rule("Kleingeld Beispiel - Sparen", true, &categories),
        Some(None),
        "saved money that comes in has no category, and the model is not asked"
    );
    assert_eq!(
        by_rule("Beispiel Stadtwerke", false, &categories),
        None,
        "the model decides"
    );
    assert_eq!(
        by_rule("Karewe Beispiel", false, &categories),
        None,
        "only at the start of a word"
    );
}

#[test]
fn a_card_settlement_has_no_category_and_a_fee_beside_a_purchase_is_the_banks() {
    // Invented purposes in the shape the owner's banks print (#105).
    let settlement = "MASTERCARD Abrechnung EREF: KKM0000000 MREF: DZ0000";
    assert_eq!(
        crate::parties::payee_of("Beispielbank eG", settlement).as_deref(),
        Some(crate::parties::CARD_SETTLEMENT)
    );
    let fee = "VISA 4000 XXXX XXXX 0000 AUSLANDSEINSATZENTGELT VISA CARD (DEBITKARTE)";
    assert_eq!(
        crate::parties::payee_of("VISA BEISPIEL TANKSTELLE", fee).as_deref(),
        Some(crate::parties::BANK_FEE)
    );
    assert_eq!(
        crate::parties::payee_of(
            "VISA BEISPIEL TANKSTELLE",
            "NR XXXX 0000 PRAHA CZ KURS 0.0413411 KAUFUMSATZ"
        ),
        None,
        "the purchase stays with the shop"
    );
    let categories = vec![
        (1, "Bankgebühren".to_owned(), "out".to_owned()),
        (2, "Auto und Tanken".to_owned(), "out".to_owned()),
    ];
    assert_eq!(
        by_rule(crate::parties::CARD_SETTLEMENT, false, &categories),
        Some(None)
    );
    assert_eq!(
        by_rule(crate::parties::BANK_FEE, false, &categories),
        Some(Some(1))
    );
    assert!(!looks_like_fees(
        "VISA BEISPIEL TANKSTELLE",
        &["NR XXXX 0000 PRAHA CZ KURS 0.04 KAUFUMSATZ".to_owned()]
    ));
    assert!(looks_like_fees("Beispielbank eG", &[]));
}

#[test]
fn the_models_fee_for_a_shop_paid_by_card_is_asked_again_and_never_kept() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let shop = party_with_bookings(
            conn,
            "VISA BEISPIEL MAUT",
            -4_000,
            &["2026-08-01", "2026-08-15"],
            "NR XXXX 0000 PRAHA CZ KURS 0.0413411 KAUFUMSATZ",
        );
        let bank = party_with_bookings(
            conn,
            "Beispielbank eG",
            -500,
            &["2026-08-01"],
            "Kontoführungsentgelt August",
        );
        let fees: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Bankgebühren'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        for party in [shop, bank] {
            conn.execute("UPDATE parties SET category_id = ?2, category_by = 'model', category_asked_at = 'x' WHERE id = ?1", params![party, fees]).unwrap();
        }
        assert_eq!(rules_over_model(conn).unwrap(), 1, "only the shop");
        let (category, asked): (Option<i64>, Option<String>) = conn
            .query_row(
                "SELECT category_id, category_asked_at FROM parties WHERE id = ?1",
                [shop],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!((category, asked), (None, None), "asked again");
        assert_eq!(rules_over_model(conn).unwrap(), 0, "once");
    });
    // Asked again, a model that still answers the fee is not followed.
    let model = Scripted::new(vec![answer("Bankgebühren")]);
    assert_eq!(pass(&archive, &model, 40), Some(1));
    with_conn(&archive, |conn| {
        let category: Option<i64> = conn
            .query_row(
                "SELECT category_id FROM parties WHERE name = 'VISA BEISPIEL MAUT'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(category, None);
    });
}

fn category_of_party(conn: &Connection, party: i64) -> (Option<String>, Option<String>, bool) {
    conn.query_row(
        "SELECT c.name, p.category_by, p.category_asked_at IS NOT NULL FROM parties p LEFT JOIN categories c ON c.id = p.category_id WHERE p.id = ?1",
        [party],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .unwrap()
}

#[test]
fn general_words_of_a_trade_give_shops_their_category() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let categories = categories(conn).unwrap();
        let rule = |name: &str| -> Option<String> {
            by_rule(name, false, &categories).map(|chosen| {
                categories
                    .iter()
                    .find(|(id, _, _)| Some(*id) == chosen)
                    .map_or("keine".to_owned(), |(_, name, _)| name.clone())
            })
        };
        // Invented shops in the shapes a bank prints them (#111).
        for (name, wanted) in [
            ("VISA BEISPIEL GASTRO GMBH I.HS.", "Restaurant und Café"),
            ("VISA BEISPIELHOF GASTRO", "Restaurant und Café"),
            ("VISA BRAUHAUS ZUM BEISPIEL", "Restaurant und Café"),
            ("VISA BEISPIELSTADT SUED RASTS", "Restaurant und Café"),
            ("Raststätte Beispielberg", "Restaurant und Café"),
            ("Beispiel Bar", "Restaurant und Café"),
            ("VISA SPC*BEISPIEL CONFISERIE", "Lebensmittel"),
            ("P+C SAGT DANKE", "Kleidung"),
            ("VISA PEEK & CLOPPENBURG", "Kleidung"),
            ("VISA TK MAXX", "Kleidung"),
            ("OBI SAGT DANKE", "Drogerie und Haushalt"),
            ("AMAZON PAYMENTS EUROPE S.C.A.", "Einkäufe und Elektronik"),
            ("AMAZON DIGITAL GERMANY", "Abos und Medien"),
            ("VISA APPLE.COM BILL", "Abos und Medien"),
            ("VISA APPLE.COM DE", "Einkäufe und Elektronik"),
            ("Galaxus Deutschland GmbH", "Einkäufe und Elektronik"),
            ("MMS E-Commerce GmbH", "Einkäufe und Elektronik"),
            ("www.stea mpowered.com", "Freizeit und Hobby"),
            ("DPP - jizdne", "Bus und Bahn"),
            ("BEISPIEL ASIA SHOP", "Lebensmittel"),
            ("WH Smith Beispielbahnhof", "Abos und Medien"),
            ("ALDI TALK Beispiel", "Internet und Telefon"),
            (
                "Bose Gesellschaft mit beschrankter Haf tung",
                "Einkäufe und Elektronik",
            ),
            ("Geldautomat Beispielbank", "Bargeld"),
        ] {
            assert_eq!(rule(name).as_deref(), Some(wanted), "{name}");
        }
        for name in [
            "Beispiel Gastroenterologie",
            "Barbara Beispiel",
            "Rastatt Beispiel",
            "Max Schuhmacher",
            "Beispiel Stadtwerke",
        ] {
            assert_eq!(rule(name), None, "{name}: the model decides");
        }
    });
}

#[test]
fn amazon_payments_is_amazons_shop_and_amazon_pay_a_payment_service() {
    assert!(!payment_service("AMAZON PAYMENTS EUROPE S.C.A."));
    assert!(payment_service("Amazon Pay"));
    assert!(payment_service("AMAZON PAY Beispiel"));
    assert!(payment_service("PayPal (Europe) S.a r.l. et Cie, S.C.A."));
}

#[test]
fn a_cash_machine_under_the_banks_name_is_cash_by_its_purposes_and_direction() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    let machine = with_conn(&archive, |conn| {
        let account = crate::statements::account_of(
            conn,
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            testing::t0(),
        )
        .unwrap();
        let add = |party: i64, cents: i64, kind: &str, purpose: &str| {
            conn.execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, '2026-03-02', ?2, ?3, ?4, ?5)",
                params![account, cents, kind, purpose, party],
            )
            .unwrap();
        };
        let party = |name: &str| {
            crate::parties::party_of(conn, name, None, testing::t0())
                .unwrap()
                .unwrap()
        };
        let machine = party("BEISPIELBANK");
        add(
            machine,
            -10_000,
            "Auszahlung girocard",
            "GAA Hauptstelle (rechts)/Beispielstadt/DE 01.04.2026/19:36 girocard GA",
        );
        add(
            machine,
            -5_000,
            "Auszahlung girocard",
            "GAA Beispiel-Galerie/Beispielstadt/DE 02.04.2026/13:29 girocard GA 3",
        );
        add(
            machine,
            2_000,
            "Einzahlung",
            "GAA Hauptstelle Recycler/Beispielstadt/DE 03.04.2026/10:38 girocard GA",
        );
        add(machine, -500, "Lastschrift", "Beispiel");
        let deposits = party("Andere Beispielbank");
        add(deposits, 10_000, "Einzahlung", "Bargeldeinzahlung Filiale");
        add(deposits, 10_000, "Einzahlung", "Bargeldeinzahlung Filiale");
        add(deposits, -5_000, "Auszahlung", "Bargeldauszahlung Filiale");
        let shop = party("Beispiel Laden");
        add(shop, -500, "Lastschrift", "Einkauf");
        add(shop, -500, "Lastschrift", "Bargeldauszahlung an der Kasse");
        add(shop, -500, "Lastschrift", "Einkauf");
        assert!(cash_machine(conn, machine).unwrap());
        assert!(
            !cash_machine(conn, shop).unwrap(),
            "only when most bookings name one"
        );
        let categories = categories(conn).unwrap();
        let cash: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Bargeld'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            rule_of(conn, machine, "BEISPIELBANK", false, &categories).unwrap(),
            Some(Some(cash))
        );
        assert_eq!(
            rule_of(conn, deposits, "Andere Beispielbank", true, &categories).unwrap(),
            Some(None),
            "more deposits than withdrawals: no category"
        );
        assert_eq!(
            rule_of(conn, shop, "Beispiel Laden", false, &categories).unwrap(),
            None
        );
        machine
    });
    // The pass gives the machine its category without asking the model, only the shop is asked.
    let model = Scripted::new(vec![answer("keine")]);
    assert_eq!(pass(&archive, &model, 40), Some(3));
    assert_eq!(model.prompts.lock().unwrap().len(), 1);
    with_conn(&archive, |conn| {
        assert_eq!(
            category_of_party(conn, machine),
            (Some("Bargeld".into()), Some("model".into()), true)
        );
    });
}

#[test]
fn the_rules_reach_parties_the_model_answered_none_for_and_never_the_owners() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let card = |conn: &Connection, name: &str| {
            party_with_bookings(conn, name, -1_200, &["2026-03-02"], "Kartenzahlung")
        };
        let none = card(conn, "VISA BEISPIEL BISTRO");
        let owners = card(conn, "VISA ANDERES BISTRO");
        let unknown = card(conn, "Beispiel Werkstatt");
        let never_asked = card(conn, "VISA DRITTES BISTRO");
        for party in [none, unknown] {
            keep(conn, party, None, testing::t0()).unwrap();
        }
        conn.execute(
            "UPDATE parties SET category_by = 'owner', category_asked_at = 'x' WHERE id = ?1",
            [owners],
        )
        .unwrap();
        assert_eq!(rules_over_model(conn).unwrap(), 1);
        assert_eq!(
            category_of_party(conn, none),
            (
                Some("Restaurant und Café".into()),
                Some("model".into()),
                true
            )
        );
        assert_eq!(
            category_of_party(conn, owners),
            (None, Some("owner".into()), true)
        );
        assert_eq!(category_of_party(conn, unknown), (None, None, true));
        assert_eq!(
            category_of_party(conn, never_asked),
            (None, None, false),
            "the pass decides"
        );
        assert_eq!(rules_over_model(conn).unwrap(), 0, "once");
    });
}

#[test]
fn a_party_answered_none_is_asked_once_again_and_never_the_owners() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    let unknown = with_conn(&archive, |conn| {
        let unknown = party_with_bookings(
            conn,
            "VISA BEISPIEL HAUS",
            -1_200,
            &["2026-03-02"],
            "Kartenzahlung",
        );
        let owners = party_with_bookings(
            conn,
            "VISA ANDERES HAUS",
            -1_200,
            &["2026-03-02"],
            "Kartenzahlung",
        );
        let known = party_with_bookings(
            conn,
            crate::parties::CARD_SETTLEMENT,
            -9_000,
            &["2026-03-02"],
            "MASTERCARD Abrechnung",
        );
        let service = party_with_bookings(
            conn,
            "PayPal Europe",
            -1_200,
            &["2026-03-02"],
            "Ihr Einkauf bei",
        );
        let moved = party_with_bookings(
            conn,
            "Beispiel Tagesgeld",
            -1_200,
            &["2026-03-02"],
            "Umbuchung",
        );
        let booking: i64 = conn
            .query_row(
                "SELECT id FROM bookings WHERE party_id = ?1",
                [moved],
                |row| row.get(0),
            )
            .unwrap();
        conn.execute(
            "INSERT INTO booking_pairs (out_booking, rule, inputs, decided_at) VALUES (?1, 'move', '{}', 'x')",
            [booking],
        )
        .unwrap();
        for party in [unknown, known, service, moved] {
            keep(conn, party, None, testing::t0()).unwrap();
        }
        conn.execute(
            "UPDATE parties SET category_by = 'owner', category_asked_at = 'x' WHERE id = ?1",
            [owners],
        )
        .unwrap();
        assert_eq!(
            ask_again_once(conn).unwrap(),
            1,
            "only the shop no rule knows"
        );
        assert_eq!(category_of_party(conn, unknown), (None, None, false));
        assert_eq!(
            category_of_party(conn, owners),
            (None, Some("owner".into()), true)
        );
        assert!(category_of_party(conn, known).2, "a rule knows it");
        assert!(category_of_party(conn, service).2, "a payment service");
        assert!(
            category_of_party(conn, moved).2,
            "only moves between own accounts"
        );
        unknown
    });
    let model = Scripted::new(vec![answer("Freizeit und Hobby")]);
    assert_eq!(pass(&archive, &model, 40), Some(1));
    with_conn(&archive, |conn| {
        assert_eq!(
            category_of_party(conn, unknown),
            (
                Some("Freizeit und Hobby".into()),
                Some("model".into()),
                true
            )
        );
        conn.execute(
            "UPDATE parties SET category_id = NULL, category_by = NULL WHERE id = ?1",
            [unknown],
        )
        .unwrap();
        assert_eq!(ask_again_once(conn).unwrap(), 0, "once per archive");
    });
}

#[test]
fn the_model_is_told_the_shops_name_without_the_card_word() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let shop = party_with_bookings(
            conn,
            "VISA BEISPIEL HAUS 01234",
            -1_200,
            &["2026-03-02"],
            "Kartenzahlung",
        );
        let person = party_with_bookings(conn, "Max Muster", -1_200, &["2026-03-02"], "Danke");
        let categories = categories(conn).unwrap();
        let text = prompt(&context_of(conn, shop).unwrap(), &categories);
        assert!(text.contains("\nPartei: BEISPIEL HAUS\n"), "{text}");
        assert!(text.contains("Mit Karte bezahlt"), "{text}");
        let text = prompt(&context_of(conn, person).unwrap(), &categories);
        assert!(text.contains("\nPartei: Max Muster\n"), "{text}");
        assert!(!text.contains("Mit Karte bezahlt"), "{text}");
    });
    assert!(SYSTEM.contains("am nächsten liegt"));
    assert!(SYSTEM.contains("Antworte keine nur für eine Privatperson"));
}

#[test]
fn a_shop_at_the_till_of_a_payment_service_is_the_payee() {
    // Invented purposes in the shapes the owner's bank prints (#111).
    assert_eq!(
        crate::parties::payee_of(
            "Adyen N.V.",
            "Beispiel Bar/Beispielstr. 44-56/Koeln/DE 02.04.2026 um 01:06:50 Uhr 51718776/004415/ECTL/ 37062600/0000000000/2/1229 REF"
        )
        .as_deref(),
        Some("Beispiel Bar")
    );
    assert_eq!(
        crate::parties::payee_of(
            "Adyen N.V.",
            "BEISPIEL SAGT DANKE/Beispiel Markt GmbH Co. KG/Beisp 10.02.2025 um 20:16:16 Uhr 50770353/008276/ECTL/"
        )
        .as_deref(),
        Some("BEISPIEL SAGT DANKE")
    );
    assert_eq!(
        crate::parties::payee_of(
            "Adyen N.V.",
            "CPKN8HMN932WRP52 BEISPIEL GIROPAY0027801979F0000WQC8X TAN:000000"
        ),
        None,
        "no till, no payee"
    );
    assert_eq!(
        crate::parties::payee_of("VISA PAYPAL *BEISPIEL LADEN", "NR XXXX 0000 KAUFUMSATZ")
            .as_deref(),
        Some("BEISPIEL LADEN")
    );
    assert_eq!(
        crate::parties::payee_of(
            "Beispiel Bar",
            "Beispiel Bar/Beispielstr. 1/Koeln/DE 02.04.2026 um 01:06:50 Uhr"
        ),
        None,
        "only a payment service"
    );
}

#[test]
fn a_booking_of_paypal_without_its_payee_takes_the_seller_of_its_linked_document() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let paypal = crate::parties::party_of(conn, "PayPal Europe", None, testing::t0())
            .unwrap()
            .unwrap();
        let account = crate::statements::account_of(
            conn,
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            testing::t0(),
        )
        .unwrap();
        let booking = |cents: i64| -> i64 {
            conn.execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, '2026-03-02', ?2, 'Lastschrift', 'PayPal Europe', 'PP.1234.PP . , Ihr Einkauf bei EREF: 1', ?3)",
                params![account, cents, paypal],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let mut number = 0_u8;
        let mut document = |kind: &str, sender: &str, booking: i64| -> i64 {
            number += 1;
            let party = crate::parties::party_of(conn, sender, None, testing::t0())
                .unwrap()
                .unwrap();
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state, party_id)
                 VALUES (?1, 'pdf', ?2, 'd.pdf', 1, 'dialog', 'x', 'filed', ?3)",
                params![format!("{number:064x}"), kind, party],
            )
            .unwrap();
            let id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, -999, 'link.amount-name:1', '{}', 'x')",
                params![id, booking],
            )
            .unwrap();
            id
        };
        let alone = booking(-999);
        document("receipt", "Beispiel Musik", alone);
        let paired = booking(-1_999);
        let receipt = document("receipt", "Beispiel Kino Mail", paired);
        let invoice = document("invoice", "Beispiel Kino GmbH", paired);
        conn.execute(
            "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, 'receipt.seller-invoice:1', 'x')",
            params![receipt, invoice],
        )
        .unwrap();
        let two = booking(-2_999);
        document("invoice", "Beispiel Laden", two);
        document("invoice", "Anderer Laden", two);
        let own = booking(-3_999);
        document("receipt", "Beispiel Musik", own);
        conn.execute(
            "UPDATE bookings SET category_id = (SELECT id FROM categories WHERE name = 'Kinder') WHERE id = ?1",
            [own],
        )
        .unwrap();
        let unlinked = booking(-4_999);
        assert_eq!(crate::parties::payees_by_documents(conn).unwrap(), 2);
        let party_of = |booking: i64| -> String {
            conn.query_row(
                "SELECT p.name FROM bookings b JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
                [booking],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(party_of(alone), "Beispiel Musik");
        assert_eq!(party_of(paired), "Beispiel Kino", "the seller's invoice");
        assert_eq!(party_of(two), "PayPal Europe", "two sellers: none");
        assert_eq!(party_of(own), "PayPal Europe", "a category of its own");
        assert_eq!(party_of(unlinked), "PayPal Europe");
        assert_eq!(crate::parties::payees_by_documents(conn).unwrap(), 0);
    });
}

#[test]
fn a_card_processor_is_a_payment_service_and_the_shop_its_payee() {
    // Invented purposes in the shapes a bank prints a card payment at a till (#116).
    for (other_side, purpose, wanted) in [
        (
            "DZ BANK AG",
            "Beispiel Shop B.V./BEISPIELSTADT/NL/1 30.01.2026 / 12:31 OrtszeitCICC/FPIN 00000",
            "Beispiel Shop B.V.",
        ),
        (
            "PAYONE GmbH",
            "BEISPIEL KUECHE/Beispielweg 3/Beispielstadt/DE 10.07.2026 um 18:17:33 Uhr 00000000/000000/EC",
            "BEISPIEL KUECHE",
        ),
        (
            "Lastschrift aus Kartenzahlung",
            "BEISPIEL KUECHE/BEISPIELSTADT/DE 30.12.2025 um 19:33:33 Uhr 00000000/000000/ECTL/NPIN",
            "BEISPIEL KUECHE",
        ),
    ] {
        assert!(payment_service(other_side), "{other_side}");
        assert_eq!(
            crate::parties::payee_of(other_side, purpose).as_deref(),
            Some(wanted),
            "{other_side}"
        );
    }
    assert_eq!(
        crate::parties::payee_of("DZ BANK AG", "Beispiel Shop 30.01.2026 / 12:31 Ortszeit"),
        None,
        "no till, no payee"
    );
}

#[test]
fn rules_find_a_word_spelled_without_umlauts_or_torn_by_a_space() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let categories = categories(conn).unwrap();
        let rule = |name: &str| -> Option<String> {
            by_rule(name, false, &categories).map(|chosen| {
                categories
                    .iter()
                    .find(|(id, _, _)| Some(*id) == chosen)
                    .map_or("keine".to_owned(), |(_, name, _)| name.clone())
            })
        };
        // Invented names (#116).
        for (name, wanted) in [
            ("Beispiel Dueruem", "Restaurant und Café"),
            ("VISA RAMEN BEISPIEL", "Restaurant und Café"),
            ("Beispiel Union Filmp alast GmbH", "Freizeit und Hobby"),
            ("BEISPIELAPOTHEKE", "Gesundheit und Apotheke"),
            ("0123 BEISPIEL FRISCHECENTER", "Lebensmittel"),
            ("VISA BEISPIEL BUEROMOEBEL", "Drogerie und Haushalt"),
            ("Uber Payments BV", "Bus und Bahn"),
            ("Uber Eats Beispiel", "Restaurant und Café"),
            ("Beispiel Verlag GmbH", "Bildung"),
            ("VISA BEISPIEL HOTEL", "Reisen und Urlaub"),
        ] {
            assert_eq!(rule(name).as_deref(), Some(wanted), "{name}");
        }
        for name in ["Beispielbar", "Max Burger", "Erika Hertz", "Beispiel Grill"] {
            assert_eq!(rule(name), None, "{name}: the model decides");
        }
    });
}

#[test]
fn a_payment_service_loses_the_category_the_model_gave_it() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let processor = party_with_bookings(
            conn,
            "DZ BANK",
            -4_000,
            &["2026-08-01"],
            "Beispiel ohne Kasse",
        );
        let other: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Sonstige Ausgaben'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        conn.execute("UPDATE parties SET category_id = ?2, category_by = 'model', category_asked_at = 'x' WHERE id = ?1", params![processor, other]).unwrap();
        assert_eq!(rules_over_model(conn).unwrap(), 1);
        assert_eq!(
            category_of_party(conn, processor),
            (None, None, true),
            "asked, none"
        );
        assert_eq!(rules_over_model(conn).unwrap(), 0, "once");
    });
}

#[test]
fn a_party_the_model_put_in_other_spending_is_asked_once_again_and_never_the_owners() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        let other: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Sonstige Ausgaben'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let cinema = party_with_bookings(
            conn,
            "BEISPIEL ERLEBNISWELT",
            -1_200,
            &["2026-08-01"],
            "Karten",
        );
        let shop = party_with_bookings(
            conn,
            "AMAZON EU S.A R.L.",
            -2_000,
            &["2026-08-02"],
            "Bestellung",
        );
        let owners = party_with_bookings(conn, "Beispiel Laden", -900, &["2026-08-03"], "Einkauf");
        for (party, by) in [(cinema, "model"), (shop, "model"), (owners, "owner")] {
            conn.execute(
                "UPDATE parties SET category_id = ?2, category_by = ?3, category_asked_at = 'x' WHERE id = ?1",
                params![party, other, by],
            )
            .unwrap();
        }
        assert_eq!(
            ask_other_again_once(conn).unwrap(),
            1,
            "only the shop no rule knows"
        );
        assert_eq!(
            category_of_party(conn, cinema),
            (None, None, false),
            "waits to be asked"
        );
        assert_eq!(
            category_of_party(conn, shop).0.as_deref(),
            Some("Sonstige Ausgaben"),
            "a rule knows it"
        );
        assert_eq!(category_of_party(conn, owners).1.as_deref(), Some("owner"));
        conn.execute(
            "UPDATE parties SET category_id = ?2, category_by = 'model', category_asked_at = 'x' WHERE id = ?1",
            params![cinema, other],
        )
        .unwrap();
        assert_eq!(ask_other_again_once(conn).unwrap(), 0, "once per archive");
    });
}

#[test]
fn other_spending_is_the_models_last_choice() {
    assert!(SYSTEM.contains("Sonstige Ausgaben ist die letzte Wahl"));
    assert!(SYSTEM.contains("ist Einkäufe und Elektronik"));
    assert!(!hint("Sonstige Ausgaben").contains("Amazon"));
    assert!(SYSTEM.contains("nie für ein Restaurant"));
}

#[test]
fn a_renamed_category_keeps_its_rules_and_a_removed_one_gives_no_verdict() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        crate::parties::seed_categories(conn).unwrap();
        let party = party_with_bookings(conn, "REWE Beispielmarkt", -2_450, &["2026-01-05"], "");
        let food: i64 = conn
            .query_row(
                "SELECT id FROM categories WHERE name = 'Lebensmittel'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        crate::parties::rename_category(conn, food, "Supermarkt").unwrap();
        conn.execute(
            "UPDATE parties SET category_id = ?2, category_by = 'model', category_asked_at = 'x' WHERE id = ?1",
            params![party, food],
        )
        .unwrap();
        rules_over_model(conn).unwrap();
        let kept: Option<i64> = conn
            .query_row(
                "SELECT category_id FROM parties WHERE id = ?1",
                [party],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, Some(food), "the rule still knows it (#147)");
    });
    let categories = vec![(1, "Sparen und Anlegen".to_owned(), "out".to_owned())];
    assert_eq!(
        by_rule("REWE Beispielmarkt", false, &categories),
        None,
        "its category went: no verdict, the model is asked"
    );
}

#[test]
fn an_error_of_the_model_is_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
    });
    let broken = Scripted::new(vec![Err(ModelError::BadAnswer("500".into()))]);
    assert_eq!(pass(&archive, &broken, 40), None, "it waits (#147)");
    let asked: Option<String> = with_conn(&archive, |conn| {
        conn.query_row("SELECT category_asked_at FROM parties", [], |row| {
            row.get(0)
        })
        .unwrap()
    });
    assert_eq!(asked, None, "and is asked again");
    assert!(ModelError::Busy(503).should_wait());
}

#[test]
fn a_word_of_the_rules_that_is_also_a_name_counts_only_whole() {
    let categories = vec![
        (1, "Lebensmittel".to_owned(), "out".to_owned()),
        (2, "Essen bestellt".to_owned(), "out".to_owned()),
    ];
    assert_eq!(
        by_rule("Martina Aldinger", false, &categories),
        None,
        "#147"
    );
    assert_eq!(
        by_rule("ALDI-SUED Beispielstadt", false, &categories),
        Some(Some(1))
    );
    assert_eq!(by_rule("Beispiel Wolters", false, &categories), None);
    assert!(!payment_service("Beispiel Kamollie"), "never inside a word");
    assert!(payment_service("Mollie B.V."));
}
