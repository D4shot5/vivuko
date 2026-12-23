#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use serde_json::{Value, json};
    use vivuko::config::Source;
    use vivuko::prelude::*;
    use vivuko_agent::{AgentProtocol, ToolSet};
    use vivuko_server::AppParts;
    use vivuko_testing::{Response, TestApp};

    static RUNS: AtomicU32 = AtomicU32::new(0);
    static REFUSED_RUNS: AtomicU32 = AtomicU32::new(0);
    static HIDDEN_RUNS: AtomicU32 = AtomicU32::new(0);

    /// Double a number.
    #[server]
    #[tool(scope = "numbers:read")]
    #[effect(read)]
    async fn double(number: u32, _user: Auth) -> Result<u32> {
        Ok(number * 2)
    }

    /// Count how often this ran.
    #[server]
    #[tool(scope = "numbers:read")]
    #[effect(read)]
    async fn count_runs(number: u32, _user: Auth) -> Result<u32> {
        RUNS.fetch_add(1, Ordering::SeqCst);
        Ok(number)
    }

    /// Count the runs of a request that must be refused.
    #[server]
    #[tool(scope = "numbers:read")]
    #[effect(read)]
    async fn count_refused(number: u32, _user: Auth) -> Result<u32> {
        REFUSED_RUNS.fetch_add(1, Ordering::SeqCst);
        Ok(number)
    }

    /// Not a tool.
    #[server]
    #[effect(read)]
    async fn hidden(number: u32, _user: Auth) -> Result<u32> {
        HIDDEN_RUNS.fetch_add(1, Ordering::SeqCst);
        Ok(number)
    }

    struct Pairs;

    impl AgentProtocol for Pairs {
        fn path(&self) -> &'static str {
            "/pairs"
        }

        async fn answer(
            &self,
            tools: ToolSet,
            request: axum::http::Request<Vec<u8>>,
        ) -> vivuko::Result<axum::http::Response<Vec<u8>>> {
            let (name, number): (String, u32) = serde_json::from_slice(request.body()).unwrap();
            let known: Vec<String> = tools.list().into_iter().map(|tool| tool.name).collect();
            let answer = tools.call(&name, json!({ "number": number })).await?;
            let body = json!({ "known": known, "answer": answer }).to_string();
            Ok(axum::http::Response::new(body.into_bytes()))
        }
    }

    fn config(enabled: bool) -> vivuko::Result<Source> {
        let toml = format!(
            r#"
[agent]
enabled = {enabled}

[agent.tokens.reader]
token = "${{READER_TOKEN}}"
scopes = ["numbers:read"]
"#
        );
        Source::from_parts(&toml, &[("READER_TOKEN", "reader-token")])
    }

    const VERSION: &str = "2026-07-28";

    fn request(method: &str, version: &str) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": {
                "_meta": {
                    "io.modelcontextprotocol/protocolVersion": version,
                    "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1.0.0" },
                    "io.modelcontextprotocol/clientCapabilities": {}
                }
            }
        })
    }

    fn call_request(tool: &str, version: &str) -> Value {
        let mut request = request("tools/call", version);
        request["params"]["name"] = json!(tool);
        request["params"]["arguments"] = json!({ "number": 21 });
        request
    }

    async fn send_exactly(
        app: &TestApp,
        path: &str,
        body: &Value,
        headers: &[(&str, &str)],
    ) -> vivuko::Result<Response> {
        let mut request = app
            .post(path)
            .header("authorization", "Bearer reader-token");
        for (name, value) in headers {
            request = request.header(name, value);
        }
        request.json(body.clone()).send().await
    }

    async fn send(
        app: &TestApp,
        body: &Value,
        headers: &[(&str, &str)],
    ) -> vivuko::Result<Response> {
        let mut all = vec![
            ("accept", "application/json, text/event-stream"),
            ("content-type", "application/json"),
        ];
        all.extend(headers);
        send_exactly(app, "/mcp", body, &all).await
    }

    async fn send_list_request(app: &TestApp) -> vivuko::Result<Response> {
        let headers = [
            ("mcp-protocol-version", VERSION),
            ("mcp-method", "tools/list"),
        ];
        send(app, &request("tools/list", VERSION), &headers).await
    }

    #[tokio::test]
    async fn an_agent_lists_the_tools_and_calls_one() -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(double::function())
            .server_fn(hidden::function())
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;
        let agent = app.agent("reader-token");

        let tools = agent.tools().await?;
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name(), "double");
        assert_eq!(tools[0].description(), "Double a number.");
        assert_eq!(
            tools[0].input_schema()["properties"]["number"]["type"],
            "integer"
        );

        let answer = agent.call("double", json!({ "number": 21 })).await?;
        assert!(!answer.is_error());
        assert_eq!(answer.json(), &json!(42));
        Ok(())
    }

    #[tokio::test]
    async fn a_client_finds_the_version_lists_and_calls_without_a_session() -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(double::function())
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;

        let headers = [
            ("mcp-protocol-version", VERSION),
            ("mcp-method", "server/discover"),
        ];
        let found = send(&app, &request("server/discover", VERSION), &headers).await?;
        assert_eq!(found.status(), 200);
        let found: Value = found.json()?;
        assert_eq!(found["result"]["supportedVersions"], json!([VERSION]));
        assert!(found["result"]["capabilities"]["tools"].is_object());
        assert_eq!(found["result"]["resultType"], "complete");

        let listed = send_list_request(&app).await?;
        assert_eq!(listed.status(), 200);
        assert_eq!(listed.header("mcp-session-id"), None);
        let listed: Value = listed.json()?;
        assert_eq!(listed["result"]["tools"][0]["name"], "double");

        let headers = [
            ("mcp-protocol-version", VERSION),
            ("mcp-method", "tools/call"),
            ("mcp-name", "double"),
        ];
        let called = send(&app, &call_request("double", VERSION), &headers).await?;
        assert_eq!(called.status(), 200);
        let called: Value = called.json()?;
        assert_eq!(called["result"]["content"][0]["text"], "42");
        assert_eq!(called["result"]["resultType"], "complete");
        Ok(())
    }

    #[tokio::test]
    async fn a_request_whose_headers_and_body_disagree_is_refused() -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(count_refused::function())
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;
        let version = ("mcp-protocol-version", VERSION);
        let method = ("mcp-method", "tools/call");
        let name = ("mcp-name", "count_refused");

        for headers in [
            vec![method, name],
            vec![version, name],
            vec![version, method],
            vec![("mcp-protocol-version", "2025-11-25"), method, name],
            vec![version, ("mcp-method", "tools/list"), name],
            vec![version, method, ("mcp-name", "double")],
        ] {
            let refused = send(&app, &call_request("count_refused", VERSION), &headers).await?;
            assert_eq!(refused.status(), 400, "{headers:?}");
            let answer: Value = refused.json()?;
            assert_eq!(answer["error"]["code"], -32020, "{headers:?}");
        }
        assert_eq!(REFUSED_RUNS.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn a_request_without_capabilities_or_a_known_version_is_refused() -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(count_refused::function())
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;
        let headers = [
            ("mcp-protocol-version", VERSION),
            ("mcp-method", "tools/call"),
            ("mcp-name", "count_refused"),
        ];

        for key in ["protocolVersion", "clientCapabilities"] {
            let mut body = call_request("count_refused", VERSION);
            body["params"]["_meta"]
                .as_object_mut()
                .unwrap()
                .remove(&format!("io.modelcontextprotocol/{key}"));
            let refused = send(&app, &body, &headers).await?;
            assert_eq!(refused.status(), 400, "{key}");
            let answer: Value = refused.json()?;
            assert_eq!(answer["error"]["code"], -32602, "{key}");
        }

        let headers = [
            ("mcp-protocol-version", "2099-01-01"),
            ("mcp-method", "tools/call"),
            ("mcp-name", "count_refused"),
        ];

        let refused = send(&app, &call_request("count_refused", "2099-01-01"), &headers).await?;

        assert_eq!(refused.status(), 400);
        let answer: Value = refused.json()?;
        assert_eq!(answer["error"]["code"], -32022);
        assert_eq!(answer["error"]["data"]["supported"], json!([VERSION]));
        assert_eq!(REFUSED_RUNS.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn a_client_that_does_not_accept_both_formats_or_send_json_is_refused()
    -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(count_refused::function())
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;
        let both = "application/json, text/event-stream";

        for (accept, content, status) in [
            (None, "application/json", 406),
            (Some("application/json"), "application/json", 406),
            (Some("text/event-stream"), "application/json", 406),
            (Some(both), "text/plain", 415),
        ] {
            let mut headers = vec![
                ("content-type", content),
                ("mcp-protocol-version", VERSION),
                ("mcp-method", "tools/call"),
                ("mcp-name", "count_refused"),
            ];
            headers.extend(accept.map(|accept| ("accept", accept)));
            let body = call_request("count_refused", VERSION);
            let refused = send_exactly(&app, "/mcp", &body, &headers).await?;
            assert_eq!(refused.status(), status, "{accept:?} {content}");
        }
        assert_eq!(REFUSED_RUNS.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn an_app_without_tools_or_with_agents_switched_off_has_no_mcp_address()
    -> vivuko::Result<()> {
        for parts in [
            AppParts::new()
                .server_fn(hidden::function())
                .config(config(true)?),
            AppParts::new()
                .server_fn(double::function())
                .config(config(false)?),
        ] {
            let app = TestApp::spawn(parts).await?;
            assert_eq!(send_list_request(&app).await?.status(), 404);
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_second_protocol_serves_the_same_tools_and_nothing_else() -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(double::function())
            .server_fn(hidden::function())
            .agent_protocol(Pairs)
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;

        let answer = send_exactly(&app, "/pairs", &json!(["double", 21]), &[]).await?;
        assert_eq!(answer.status(), 200);
        let answer: Value = answer.json()?;
        assert_eq!(answer, json!({ "known": ["double"], "answer": 42 }));

        let refused = send_exactly(&app, "/pairs", &json!(["hidden", 21]), &[]).await?;
        assert!(refused.status() >= 400);
        assert_eq!(HIDDEN_RUNS.load(Ordering::SeqCst), 0);

        let mcp = app.agent("reader-token");
        let same = mcp.call("double", json!({ "number": 21 })).await?;
        assert_eq!(same.json(), &json!(42));
        Ok(())
    }

    #[tokio::test]
    async fn a_call_with_wrong_arguments_or_of_no_tool_is_an_error_and_does_not_run()
    -> vivuko::Result<()> {
        let parts = AppParts::new()
            .server_fn(count_runs::function())
            .server_fn(hidden::function())
            .config(config(true)?);
        let app = TestApp::spawn(parts).await?;
        let agent = app.agent("reader-token");

        for wrong in [
            json!({}),
            json!({ "number": "ten" }),
            json!({ "number": -1 }),
        ] {
            assert!(agent.call("count_runs", wrong).await?.is_error());
        }
        assert_eq!(RUNS.load(Ordering::SeqCst), 0);

        let headers = [
            ("mcp-protocol-version", VERSION),
            ("mcp-method", "tools/call"),
            ("mcp-name", "hidden"),
        ];
        let refused = send(&app, &call_request("hidden", VERSION), &headers).await?;
        assert_eq!(refused.status(), 400);
        let refused: Value = refused.json()?;
        assert_eq!(refused["error"]["code"], -32602);
        assert_eq!(HIDDEN_RUNS.load(Ordering::SeqCst), 0);

        let answer = agent.call("count_runs", json!({ "number": 3 })).await?;
        assert_eq!(answer.json(), &json!(3));
        assert_eq!(RUNS.load(Ordering::SeqCst), 1);
        Ok(())
    }
}
