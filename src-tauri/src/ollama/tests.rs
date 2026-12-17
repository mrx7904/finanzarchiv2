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

/// A streamed answer of `/api/chat`: one chunk of each kind, then the end with its counts.
const STREAMED: &str = concat!(
    r#"{"message":{"role":"assistant","thinking":"Erst nachsehen."},"done":false}"#,
    "\n",
    r#"{"message":{"role":"assistant","content":"Ich sehe nach."},"done":false}"#,
    "\n",
    r#"{"message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"kontostand","arguments":{}}}]},"done":false}"#,
    "\n",
    r#"{"message":{"role":"assistant","content":""},"done":true,"prompt_eval_count":120,"eval_count":9}"#,
    "\n",
);

fn spec() -> ToolSpec {
    ToolSpec {
        name: "kontostand",
        description: "Der letzte Kontostand",
        parameters: json!({ "type": "object", "properties": {}, "required": [] }),
    }
}

#[test]
fn a_talk_carries_its_tools_its_thinking_and_its_context_and_each_chunk_is_heard() {
    let (address, requests) =
        crate::testing::fake_server(crate::testing::http_response("200 OK", "", STREAMED));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let messages = [
        Said::by(Role::System, "Antworte kurz."),
        Said::by(Role::User, "Wie viel ist auf dem Konto?"),
    ];
    let never = AtomicBool::new(false);
    let mut heard = Vec::new();
    let reply = model
        .talk(
            &Talk {
                messages: &messages,
                tools: &[spec()],
                think: &Think::On,
                sampling: Sampling::Repeatable,
                context: 16_384,
                stop: &never,
            },
            &mut |piece| heard.push(piece),
        )
        .unwrap();
    assert_eq!(reply.thinking, "Erst nachsehen.");
    assert_eq!(reply.text, "Ich sehe nach.");
    assert_eq!(reply.calls[0].name, "kontostand");
    assert_eq!(
        reply.tokens,
        Tokens {
            prompt: 120,
            answer: 9
        }
    );
    assert!(matches!(heard[0], Heard::Thinking(_)));
    assert!(matches!(heard[1], Heard::Text(_)));
    assert!(matches!(heard[2], Heard::Call(_)));
    // The context the model is loaded with is read first, from `/api/ps`.
    let request = requests
        .iter()
        .find(|request| request.starts_with("POST "))
        .unwrap();
    assert!(request.starts_with("POST /api/chat "), "{request}");
    let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["stream"], true);
    assert_eq!(body["think"], true);
    assert_eq!(body["options"]["num_ctx"], 16_384);
    assert_eq!(body["tools"][0]["function"]["name"], "kontostand");
    assert_eq!(body["messages"][0]["role"], "system");
    assert!(body.get("format").is_none(), "a talk has no schema");
}

#[test]
fn a_call_and_its_result_go_back_to_the_model_by_role() {
    let call = Call {
        name: "kontostand".into(),
        arguments: json!({}),
    };
    let messages = [
        Said::calls(vec![call]),
        Said::result("kontostand", "Girokonto: 1,00 €"),
    ];
    let never = AtomicBool::new(false);
    let body = talk::body(
        "beispiel:1b",
        &Talk {
            messages: &messages,
            tools: &[],
            think: &Think::Level("high".into()),
            sampling: Sampling::Repeatable,
            context: 8_192,
            stop: &never,
        },
        KEEP_ALIVE,
        8_192,
    );
    assert_eq!(
        body["messages"][0]["tool_calls"][0]["function"]["name"],
        "kontostand"
    );
    assert_eq!(body["messages"][1]["role"], "tool");
    assert_eq!(body["messages"][1]["tool_name"], "kontostand");
    assert_eq!(body["think"], "high");
    assert!(body.get("tools").is_none());
}

#[test]
fn a_talk_at_temperature_zero_sends_the_whole_body_it_always_sent() {
    let messages = [
        Said::by(Role::System, "Antworte kurz."),
        Said::by(Role::User, "Wie viel ist auf dem Konto?"),
    ];
    let never = AtomicBool::new(false);
    let body = talk::body(
        "beispiel:1b",
        &Talk {
            messages: &messages,
            tools: &[spec()],
            think: &Think::Off,
            sampling: Sampling::Repeatable,
            context: 20_480,
            stop: &never,
        },
        "5m",
        20_480,
    );
    assert_eq!(
        body,
        json!({
            "model": "beispiel:1b",
            "messages": [
                { "role": "system", "content": "Antworte kurz." },
                { "role": "user", "content": "Wie viel ist auf dem Konto?" },
            ],
            "stream": true,
            "think": false,
            "keep_alive": "5m",
            "options": { "temperature": 0, "seed": 1, "num_ctx": 20_480 },
            "tools": [spec().json()],
        })
    );
}

