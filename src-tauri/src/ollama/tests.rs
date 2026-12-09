use super::*;
use std::net::TcpListener;

fn question(schema: &Value) -> Question<'_> {
    Question {
        system: "Lies.",
        prompt: "1: Rechnungsbetrag 11,90",
        schema,
        images: &[],
    }
}

#[test]
fn the_host_comes_from_ollama_host_and_nothing_else() {
    assert_eq!(
        base_url("127.0.0.1:11434").unwrap(),
        "http://127.0.0.1:11434"
    );
    assert_eq!(
        base_url("http://localhost:11434/").unwrap(),
        "http://localhost:11434"
    );
    assert_eq!(base_url("0.0.0.0").unwrap(), "http://127.0.0.1:11434");
    assert_eq!(base_url("[::1]:8080").unwrap(), "http://[::1]:8080");
    for refused in [
        "https://ollama.example:443",
        "ftp://127.0.0.1",
        "http://127.0.0.1:11434/api",
        "http://user@127.0.0.1",
        "",
        "127.0.0.1:11434?x=1",
    ] {
        assert!(base_url(refused).is_err(), "{refused:?}");
    }
}

#[test]
fn a_question_goes_to_the_chat_of_the_configured_host_with_its_schema() {
    let (address, requests) = crate::testing::fake_server(crate::testing::http_response(
        "200 OK",
        "",
        r#"{"message":{"role":"assistant","content":"{\"gross\":{\"printed\":\"11,90\",\"line\":1}}"},"done":true}"#,
    ));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let schema = json!({ "type": "object" });
    let answer = model.ask(&question(&schema)).unwrap();
    assert!(answer.contains("11,90"));
    let request = requests.recv().unwrap();
    assert!(request.starts_with("POST /api/chat "), "{request}");
    assert!(request.to_lowercase().contains(&format!("host: {address}")));
    let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["model"], "beispiel:1b");
    assert_eq!(body["format"], schema);
    assert_eq!(body["stream"], false);
    assert_eq!(body["think"], false);
    assert_eq!(body["keep_alive"], KEEP_ALIVE);
    assert_eq!(body["options"]["temperature"], 0);
}

#[test]
fn an_answer_tells_its_tokens_and_a_loaded_model_its_context_length() {
    // One answer for the chat and for `/api/ps`, where the model stands as loaded.
    let (address, _requests) = crate::testing::fake_server(crate::testing::http_response(
        "200 OK",
        "",
        r#"{"message":{"role":"assistant","content":"{}"},"prompt_eval_count":812,"eval_count":40,"models":[{"name":"beispiel:1b","size_vram":1,"context_length":4096}]}"#,
    ));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let schema = json!({});
    let (answer, tokens) = model.ask_counting(&question(&schema), KEEP_ALIVE);
    assert_eq!(answer.unwrap(), "{}");
    assert_eq!(
        tokens,
        Tokens {
            prompt: 812,
            answer: 40
        }
    );
    assert_eq!(model.context_length(), Some(4096));
}

#[test]
fn at_work_the_model_is_kept_and_gets_its_short_time_back_when_the_work_ends() {
    // One answer for the chat and for `/api/ps`, where the model stands as loaded.
    let (address, requests) = crate::testing::fake_server(crate::testing::http_response(
        "200 OK",
        "",
        r#"{"message":{"role":"assistant","content":"{}"},"models":[{"name":"beispiel:1b","size_vram":1}]}"#,
    ));
    let chosen: Arc<dyn LocalModel> = Arc::new(Chosen::new(
        Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap(),
    ));
    let schema = json!({});
    let body_of = |request: &str| -> Value {
        serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap()
    };
    chosen.ask(&question(&schema)).unwrap();
    assert_eq!(body_of(&requests.recv().unwrap())["keep_alive"], KEEP_ALIVE);

    let work = at_work(Some(&chosen));
    let other = at_work(Some(&chosen));
    chosen.ask(&question(&schema)).unwrap();
    assert_eq!(
        body_of(&requests.recv().unwrap())["keep_alive"],
        KEEP_AT_WORK
    );
    drop(other);
    assert!(
        requests.recv_timeout(Duration::from_millis(300)).is_err(),
        "other work still holds the model"
    );
    drop(work);
    let loaded = requests.recv().unwrap();
    assert!(loaded.starts_with("GET /api/ps "), "{loaded}");
    let settled = requests.recv().unwrap();
    assert!(settled.starts_with("POST /api/generate "), "{settled}");
    let body = body_of(&settled);
    assert_eq!(body["keep_alive"], KEEP_ALIVE);
    assert_eq!(body["model"], "beispiel:1b");
    assert!(body.get("prompt").is_none(), "nothing is asked");

    // Work during which nothing was asked leaves the model alone.
    drop(at_work(Some(&chosen)));
    assert!(requests.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_redirect_to_another_host_is_never_followed() {
    let (elsewhere, visits) =
        crate::testing::fake_server(crate::testing::http_response("200 OK", "", "{}"));
    let (address, _) = crate::testing::fake_server(crate::testing::http_response(
        "307 Temporary Redirect",
        &format!("Location: http://{elsewhere}/api/chat\r\n"),
        "{}",
    ));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let schema = json!({});
    assert!(matches!(
        model.ask(&question(&schema)),
        Err(ModelError::BadAnswer(_))
    ));
    assert!(
        visits.recv_timeout(Duration::from_millis(300)).is_err(),
        "the other host was called"
    );
}

#[test]
fn a_missing_ollama_a_missing_model_and_a_slow_answer_say_why() {
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = closed.local_addr().unwrap().to_string();
    drop(closed);
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let schema = json!({});
    let error = model.ask(&question(&schema)).unwrap_err();
    assert!(matches!(error, ModelError::Unreachable(_)), "{error:?}");
    assert!(error.should_wait());
    assert!(error.to_string().contains("Ollama"));

    let (address, _) = crate::testing::fake_server(crate::testing::http_response(
        "404 Not Found",
        "",
        r#"{"error":"model 'beispiel:1b' not found"}"#,
    ));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    assert_eq!(
        model.ask(&question(&schema)),
        Err(ModelError::NotInstalled("beispiel:1b".into()))
    );

    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap().to_string();
    let held = std::thread::spawn(move || {
        let connection = silent.accept();
        std::thread::sleep(Duration::from_millis(1500));
        drop(connection);
    });
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_millis(400)).unwrap();
    assert_eq!(model.ask(&question(&schema)), Err(ModelError::Timeout));
    held.join().unwrap();
}
