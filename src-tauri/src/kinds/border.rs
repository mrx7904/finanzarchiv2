use super::Kind;

#[test]
fn the_kind_crosses_the_border_as_the_code_it_is_stored_as() {
    let codes = [
        "invoice",
        "payslip",
        "receipt",
        "statement",
        "payroll",
        "delivery",
        "notice",
        "contract",
        "other",
        "unknown",
    ];
    for (kind, code) in Kind::ALL.into_iter().zip(codes) {
        assert_eq!(kind.code(), code);
        assert_eq!(serde_json::to_value(kind).unwrap(), code);
        assert_eq!(serde_json::from_value::<Kind>(code.into()).unwrap(), kind);
    }
}

#[test]
fn a_kind_this_version_does_not_know_is_read_as_unknown() {
    assert_eq!(Kind::from_code("something new"), Kind::Unknown);
}
