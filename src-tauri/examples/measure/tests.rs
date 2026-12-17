use super::*;

fn args(words: &[&str]) -> Args {
    Args(
        std::iter::once("measure")
            .chain(words.iter().copied())
            .map(String::from)
            .collect(),
    )
}

#[test]
fn an_unknown_reader_is_refused_with_the_list_of_readers() {
    let refused = refusal(&args(&["--reader", "text-lyaer"])).unwrap_or_default();
    assert!(
        refused.contains("text-layer")
            && refused.contains("statements")
            && refused.contains("timing"),
        "{refused}"
    );
}

#[test]
fn a_copy_the_reader_has_no_measurement_of_is_refused() {
    assert!(refusal(&args(&["--reader", "text-layer", "--archive", "copy.db"])).is_some());
    assert!(refusal(&args(&["--reader", "e-invoice", "--archive", "copy.db"])).is_some());
    assert!(refusal(&args(&["--reader", "code", "--files", "folder"])).is_some());
    assert!(refusal(&args(&["--reader", "hints", "--files", "folder"])).is_some());
}

#[test]
fn the_flags_of_the_chat_are_refused_for_another_reader_and_the_held_out_set_for_a_copy() {
    assert!(refusal(&args(&["--reader", "kind", "--part", "1/2"])).is_some());
    assert!(refusal(&args(&["--reader", "text-layer", "--set", "satz.json"])).is_some());
    assert_eq!(
        refusal(&args(&[
            "--reader",
            "chat",
            "--part",
            "1/2",
            "--set",
            "satz.json"
        ])),
        None
    );
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy.db");
    std::fs::write(&copy, b"").unwrap();
    let copy = copy.to_str().unwrap();
    assert!(
        refusal(&args(&[
            "--reader",
            "chat",
            "--archive",
            copy,
            "--set",
            "satz.json"
        ]))
        .is_some()
    );
}

#[test]
fn a_copy_that_is_not_there_is_named_and_refused() {
    let refused = refusal(&args(&["--reader", "kind", "--archive", "fehlt/copy.db"]));
    assert_eq!(
        refused.as_deref(),
        Some("Die Kopie des Archivs fehlt/copy.db gibt es nicht")
    );
}

#[test]
fn a_copy_the_reader_measures_is_taken() {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy.db");
    std::fs::write(&copy, b"").unwrap();
    let copy = copy.to_str().unwrap();
    assert_eq!(refusal(&args(&[])), None);
    assert_eq!(
        refusal(&args(&["--reader", "kind", "--archive", copy])),
        None
    );
    assert_eq!(
        refusal(&args(&["--reader", "e-invoice", "--files", "folder"])),
        None
    );
    assert_eq!(
        refusal(&args(&[
            "--reader",
            "commands",
            "--archive",
            copy,
            "--files",
            "folder"
        ])),
        None
    );
}
