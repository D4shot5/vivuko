#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_testing::{Agent, FixtureApp};

    const TOKENS: [(&str, &str); 2] = [
        ("READER_TOKEN", "reader-token"),
        ("WRITER_TOKEN", "writer-token"),
    ];

    async fn names(agent: &Agent) -> vivuko::Result<Vec<String>> {
        let tools = agent.tools().await?;
        Ok(tools.iter().map(|tool| tool.name().to_owned()).collect())
    }

    fn assert_clean(app: &FixtureApp) -> vivuko::Result<()> {
        for command in [vec!["check"], vec!["test"], vec!["guard", "--fast"]] {
            let mut args = command.clone();
            args.push("--json");
            let run = app.run(&args)?;
            assert_eq!(run.exit_code(), 0, "{command:?}");
            assert!(run.report()?.diagnostics.is_empty(), "{command:?}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn an_mcp_client_calls_the_tool_the_agent_added() -> vivuko::Result<()> {
        let app = FixtureApp::example("agent-tools")?.start(&TOKENS).await?;
        let agent = app.agent("writer-token");
        let add = json!({ "text": "Buy milk", "idempotency_key": "milk" });

        let added = agent.call("notes.add", add.clone()).await?;
        assert_eq!(added.json(), &json!({ "id": 1, "text": "Buy milk" }));
        let retried = agent.call("notes.add", add).await?;
        assert_eq!(retried.json(), &json!({ "id": 1, "text": "Buy milk" }));

        let notes = agent.call("notes.list", json!({})).await?;
        assert_eq!(notes.json(), &json!([{ "id": 1, "text": "Buy milk" }]));
        assert_eq!(notes.untrusted(), ["/0/text"]);
        Ok(())
    }

    #[tokio::test]
    async fn an_agent_that_may_only_read_cannot_add_a_note() -> vivuko::Result<()> {
        let app = FixtureApp::example("agent-tools")?.start(&TOKENS).await?;
        let reader = app.agent("reader-token");
        assert_eq!(names(&reader).await?, ["notes.list"]);

        let add = json!({ "text": "Buy milk", "idempotency_key": "milk" });
        let refused = reader.call("notes.add", add).await?;
        assert_eq!(refused.code(), Some("R4003"));

        let notes = reader.call("notes.list", json!({})).await?;
        assert_eq!(notes.json(), &json!([]));
        Ok(())
    }

    #[tokio::test]
    async fn an_agent_adds_a_tool_sees_it_in_the_dev_server_and_another_agent_gets_it()
    -> vivuko::Result<()> {
        let example = FixtureApp::example("agent-tools")?;
        let run = example.run(&[
            "gen",
            "fn",
            "notes",
            "archive",
            "--tool",
            "--scope",
            "notes:write",
        ])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());
        assert_clean(&example)?;

        let app = example.start(&TOKENS).await?;
        let functions = app.dev_agent().call("fns.list", json!({})).await?;
        let in_dev: Vec<&Value> = functions["fns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|function| &function["name"])
            .collect();
        assert!(in_dev.contains(&&json!("notes::archive")));

        assert_eq!(
            names(&app.agent("writer-token")).await?,
            ["notes.add", "notes.archive", "notes.list"]
        );
        Ok(())
    }

    #[test]
    fn the_example_passes_the_guard_and_every_scope_is_approved() -> vivuko::Result<()> {
        let example = FixtureApp::example("agent-tools")?;
        assert_clean(&example)?;

        let base = FixtureApp::example("agent-tools")?;
        let base = base.path().to_str().unwrap();
        let policy = example.run(&["guard", "policy", "--json", "--base", base])?;
        assert_eq!(policy.exit_code(), 0);
        assert!(policy.report()?.diagnostics.is_empty());
        Ok(())
    }
}