#[test]
fn a_varied_talk_sends_its_temperature_and_keeps_the_seed() {
    let messages = [Said::by(Role::User, "Wie viel?")];
    let never = AtomicBool::new(false);
    let body = talk::body(
        "beispiel:1b",
        &Talk {
            messages: &messages,
            tools: &[],
            think: &Think::Off,
            sampling: Sampling::Varied(0.5),
            context: 4_096,
            stop: &never,
        },
        KEEP_ALIVE,
        4_096,
    );
    assert_eq!(
        body["options"],
        json!({ "temperature": 0.5, "seed": 1, "num_ctx": 4_096 })
    );
}

#[test]
fn a_model_whose_capabilities_lack_thinking_does_not_think() {
    let (address, requests) = crate::testing::fake_server(crate::testing::http_response(
        "200 OK",
        "",
        r#"{"capabilities":["completion","vision","tools"]}"#,
    ));
    let model = Ollama::new(&address, "beispiel:3b", Duration::from_secs(5)).unwrap();
    assert!(!model.thinks());
    let request = requests.recv().unwrap();
    assert!(request.starts_with("POST /api/show "), "{request}");
    let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body, json!({ "model": "beispiel:3b" }));
}

#[test]
fn a_model_with_thinking_in_its_capabilities_thinks() {
    let (address, _requests) = crate::testing::fake_server(crate::testing::http_response(
        "200 OK",
        "",
        r#"{"capabilities":["completion","tools","thinking"]}"#,
    ));
    let model = Ollama::new(&address, "beispiel:4b", Duration::from_secs(5)).unwrap();
    assert!(model.thinks());
}

#[test]
fn a_model_ollama_says_nothing_of_is_taken_to_think_so_the_talk_tells_why() {
    let (address, _requests) = crate::testing::fake_server(crate::testing::http_response(
        "404 Not Found",
        "",
        r#"{"error":"model not found"}"#,
    ));
    let model = Ollama::new(&address, "beispiel:4b", Duration::from_secs(5)).unwrap();
    assert!(model.thinks());
}

#[test]
fn a_talk_stopped_is_cut_at_the_next_chunk() {
    let (address, _requests) =
        crate::testing::fake_server(crate::testing::http_response("200 OK", "", STREAMED));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let messages = [Said::by(Role::User, "Wie viel?")];
    let stop = AtomicBool::new(false);
    let mut heard = 0;
    let stopped = model.talk(
        &Talk {
            messages: &messages,
            tools: &[],
            think: &Think::Off,
            sampling: Sampling::Repeatable,
            context: 4_096,
            stop: &stop,
        },
        &mut |_| {
            heard += 1;
            stop.store(true, Ordering::SeqCst);
        },
    );
    assert_eq!(stopped, Err(ModelError::Stopped));
    assert_eq!(heard, 1);
}

#[test]
fn a_talk_never_follows_a_redirect_to_another_host() {
    let (elsewhere, visits) =
        crate::testing::fake_server(crate::testing::http_response("200 OK", "", STREAMED));
    // The server answers as long as its requests are received: the talk reads `/api/ps` before it asks.
    let (address, _served) = crate::testing::fake_server(crate::testing::http_response(
        "307 Temporary Redirect",
        &format!("Location: http://{elsewhere}/api/chat\r\n"),
        "{}",
    ));
    let model = Ollama::new(&address, "beispiel:1b", Duration::from_secs(5)).unwrap();
    let messages = [Said::by(Role::User, "Wie viel?")];
    let never = AtomicBool::new(false);
    let refused = model.talk(
        &Talk {
            messages: &messages,
            tools: &[spec()],
            think: &Think::Off,
            sampling: Sampling::Repeatable,
            context: 4_096,
            stop: &never,
        },
        &mut |_| {},
    );
    assert!(matches!(refused, Err(ModelError::BadAnswer(_))));
    assert!(
        visits.recv_timeout(Duration::from_millis(300)).is_err(),
        "the other host was called"
    );
}

#[test]
fn a_talk_asks_with_the_context_the_model_is_loaded_with_where_it_holds_the_wanted_one() {
    assert_eq!(talk::context_to_ask(20_480, Some(65_536)), 65_536);
    assert_eq!(talk::context_to_ask(20_480, Some(20_480)), 20_480);
    assert_eq!(talk::context_to_ask(20_480, Some(4_096)), 20_480);
    assert_eq!(talk::context_to_ask(20_480, None), 20_480);
}
