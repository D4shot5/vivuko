#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use axum::Json;
    use axum::http::StatusCode;
    use axum::routing::{get, post};
    use serde_json::{Value, json};
    use tokio::net::TcpStream;
    use vivuko::db::query;
    use vivuko::rand::Rng;
    use vivuko::time::{Clock, Timestamp};
    use vivuko_macros::loader;
    use vivuko_server::AppParts;
    use vivuko_testing::TestApp;

    #[loader]
    async fn now(clock: Arc<dyn Clock>) -> vivuko::Result<Timestamp> {
        Ok(clock.now())
    }

    #[loader]
    async fn draw(mut rng: Rng) -> vivuko::Result<u64> {
        Ok(rng.next_u64())
    }

    fn parts() -> AppParts {
        AppParts::new()
            .route("/now", now::handler())
            .route("/draw", draw::handler())
            .route("/text", get(|| async { "hello" }))
            .route(
                "/echo",
                post(|Json(body): Json<Value>| async move {
                    (StatusCode::CREATED, [("x-kind", "echo")], Json(body))
                }),
            )
    }

    async fn titles(app: &TestApp) -> vivuko::Result<Vec<String>> {
        let rows = query!("select title from posts order by id limit 10")
            .fetch_all(app.db())
            .await?;
        Ok(rows.into_iter().map(|row| row.title).collect())
    }

    #[vivuko::test]
    async fn a_test_gets_a_running_app_as_its_argument(app: TestApp) -> vivuko::Result<()> {
        let answer = app.get("/no-such-page").send().await?;
        assert_eq!(answer.status(), 404);
        assert_eq!(answer.code(), Some("R1401"));
        assert!(titles(&app).await?.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn two_apps_at_once_share_no_port_and_no_rows() -> vivuko::Result<()> {
        let (one, two) = tokio::join!(TestApp::spawn(parts()), TestApp::spawn(parts()));
        let (one, two) = (one?, two?);
        assert_ne!(one.url(), two.url());
        for app in [&one, &two] {
            let address = app.url().strip_prefix("http://").unwrap();
            assert!(address.starts_with("127.0.0.1:"), "{address}");
            assert!(TcpStream::connect(address).await.is_ok(), "{address}");
        }

        query!(
            "insert into posts (id, title, summary, likes)
            values ('0190163d-8694-739b-aea5-966000000001', 'First', '', 0)"
        )
        .execute(one.db())
        .await?;

        assert_eq!(titles(&one).await?, ["First"]);
        assert!(titles(&two).await?.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn the_time_in_the_app_moves_only_when_the_test_moves_it() -> vivuko::Result<()> {
        let app = TestApp::spawn(parts()).await?;
        let start = app.clock().now();

        let before: Value = app.get("/now").send().await?.json()?;
        app.clock().advance(Duration::from_secs(3600));
        let after: Value = app.get("/now").send().await?.json()?;

        let later = start.plus(Duration::from_secs(3600)).unwrap();
        assert_eq!(before, serde_json::to_value(start).unwrap());
        assert_eq!(after, serde_json::to_value(later).unwrap());
        assert_ne!(before, after);
        Ok(())
    }

    #[tokio::test]
    async fn random_numbers_in_the_app_come_from_the_seed_of_the_test() -> vivuko::Result<()> {
        let app = TestApp::spawn(parts()).await?;
        let mut same = Rng::seeded(app.seed());

        let first: u64 = app.get("/draw").send().await?.json()?;

        assert_eq!(first, same.next_u64());
        Ok(())
    }

    #[tokio::test]
    async fn an_answer_gives_its_status_headers_text_json_and_code() -> vivuko::Result<()> {
        let app = TestApp::spawn(parts()).await?;
        let body = json!({ "title": "First" });

        let echo = app
            .post("/echo")
            .header("origin", app.url())
            .header("sec-fetch-site", "same-origin")
            .json(body.clone())
            .send()
            .await?;
        assert_eq!(echo.status(), 201);
        assert_eq!(echo.header("X-Kind"), Some("echo"));
        assert_eq!(echo.header("x-other"), None);
        assert_eq!(echo.text(), r#"{"title":"First"}"#);
        assert_eq!(echo.json::<Value>()?, body);
        assert_eq!(echo.code(), None);

        let text = app.get("/text").send().await?;
        assert_eq!(text.text(), "hello");
        assert!(text.json::<Value>().is_err());

        let foreign = app
            .post("/echo")
            .header("origin", "https://evil.test")
            .header("sec-fetch-site", "cross-site")
            .json(body)
            .send()
            .await?;
        assert_eq!((foreign.status(), foreign.code()), (403, Some("R3002")));
        Ok(())
    }
}
