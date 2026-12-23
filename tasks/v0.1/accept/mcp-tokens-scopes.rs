#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use serde_json::json;
    use vivuko::config::Source;
    use vivuko::prelude::*;
    use vivuko_server::AppParts;
    use vivuko_testing::{Agent, TestApp};

    static DRAFTS_READ: AtomicU32 = AtomicU32::new(0);

    const CONFIG: &str = r#"
[agent]
enabled = true

[agent.tokens.reader]
token = "${READER_TOKEN}"
scopes = ["posts:read"]

[agent.tokens.editor]
token = "${EDITOR_TOKEN}"
scopes = ["posts:read", "drafts:read"]

[agent.tokens.newcomer]
token = "${NEWCOMER_TOKEN}"
scopes = []
"#;

    /// Read a post.
    #[server]
    #[tool(scope = "posts:read")]
    #[effect(read)]
    async fn read_post(id: u32, _user: Auth) -> Result<u32> {
        Ok(id)
    }

    /// Read a draft.
    #[server]
    #[tool(scope = "drafts:read")]
    #[effect(read)]
    async fn read_draft(id: u32, _user: Auth) -> Result<u32> {
        DRAFTS_READ.fetch_add(1, Ordering::SeqCst);
        Ok(id)
    }

    async fn blog() -> vivuko::Result<TestApp> {
        let source = Source::from_parts(
            CONFIG,
            &[
                ("READER_TOKEN", "reader-token"),
                ("EDITOR_TOKEN", "editor-token"),
                ("NEWCOMER_TOKEN", "newcomer-token"),
            ],
        )?;
        let parts = AppParts::new()
            .server_fn(read_post::function())
            .server_fn(read_draft::function())
            .config(source);
        TestApp::spawn(parts).await
    }

    async fn names(agent: &Agent) -> vivuko::Result<Vec<String>> {
        let tools = agent.tools().await?;
        let mut names: Vec<String> = tools.iter().map(|tool| tool.name().to_owned()).collect();
        names.sort();
        Ok(names)
    }

    #[tokio::test]
    async fn an_agent_sees_only_the_tools_its_token_has_a_scope_for() -> vivuko::Result<()> {
        let app = blog().await?;

        assert_eq!(names(&app.agent("reader-token")).await?, ["read_post"]);
        assert_eq!(
            names(&app.agent("editor-token")).await?,
            ["read_draft", "read_post"]
        );
        Ok(())
    }

    #[tokio::test]
    async fn a_token_without_scopes_sees_no_tools() -> vivuko::Result<()> {
        let app = blog().await?;
        let newcomer = app.agent("newcomer-token");

        assert!(newcomer.tools().await?.is_empty());

        let answer = newcomer.call("read_post", json!({ "id": 1 })).await?;
        assert_eq!(answer.code(), Some("R4003"));
        Ok(())
    }

    #[tokio::test]
    async fn calling_a_tool_outside_the_scope_is_refused_and_does_not_run() -> vivuko::Result<()> {
        let app = blog().await?;

        let refused = app
            .agent("reader-token")
            .call("read_draft", json!({ "id": 7 }))
            .await?;
        assert!(refused.is_error());
        assert_eq!(refused.code(), Some("R4003"));
        assert_eq!(DRAFTS_READ.load(Ordering::SeqCst), 0);

        let allowed = app
            .agent("editor-token")
            .call("read_draft", json!({ "id": 7 }))
            .await?;
        assert_eq!(allowed.json(), &json!(7));
        assert_eq!(DRAFTS_READ.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[tokio::test]
    async fn a_client_is_told_that_its_scope_is_too_small() -> vivuko::Result<()> {
        let app = blog().await?;
        let call = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "read_draft",
                "arguments": { "id": 7 },
                "_meta": {
                    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                    "io.modelcontextprotocol/clientCapabilities": {}
                }
            }
        });

        let refused = app
            .post("/mcp")
            .header("authorization", "Bearer reader-token")
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2026-07-28")
            .header("mcp-method", "tools/call")
            .header("mcp-name", "read_draft")
            .json(call)
            .send()
            .await?;

        assert_eq!(refused.status(), 403);
        assert_eq!(refused.code(), Some("R4003"));
        let challenge = refused.header("www-authenticate").unwrap_or_default();
        assert!(challenge.starts_with("Bearer"));
        assert!(challenge.contains("insufficient_scope"));
        Ok(())
    }

    #[tokio::test]
    async fn a_wrong_or_missing_token_gets_nothing() -> vivuko::Result<()> {
        let app = blog().await?;
        let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });

        let without = app.post("/mcp").json(list.clone()).send().await?;
        assert_eq!(without.status(), 401);
        assert_eq!(without.code(), Some("R4001"));
        let challenge = without.header("www-authenticate").unwrap_or_default();
        assert!(challenge.starts_with("Bearer"));

        for wrong in [
            "Bearer wrong-token",
            "Bearer reader-toke",
            "Bearer reader-token-2",
            "Bearer READER-TOKEN",
            "Bearer ",
            "Basic reader-token",
            "reader",
        ] {
            let response = app
                .post("/mcp")
                .header("authorization", wrong)
                .json(list.clone())
                .send()
                .await?;
            assert_eq!(response.status(), 401, "{wrong}");
            assert_eq!(response.code(), Some("R4001"), "{wrong}");
            let challenge = response.header("www-authenticate").unwrap_or_default();
            assert!(challenge.starts_with("Bearer"), "{wrong}");
            assert!(!response.text().contains("read_post"), "{wrong}");
            assert!(!response.text().contains("reader-token"), "{wrong}");
        }
        Ok(())
    }
}
