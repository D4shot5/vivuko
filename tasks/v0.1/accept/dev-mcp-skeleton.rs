#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use vivuko_agent::Manifest;
    use vivuko_server::{AppParts, router};
    use vivuko_testing::{DevAgent, FixtureApp};

    fn manifest(routes: &Value, fns: &Value) -> vivuko::Result<Manifest> {
        let text = json!({
            "schema": "vivuko.manifest/1",
            "app": { "name": "blog", "version": "0.1.0" },
            "routes": routes,
            "fns": fns,
            "tools": [],
            "components": [],
            "extensions": []
        });
        Manifest::from_json(&text.to_string())
    }

    fn dev_app(routes: &Value, fns: &Value) -> vivuko::Result<axum::Router> {
        Ok(router(AppParts::new().dev_mcp(manifest(routes, fns)?)))
    }

    fn two_routes() -> Value {
        json!([
            {
                "id": "posts/index",
                "path": "/posts",
                "file": "src/routes/posts/index.rs",
                "kind": "page",
                "params": [],
                "layouts": [],
                "loader": true
            },
            {
                "id": "posts/{id}",
                "path": "/posts/{id}",
                "file": "src/routes/posts/{id}.rs",
                "kind": "page",
                "params": [{ "name": "id", "type": "PostId" }],
                "layouts": [],
                "loader": true
            }
        ])
    }

    fn two_functions() -> Value {
        json!([
            {
                "id": "posts-like-3f9a2c1e",
                "name": "posts::like",
                "file": "src/routes/posts/{id}.rs",
                "effect": "write",
                "public": false,
                "input": { "type": "object" },
                "output": { "type": "integer" }
            },
            {
                "id": "posts-delete-8b04d7e2",
                "name": "posts::delete",
                "file": "src/routes/posts/{id}.rs",
                "effect": "destructive",
                "public": false,
                "input": { "type": "object" },
                "output": true
            }
        ])
    }

    #[tokio::test]
    async fn an_agent_gets_every_route_and_function_of_the_app() -> vivuko::Result<()> {
        let agent = DevAgent::connect(dev_app(&two_routes(), &two_functions())?);

        let tools = agent.tools().await?;
        assert!(tools.contains(&"routes.list".to_owned()));
        assert!(tools.contains(&"fns.list".to_owned()));

        assert_eq!(
            agent.call("routes.list", json!({})).await?,
            json!({ "routes": two_routes() })
        );
        assert_eq!(
            agent.call("fns.list", json!({})).await?,
            json!({ "fns": two_functions() })
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_app_with_no_routes_answers_empty_lists() -> vivuko::Result<()> {
        let agent = DevAgent::connect(dev_app(&json!([]), &json!([]))?);

        assert_eq!(
            agent.call("routes.list", json!({})).await?,
            json!({ "routes": [] })
        );
        assert_eq!(
            agent.call("fns.list", json!({})).await?,
            json!({ "fns": [] })
        );
        Ok(())
    }

    #[tokio::test]
    async fn a_web_page_cannot_talk_to_the_dev_server() -> vivuko::Result<()> {
        let app = dev_app(&two_routes(), &two_functions())?;
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
            "params": {
                "_meta": {
                    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                    "io.modelcontextprotocol/clientCapabilities": {}
                }
            }
        });

        for (host, origin, site, status) in [
            ("localhost", "https://evil.example", "cross-site", 403),
            ("evil.example", "http://evil.example", "same-origin", 403),
            (
                "localhost.evil.example",
                "http://localhost.evil.example",
                "same-origin",
                403,
            ),
            ("localhost", "http://localhost", "same-origin", 200),
            ("127.0.0.1", "http://127.0.0.1", "same-origin", 200),
        ] {
            let request = Request::post("/_dev/mcp")
                .header("host", host)
                .header("origin", origin)
                .header("sec-fetch-site", site)
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream")
                .header("mcp-protocol-version", "2026-07-28")
                .header("mcp-method", "tools/list")
                .body(Body::from(body.to_string()))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status().as_u16(), status, "{host} {origin}");
        }
        Ok(())
    }

    #[test]
    fn a_release_build_does_not_contain_the_dev_server() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let holds_dev_server = |binary: Vec<u8>| {
            let name = b"routes.list";
            binary.windows(name.len()).any(|bytes| bytes == name)
        };

        assert!(holds_dev_server(app.binary("dev")?));
        assert!(!holds_dev_server(app.binary("release")?));
        Ok(())
    }
}
