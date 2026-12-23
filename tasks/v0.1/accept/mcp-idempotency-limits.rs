#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use serde_json::json;
    use tokio::sync::{Notify, Semaphore};
    use vivuko::config::Source;
    use vivuko::prelude::*;
    use vivuko_server::AppParts;
    use vivuko_testing::TestApp;

    static LIKES: AtomicU32 = AtomicU32::new(0);
    static SLOW_LIKES: AtomicU32 = AtomicU32::new(0);
    static ENTERED: Notify = Notify::const_new();
    static PASSES: Semaphore = Semaphore::const_new(0);
    static UNKEYED_LIKES: AtomicU32 = AtomicU32::new(0);
    static LIMITED_LIKES: AtomicU32 = AtomicU32::new(0);

    const CONFIG: &str = r#"
[agent]
enabled = true

[agent.limits]
calls_per_minute = 3

[agent.tokens.writer]
token = "${WRITER_TOKEN}"
scopes = ["posts:write"]
"#;

    /// Like a post.
    #[server]
    #[tool(scope = "posts:write")]
    async fn like(id: u32, _user: Auth) -> Result<u32> {
        Ok(id + LIKES.fetch_add(1, Ordering::SeqCst))
    }

    /// Like a post, slowly.
    #[server]
    #[tool(scope = "posts:write")]
    async fn like_slowly(id: u32, _user: Auth) -> Result<u32> {
        let before = SLOW_LIKES.fetch_add(1, Ordering::SeqCst);
        if before == 0 {
            ENTERED.notify_one();
            PASSES.acquire().await.unwrap().forget();
        }
        Ok(id + before)
    }

    /// Like a post, but only with a key.
    #[server]
    #[tool(scope = "posts:write")]
    async fn like_with_key(id: u32, _user: Auth) -> Result<u32> {
        Ok(id + UNKEYED_LIKES.fetch_add(1, Ordering::SeqCst))
    }

    /// Like a post, a few times a minute.
    #[server]
    #[tool(scope = "posts:write")]
    async fn like_a_little(id: u32, _user: Auth) -> Result<u32> {
        Ok(id + LIMITED_LIKES.fetch_add(1, Ordering::SeqCst))
    }

    /// Echo a number.
    #[server]
    #[tool(scope = "posts:write")]
    #[effect(read)]
    async fn echo(id: u32, _user: Auth) -> Result<u32> {
        Ok(id)
    }

    /// Read a private post.
    #[server]
    #[tool(scope = "posts:private")]
    #[effect(read)]
    async fn read_private(id: u32, _user: Auth) -> Result<u32> {
        Ok(id)
    }

    fn config(environment: &str) -> vivuko::Result<Source> {
        Source::from_parts(
            CONFIG,
            &[
                ("WRITER_TOKEN", "writer-token"),
                ("VIVUKO_ENV", environment),
            ],
        )
    }

    fn parts() -> vivuko::Result<AppParts> {
        Ok(AppParts::new()
            .server_fn(like::function())
            .server_fn(like_slowly::function())
            .server_fn(like_with_key::function())
            .server_fn(like_a_little::function())
            .server_fn(echo::function())
            .server_fn(read_private::function())
            .config(config("test")?))
    }

    async fn blog() -> vivuko::Result<TestApp> {
        TestApp::spawn(parts()?).await
    }

    async fn second_instance(first: &TestApp) -> vivuko::Result<TestApp> {
        TestApp::spawn(parts()?.state(first.db().clone())).await
    }

    #[tokio::test]
    async fn a_retried_call_with_the_same_key_runs_once_on_any_instance() -> vivuko::Result<()> {
        let app = blog().await?;
        let agent = app.agent("writer-token");
        let other = second_instance(&app).await?;
        let call = json!({ "id": 40, "idempotency_key": "first" });

        let first = agent.call("like", call.clone()).await?;
        let retried = other.agent("writer-token").call("like", call).await?;
        assert_eq!(first.json(), &json!(40));
        assert_eq!(retried.json(), &json!(40));
        assert_eq!(LIKES.load(Ordering::SeqCst), 1);

        let next = json!({ "id": 40, "idempotency_key": "second" });
        assert_eq!(agent.call("like", next).await?.json(), &json!(41));
        assert_eq!(LIKES.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[tokio::test]
    async fn two_calls_at_the_same_time_with_the_same_key_run_once() -> vivuko::Result<()> {
        let app = blog().await?;
        let other = second_instance(&app).await?;
        let agent = app.agent("writer-token");
        let other_agent = other.agent("writer-token");
        let call = json!({ "id": 40, "idempotency_key": "same" });

        let (first, second) = tokio::join!(agent.call("like_slowly", call.clone()), async {
            ENTERED.notified().await;
            let second = other_agent.call("like_slowly", call.clone()).await;
            PASSES.add_permits(1);
            second
        });

        assert_eq!(first?.json(), &json!(40));
        assert_eq!(second?.code(), Some("R1104"));
        assert_eq!(SLOW_LIKES.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[tokio::test]
    async fn a_changing_tool_asks_for_a_key_and_does_not_run_without_one() -> vivuko::Result<()> {
        let app = blog().await?;
        let agent = app.agent("writer-token");

        let tools = agent.tools().await?;
        let asks_for_a_key = |name: &str| {
            let tool = tools.iter().find(|tool| tool.name() == name).unwrap();
            let required = tool.input_schema()["required"].as_array().unwrap();
            required.contains(&json!("idempotency_key"))
        };
        assert!(asks_for_a_key("like_with_key"));
        assert!(!asks_for_a_key("echo"));

        for wrong in [
            json!({ "id": 40 }),
            json!({ "id": 40, "idempotency_key": "" }),
        ] {
            let without = agent.call("like_with_key", wrong).await?;
            assert!(without.is_error());
            assert_eq!(without.code(), Some("R1105"));
        }
        assert_eq!(UNKEYED_LIKES.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn too_many_calls_in_a_minute_are_refused_until_the_minute_is_over() -> vivuko::Result<()>
    {
        let app = blog().await?;
        let agent = app.agent("writer-token");
        let call =
            |key: &str| agent.call("like_a_little", json!({ "id": 40, "idempotency_key": key }));

        for key in ["one", "two", "three"] {
            assert!(!call(key).await?.is_error(), "{key}");
        }
        let refused = call("four").await?;
        assert!(refused.is_error());
        assert_eq!(refused.code(), Some("R4004"));
        assert_eq!(LIMITED_LIKES.load(Ordering::SeqCst), 3);

        app.clock().advance(Duration::from_secs(61));
        assert_eq!(call("four").await?.json(), &json!(43));
        Ok(())
    }

    #[tokio::test]
    async fn every_call_leaves_one_trace_event_also_a_refused_one() -> vivuko::Result<()> {
        let app = blog().await?;
        let agent = app.agent("writer-token");

        agent.call("echo", json!({ "id": 7 })).await?;
        agent.call("read_private", json!({ "id": 8 })).await?;

        let events: Vec<(String, String, String)> = app
            .tool_events()
            .into_iter()
            .map(|event| (event.agent, event.tool, event.outcome))
            .collect();
        let expected = [
            ("writer", "echo", "ok"),
            ("writer", "read_private", "R4003"),
        ];
        assert_eq!(
            events,
            expected.map(|(agent, tool, outcome)| (agent.into(), tool.into(), outcome.into()))
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_app_with_tools_does_not_start_in_production_yet() -> vivuko::Result<()> {
        let with_tools = AppParts::new()
            .server_fn(like::function())
            .config(config("prod")?);
        let refused = TestApp::spawn(with_tools).await.err().unwrap();
        assert_eq!(refused.code(), "S0902");

        let without_tools = AppParts::new().config(config("prod")?);
        assert!(TestApp::spawn(without_tools).await.is_ok());
        Ok(())
    }
}
