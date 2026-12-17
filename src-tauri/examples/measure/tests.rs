use super::*;

fn args(words: &[&str]) -> Args {
    Args(
        std::iter::once("measure")
            .chain(words.iter().copied())
            .map(String::from)
            .collect(),
    )
}

/// An empty file standing in for a copy of the archive, and the folder that holds it.
fn copy_on_disk() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy.db");
    std::fs::write(&copy, b"").unwrap();
    let copy = copy.to_str().unwrap().to_owned();
    (dir, copy)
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
    let (_dir, copy) = copy_on_disk();
    let copy = copy.as_str();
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
fn a_depth_is_for_the_chat_and_unseen_questions_for_a_copy_alone() {
    assert!(refusal(&args(&["--reader", "kind", "--depth", "detailed"])).is_some());
    assert!(refusal(&args(&["--reader", "model", "--questions", "fragen.txt"])).is_some());
    assert_eq!(
        refusal(&args(&["--reader", "chat", "--depth", "fitting"])),
        None
    );
    assert!(
        refusal(&args(&["--reader", "chat", "--questions", "fragen.txt"])).is_some(),
        "unseen questions are asked on a copy of the owner's archive alone"
    );
    let (_dir, copy) = copy_on_disk();
    let copy = copy.as_str();
    let unseen = [
        "--reader",
        "chat",
        "--archive",
        copy,
        "--questions",
        "fragen.txt",
    ];
    assert_eq!(refusal(&args(&unseen)), None);
    assert!(refusal(&args(&[&unseen[..], &["--set", "satz.json"]].concat())).is_some());
}

#[test]
fn the_depth_is_read_from_its_word_and_knapp_without_it() {
    assert_eq!(args(&[]).depth(), DepthChosen::Brief);
    assert_eq!(
        args(&["--depth", "thorough"]).depth(),
        DepthChosen::Thorough
    );
    assert_eq!(args(&["--depth", "fitting"]).depth(), DepthChosen::Fitting);
}

#[test]
fn without_think_the_depth_chooses_the_thinking() {
    assert_eq!(args(&[]).think(), None);
}

/// A checkout with its `measurements/private/`, and a file of questions outside it.
fn checkout_and_questions() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let repository = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repository.path().join("measurements/private")).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let questions = outside.path().join("fragen.txt");
    std::fs::write(&questions, "Wie lief der Herbst?\n").unwrap();
    (repository, outside, questions)
}

#[test]
fn unseen_questions_are_asked_only_with_their_answers_kept_in_the_ignored_folder() {
    let (repository, _outside, questions) = checkout_and_questions();
    let root = repository.path();
    let measurements = root.join("measurements");
    assert_eq!(
        chat::unseen::refusal_of_places(&questions, &measurements, root),
        None
    );
    let elsewhere = root.join("measurements-mac");
    std::fs::create_dir_all(&elsewhere).unwrap();
    assert!(chat::unseen::refusal_of_places(&questions, &elsewhere, root).is_some());
    let kept = measurements.join("private/fragen.txt");
    std::fs::copy(&questions, &kept).unwrap();
    assert_eq!(
        chat::unseen::refusal_of_places(&kept, &measurements, root),
        None
    );
    let committed = root.join("fixtures-fragen.txt");
    std::fs::copy(&questions, &committed).unwrap();
    assert!(
        chat::unseen::refusal_of_places(&committed, &measurements, root).is_some(),
        "a file of questions in the repository outside measurements/private/ would be committed"
    );
    assert!(
        chat::unseen::refusal_of_places(&root.join("fehlt.txt"), &measurements, root).is_some()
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
    let (_dir, copy) = copy_on_disk();
    let copy = copy.as_str();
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
