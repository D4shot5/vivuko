#[cfg(test)]
mod tests {
    use axum::routing::get;
    use serde_json::{Value, json};
    use tracing::Instrument;
    use vivuko::config::{Config, Source};
    use vivuko::types::Secret;
    use vivuko_server::AppParts;
    use vivuko_testing::TestApp;

    const SECRET: &str = "agent-token-7f3e9c";
    const MAIL_KEY: &str = "mail-key-51c0de";

    const CONFIG: &str = r#"
[agent.tokens.helper]
token = "${HELPER_TOKEN}"
scopes = []
"#;

    #[derive(Config)]
    struct Settings {
        mail_key: Secret<String>,
    }

    async fn shown() -> String {
        format!("<p>{MAIL_KEY}</p>")
    }

    async fn posts() -> &'static str {
        async { tracing::info!("two posts found") }
            .instrument(tracing::info_span!("load posts"))
            .await;
        "<h1>Posts</h1>"
    }

    async fn missing() -> vivuko::Result<&'static str> {
        Err(vivuko::not_found())
    }

    async fn leak() -> vivuko::Result<&'static str> {
        tracing::info!("login with {SECRET} and {MAIL_KEY}");
        Err(vivuko::Error::new(
            "APP-LOGIN-001",
            format!("{SECRET} and {MAIL_KEY} were refused"),
        ))
    }

    async fn dev_app() -> vivuko::Result<TestApp> {
        let env = [("HELPER_TOKEN", SECRET), ("MAIL_KEY", MAIL_KEY)];
        let source = Source::from_parts(CONFIG, &env)?;
        let settings = Settings::load(&source)?;
        assert!(settings.mail_key == Settings::load(&source)?.mail_key);
        let parts = AppParts::new()
            .route("/posts", get(posts))
            .route("/missing", get(missing))
            .route("/leak", get(leak))
            .route("/shown", get(shown))
            .config(source);
        TestApp::spawn(parts).await
    }

    async fn visit(app: &TestApp, path: &str) -> vivuko::Result<String> {
        let response = app.get(path).send().await?;
        Ok(response.header("x-request-id").unwrap().to_owned())
    }

    #[tokio::test]
    async fn an_agent_gets_the_newest_error_first_and_no_error_when_there_is_none()
    -> vivuko::Result<()> {
        let app = dev_app().await?;
        let agent = app.dev_agent();

        let none = agent.call("errors.latest", json!({})).await?;
        assert_eq!(none["schema"], "vivuko.diag/1");
        assert_eq!(none["diagnostics"], json!([]));

        let older = visit(&app, "/leak").await?;
        let newer = visit(&app, "/missing").await?;
        visit(&app, "/posts").await?;

        let latest = agent.call("errors.latest", json!({})).await?;
        let found: Vec<(&Value, &Value)> = latest["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|error| (&error["code"], &error["context"]["request_id"]))
            .collect();
        assert_eq!(
            found,
            [
                (&json!("R1401"), &json!(newer)),
                (&json!("APP-LOGIN-001"), &json!(older)),
            ]
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_agent_sees_the_page_and_the_status_a_visitor_gets() -> vivuko::Result<()> {
        let app = dev_app().await?;
        let agent = app.dev_agent();

        assert_eq!(
            agent.call("render", json!({ "path": "/posts" })).await?,
            json!({ "status": 200, "html": "<h1>Posts</h1>" })
        );
        let missing = agent.call("render", json!({ "path": "/missing" })).await?;
        assert_eq!(missing["status"], 404);
        Ok(())
    }

    #[tokio::test]
    async fn an_agent_gets_the_logs_and_the_trace_of_one_request_only() -> vivuko::Result<()> {
        let app = dev_app().await?;
        let agent = app.dev_agent();
        visit(&app, "/leak").await?;
        let request = visit(&app, "/posts").await?;

        let logs = agent.call("logs", json!({ "request_id": request })).await?;
        let lines = logs["lines"].as_array().unwrap();
        assert!(
            lines
                .iter()
                .all(|line| line["request_id"] == json!(request))
        );
        assert!(
            lines
                .iter()
                .any(|line| line["message"] == "two posts found")
        );

        let trace = agent
            .call("trace", json!({ "request_id": request }))
            .await?;
        let names: Vec<&Value> = trace["spans"]
            .as_array()
            .unwrap()
            .iter()
            .map(|span| &span["name"])
            .collect();
        assert_eq!(names, ["GET /posts", "load posts"]);
        Ok(())
    }

    #[tokio::test]
    async fn no_answer_of_the_dev_server_holds_a_secret() -> vivuko::Result<()> {
        let app = dev_app().await?;
        let agent = app.dev_agent();
        let request = visit(&app, "/leak").await?;

        let logs = agent
            .call("logs", json!({ "request_id": request }))
            .await?
            .to_string();
        assert!(logs.contains("login with [redacted] and [redacted]"));

        let errors = agent.call("errors.latest", json!({})).await?.to_string();
        assert!(errors.contains("[redacted] and [redacted] were refused"));

        let trace = agent
            .call("trace", json!({ "request_id": request }))
            .await?;
        let page = agent.call("render", json!({ "path": "/leak" })).await?;
        let shown = agent.call("render", json!({ "path": "/shown" })).await?;
        assert_eq!(shown["html"], "<p>[redacted]</p>");
        for answer in [logs, errors, trace.to_string(), page.to_string()] {
            for secret in [SECRET, MAIL_KEY] {
                assert!(!answer.contains(secret), "{answer}");
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn an_agent_looks_up_what_a_code_means() -> vivuko::Result<()> {
        let app = dev_app().await?;
        let agent = app.dev_agent();

        let codes = agent.call("errors.codes", json!({})).await?;
        let known: Vec<&str> = codes["codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["code"].as_str().unwrap())
            .collect();
        let registry: Vec<&str> = vivuko_diag::registry()
            .iter()
            .map(|entry| entry.code.as_str())
            .collect();
        assert_eq!(known, registry);

        let entry = agent
            .call("errors.explain", json!({ "code": "R1401" }))
            .await?;
        assert_eq!(entry["title"], "Resource not found");
        assert_eq!(entry["kind"], "symptom");

        let unknown = agent
            .call("errors.explain", json!({ "code": "R0000" }))
            .await;
        assert!(unknown.is_err());
        Ok(())
    }
}
