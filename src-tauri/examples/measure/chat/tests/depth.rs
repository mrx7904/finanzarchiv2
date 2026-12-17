//! A run at a depth: each question asked at the depth it resolves to, and the file of the run named by it.

use finanzarchiv2_lib::chat::Depth;

use super::*;

/// A question of the chain at `text`, written for the test.
fn asking(id: &str, text: &str) -> Question {
    Question {
        id: id.into(),
        kind: Kind::FollowUp.code().into(),
        text: text.into(),
        expected: Expected::Nothing,
        needs: Vec::new(),
    }
}

/// The records of `chain` asked at `depth` of a model that can think where `thinks`, and what each talk was told
/// first and how it was to think.
fn asked_at(depth: DepthChosen, chain: Chain, thinks: bool) -> (Vec<Record>, Vec<(String, Think)>) {
    let (_dir, path) = archive_of_bookings();
    let answers: Vec<String> = chain
        .iter()
        .flat_map(|_| [LOOKUP_OF_2026.to_owned(), answer_saying("Nichts.")])
        .collect();
    let played = Played::new(&answers.iter().map(String::as_str).collect::<Vec<_>>());
    let told = Mutex::new(Vec::new());
    let counted = Counted::new(|talk, _| {
        told.lock()
            .unwrap()
            .push((talk.messages[0].content.clone(), talk.think.clone()));
        played.answer(talk)
    })
    .thinking(thinks);
    let conn = chat::read_only(&path).unwrap();
    let run = Run {
        depth,
        ..run(MODEL_BUDGET)
    };
    let (records, _) = ask_all(&conn, &counted, &[chain], &run);
    drop(counted);
    (records, told.into_inner().unwrap())
}

fn depths(records: &[Record]) -> Vec<Option<Depth>> {
    records
        .iter()
        .map(|record| record.way.as_ref().and_then(|way| way.depth))
        .collect()
}

#[test]
fn a_run_at_a_depth_asks_each_question_at_the_depth_it_resolves_to() {
    let one = || vec![asking("test.eins", "Wie sah der Juni aus?")];
    let (_, brief) = asked_at(DepthChosen::Brief, one(), true);
    let (_, detailed) = asked_at(DepthChosen::Detailed, one(), true);
    assert_ne!(brief[0].0, detailed[0].0);
    let chain = vec![
        asking("test.ueberblick", "Wie sah der Juni aus?"),
        asking("test.nachfrage", "Und der Mai?"),
        asking("test.wert", "Wie viel ging im Mai an Miete weg?"),
    ];
    let (records, told) = asked_at(DepthChosen::Fitting, chain, true);
    assert_eq!(
        depths(&records),
        [
            Some(Depth::Detailed),
            Some(Depth::Detailed),
            Some(Depth::Brief)
        ]
    );
    assert_eq!(told.first().unwrap().0, detailed[0].0);
    assert_eq!(told.last().unwrap().0, brief[0].0);
}

#[test]
fn a_thorough_run_thinks_and_on_a_model_that_cannot_is_asked_in_detail() {
    let one = || vec![asking("test.eins", "Wie sah der Juni aus?")];
    let (records, told) = asked_at(DepthChosen::Thorough, one(), true);
    assert_eq!(depths(&records), [Some(Depth::Thorough)]);
    assert_eq!(told[0].1, Think::On);
    let (records, told) = asked_at(DepthChosen::Thorough, one(), false);
    assert_eq!(depths(&records), [Some(Depth::Detailed)]);
    assert_eq!(told[0].1, Think::Off);
}

/// The file a run on a copy where `copy`, else on the corpus, writes to, with `--set` where `held_out` and
/// `--questions` where `questions`.
fn file_of(copy: bool, run: &Run, held_out: bool, questions: bool) -> String {
    let source = if copy {
        Source::Archive(Path::new("kopie.db"))
    } else {
        Source::Corpus(Path::new("fixtures/chat"))
    };
    let measured = Measured {
        model_name: "qwen3.5:4b".into(),
        source,
        think: run.think.clone(),
        depth: run.depth,
        today: None,
        part: Part::parsed("1/2").unwrap(),
        held_out: held_out.then(|| PathBuf::from("satz.json")),
        questions: questions.then(|| PathBuf::from("fragen.txt")),
    };
    let path = result_path(&measured, copy, Path::new("m"), run);
    path.to_string_lossy().replace('\\', "/")
}

#[test]
fn the_file_of_a_run_names_a_depth_but_knapp_and_unseen_questions_go_to_private() {
    let (corpus, copy) = (false, true);
    let at = |depth: DepthChosen, think: Option<Think>| Run {
        depth,
        think,
        ..run(MODEL_BUDGET)
    };
    let brief = at(DepthChosen::Brief, None);
    assert_eq!(
        file_of(corpus, &brief, false, false),
        "m/synthetic-chat-qwen3.5-4b-part1of2.json",
        "the gate keeps its file"
    );
    assert_eq!(
        file_of(corpus, &brief, true, false),
        "m/synthetic-chat-held-out-qwen3.5-4b-part1of2.json"
    );
    assert_eq!(
        file_of(
            corpus,
            &at(DepthChosen::Detailed, Some(Think::Off)),
            false,
            false
        ),
        "m/synthetic-chat-qwen3.5-4b-detailed-part1of2.json"
    );
    assert_eq!(
        file_of(
            copy,
            &at(DepthChosen::Fitting, Some(Think::On)),
            false,
            false
        ),
        "m/private/chat-qwen3.5-4b-think-fitting-part1of2.json"
    );
    assert_eq!(
        file_of(copy, &brief, false, true),
        "m/private/chat-unseen-qwen3.5-4b-brief-part1of2.json"
    );
    assert_eq!(
        file_of(copy, &at(DepthChosen::Thorough, None), false, true),
        "m/private/chat-unseen-qwen3.5-4b-thorough-part1of2.json"
    );
}
