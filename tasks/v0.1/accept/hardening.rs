#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use proptest::prelude::*;
    use proptest::test_runner::{TestCaseError, TestRunner};
    use serde_json::{Value, json};
    use tokio::runtime::Runtime;
    use tower::ServiceExt;
    use vivuko::config::{Config, Source};
    use vivuko::prelude::*;
    use vivuko::types::{Secret, Untrusted};
    use vivuko_server::{AppParts, router};
    use vivuko_testing::{TestApp, TestDb, compile};

    static KEYS: AtomicU32 = AtomicU32::new(0);
    static RAW_RUNS: AtomicU32 = AtomicU32::new(0);
    static TOOL_RUNS: AtomicU32 = AtomicU32::new(0);
    static REPLAY_RUNS: AtomicU32 = AtomicU32::new(0);

    const SECRET: &str = "agent-token-7f3e9c";
    const MAIL_KEY: &str = "mail-key-51c0de";

    const CONFIG: &str = r#"
[agent]
enabled = true

[agent.limits]
calls_per_minute = 1000000

[agent.tokens.first]
token = "${FIRST_TOKEN}"
scopes = ["posts:write"]

[agent.tokens.second]
token = "${SECOND_TOKEN}"
scopes = ["posts:write"]
"#;

    #[derive(Config)]
    struct Settings {
        mail_key: Secret<String>,
    }

    /// Say the mail key between two copies of a text.
    #[server]
    #[tool(scope = "posts:write")]
    #[effect(read)]
    async fn say_the_key(text: Untrusted<String>, fail: bool, _user: Auth) -> Result<String> {
        let text: String = text.parse()?;
        let said = format!("{text}{MAIL_KEY}{text}");
        if fail {
            return Err(vivuko::Error::new("APP-MAIL-001", said));
        }
        Ok(said)
    }

    /// Count a raw call.
    #[server]
    #[tool(scope = "posts:write")]
    async fn count_raw(number: u32, _user: Auth) -> Result<u32> {
        RAW_RUNS.fetch_add(1, Ordering::SeqCst);
        Ok(number)
    }

    #[server]
    async fn count_open(number: u32) -> Result<u32> {
        RAW_RUNS.fetch_add(1, Ordering::SeqCst);
        Ok(number)
    }

    /// Count a tool call.
    #[server]
    #[tool(scope = "posts:write")]
    #[effect(read)]
    async fn count_tool(number: u32, _user: Auth) -> Result<u32> {
        TOOL_RUNS.fetch_add(1, Ordering::SeqCst);
        Ok(number)
    }

    /// Make a new number.
    #[server]
    #[tool(scope = "posts:write")]
    async fn new_number(number: u32, _user: Auth) -> Result<u32> {
        Ok(number + REPLAY_RUNS.fetch_add(1, Ordering::SeqCst))
    }

    fn config() -> vivuko::Result<Source> {
        let env = [
            ("FIRST_TOKEN", SECRET),
            ("SECOND_TOKEN", "second-token"),
            ("MAIL_KEY", MAIL_KEY),
        ];
        let source = Source::from_parts(CONFIG, &env)?;
        let settings = Settings::load(&source)?;
        assert!(settings.mail_key == Settings::load(&source)?.mail_key);
        Ok(source)
    }

    fn hostile_value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            (i64::MIN..0).prop_map(Value::from),
            (u64::from(u32::MAX) + 1..=u64::MAX).prop_map(Value::from),
            Just(json!(1.5)),
            any::<String>().prop_map(Value::from),
        ];
        leaf.prop_recursive(6, 40, 5, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..5).prop_map(Value::from),
                prop::collection::btree_map(any::<String>(), inner, 0..5)
                    .prop_map(|fields| fields.into_iter().collect::<Value>()),
            ]
        })
    }

    fn raw_body() -> impl Strategy<Value = Vec<u8>> {
        prop_oneof![
            prop::collection::vec(any::<u8>(), 0..2000),
            hostile_value().prop_map(|value| value.to_string().into_bytes()),
            (1_usize..100_000).prop_map(|depth| "[".repeat(depth).into_bytes()),
            (1_usize..20_000).prop_map(|depth| "{\"a\":".repeat(depth).into_bytes()),
        ]
    }

    async fn blog(database: &TestDb) -> vivuko::Result<axum::Router> {
        vivuko_db::migrate_framework(database.db()).await?;
        let parts = AppParts::new()
            .state(database.db().clone())
            .server_fn(count_raw::function())
            .server_fn(count_open::function())
            .config(config()?);
        Ok(router(parts))
    }

    async fn send(app: axum::Router, path: &str, token: &str, body: Vec<u8>) -> (u16, String) {
        let key = KEYS.fetch_add(1, Ordering::SeqCst).to_string();
        let request = Request::post(path)
            .header("host", "blog.test")
            .header("origin", "https://blog.test")
            .header("sec-fetch-site", "same-origin")
            .header("authorization", token)
            .header("content-type", "application/json")
            .header("x-vivuko-rpc", "1")
            .header("idempotency-key", key)
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2026-07-28")
            .header("mcp-method", "tools/call")
            .header("mcp-name", "count_raw")
            .body(Body::from(body))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    fn unescape(html: &str) -> String {
        html.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&#x27;", "'")
            .replace("&amp;", "&")
    }

    #[test]
    fn random_bytes_are_refused_without_a_crash_a_run_or_a_leak() -> vivuko::Result<()> {
        let runtime = Runtime::new().unwrap();
        let database = runtime.block_on(TestDb::new())?;
        let app = runtime.block_on(blog(&database))?;
        let bearer = format!("Bearer {SECRET}");

        TestRunner::default()
            .run(&raw_body(), |body| {
                for path in [count_open::PATH, count_raw::PATH, "/mcp"] {
                    let (status, text) =
                        runtime.block_on(send(app.clone(), path, &bearer, body.clone()));
                    prop_assert!((400..500).contains(&status), "{path} answered {status}");
                    prop_assert!(!text.contains(SECRET), "{path} answered {text}");
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(RAW_RUNS.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[test]
    fn no_header_replaces_the_token_of_an_agent() -> vivuko::Result<()> {
        let runtime = Runtime::new().unwrap();
        let database = runtime.block_on(TestDb::new())?;
        let app = runtime.block_on(blog(&database))?;
        let call = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "count_raw",
                "arguments": { "number": 1, "idempotency_key": "guessed" },
                "_meta": {
                    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                    "io.modelcontextprotocol/clientCapabilities": {}
                }
            }
        })
        .to_string();

        let prefix_or_noise = prop_oneof![
            "[ -~]{0,80}",
            (0..SECRET.len()).prop_map(|end| format!("Bearer {}", &SECRET[..end])),
            "[a-z0-9]{1,8}".prop_map(|end| format!("Bearer {SECRET}{end}")),
        ];
        TestRunner::default()
            .run(&prefix_or_noise, |header| {
                let (status, text) = runtime.block_on(send(
                    app.clone(),
                    "/mcp",
                    &header,
                    call.clone().into_bytes(),
                ));
                prop_assert_eq!(status, 401);
                prop_assert!(!text.contains("count_raw"));
                Ok(())
            })
            .unwrap();
        Ok(())
    }

    #[test]
    fn a_tool_never_runs_with_arguments_of_the_wrong_type() -> vivuko::Result<()> {
        let runtime = Runtime::new().unwrap();
        let parts = AppParts::new()
            .server_fn(count_tool::function())
            .config(config()?);
        let app = runtime.block_on(TestApp::spawn(parts))?;
        let agent = app.agent(SECRET);

        TestRunner::default()
            .run(&hostile_value(), |value| {
                let answer = runtime
                    .block_on(agent.call("count_tool", json!({ "number": value })))
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                prop_assert!(answer.is_error());
                prop_assert_ne!(answer.code(), Some("R9001"));
                Ok(())
            })
            .unwrap();
        assert_eq!(TOOL_RUNS.load(Ordering::SeqCst), 0);

        let good = runtime.block_on(agent.call("count_tool", json!({ "number": 4 })))?;
        assert_eq!(good.json(), &json!(4));
        Ok(())
    }

    #[test]
    fn no_text_around_a_secret_of_the_app_lets_it_out() -> vivuko::Result<()> {
        let runtime = Runtime::new().unwrap();
        let parts = AppParts::new()
            .server_fn(say_the_key::function())
            .config(config()?);
        let app = runtime.block_on(TestApp::spawn(parts))?;
        let agent = app.agent(SECRET);

        TestRunner::default()
            .run(&any::<(String, bool)>(), |(text, fail)| {
                let call = json!({ "text": text, "fail": fail });
                let answer = runtime
                    .block_on(agent.call("say_the_key", call))
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                prop_assert_eq!(answer.is_error(), fail);
                prop_assert!(!answer.json().to_string().contains(MAIL_KEY));
                prop_assert!(!answer.text().contains(MAIL_KEY));
                if !fail {
                    prop_assert_eq!(answer.json(), &json!(format!("{text}[redacted]{text}")));
                }
                Ok(())
            })
            .unwrap();
        Ok(())
    }

    #[tokio::test]
    async fn a_key_of_one_agent_never_shows_its_answer_to_another_agent() -> vivuko::Result<()> {
        let parts = || -> vivuko::Result<AppParts> {
            Ok(AppParts::new()
                .server_fn(new_number::function())
                .config(config()?))
        };
        let app = TestApp::spawn(parts()?).await?;
        let other = TestApp::spawn(parts()?.state(app.db().clone())).await?;
        let call = json!({ "number": 40, "idempotency_key": "guessed" });

        let first = app.agent(SECRET).call("new_number", call.clone()).await?;
        let second = other
            .agent("second-token")
            .call("new_number", call.clone())
            .await?;
        let retried = other.agent(SECRET).call("new_number", call).await?;

        assert_eq!(first.json(), &json!(40));
        assert_eq!(second.json(), &json!(41));
        assert_eq!(retried.json(), &json!(40));
        Ok(())
    }

    proptest! {
        #[test]
        fn no_text_breaks_out_of_the_page_it_is_shown_in(text in any::<String>()) {
            let shown = view! { <p title=&text>{&text}</p> }.to_html();

            let inside = shown
                .strip_prefix("<p title=\"")
                .and_then(|rest| rest.strip_suffix("</p>"))
                .unwrap();
            let (title, body) = inside.split_once("\">").unwrap();
            prop_assert!(!title.contains('"'));
            prop_assert!(!body.contains(['<', '>']));
            prop_assert_eq!(unescape(title), text.as_str());
            prop_assert_eq!(unescape(body), text.as_str());
        }
    }

    #[test]
    fn broken_markup_gets_a_code_and_never_a_panic_of_the_macro() -> vivuko::Result<()> {
        for markup in [
            "<p>",
            "</p>",
            "<p><b></p></b>",
            "<p title=></p>",
            "@for",
            "@if { <p></p> }",
            "<p></p",
        ] {
            let source = format!(
                "use vivuko::prelude::*;\n\npub fn page() -> View {{\n    view! {{ {markup} }}\n}}\n"
            );
            let refused = compile(&source)?;
            assert!(!refused.passes(), "{markup}");
            assert!(!refused.message().contains("panicked"), "{markup}");
            let code = refused.code().unwrap();
            assert!(code.starts_with("S02"), "{markup}: {code}");
            assert_eq!(refused.line(), Some(4), "{markup}");
        }
        Ok(())
    }
}
