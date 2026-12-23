#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use axum::http::request::Parts;
    use serde::Deserialize;
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use vivuko::db::{Db, query};
    use vivuko::types::Uuid;
    use vivuko_macros::loader;
    use vivuko_router::Search;
    use vivuko_server::{AppParts, Extract, State, router};
    use vivuko_testing::{TestDb, compile};

    #[derive(Clone, Default)]
    struct Runs(Arc<AtomicU32>);

    impl Runs {
        fn add(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }

        fn count(&self) -> u32 {
            self.0.load(Ordering::SeqCst)
        }
    }

    #[derive(Search, Deserialize)]
    struct PostSearch {
        tab: Option<String>,
    }

    #[loader]
    async fn chosen(
        search: PostSearch,
        id: u32,
        runs: State<Runs>,
    ) -> vivuko::Result<(u32, Option<String>)> {
        runs.0.add();
        Ok((id, search.tab))
    }

    #[loader]
    async fn title(id: Uuid, db: Db) -> vivuko::Result<String> {
        let row = query!("select title from posts where id = $1", id)
            .fetch_one(&db)
            .await?;
        Ok(row.title)
    }

    struct Language(String);

    impl Extract for Language {
        async fn extract(request: &Parts) -> vivuko::Result<Self> {
            request
                .headers
                .get("accept-language")
                .and_then(|value| value.to_str().ok())
                .map(|value| Self(value.to_owned()))
                .ok_or_else(vivuko::forbidden)
        }
    }

    #[loader]
    async fn greeting(language: Language, runs: State<Runs>) -> vivuko::Result<String> {
        runs.0.add();
        Ok(language.0)
    }

    async fn send(app: &Router, request: Request<Body>) -> (u16, Value) {
        let answer = app.clone().oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn open(app: &Router, path: &str) -> (u16, Value) {
        send(app, Request::get(path).body(Body::empty()).unwrap()).await
    }

    #[tokio::test]
    async fn a_loader_gets_the_param_and_the_search_it_names_in_any_order() {
        let app = router(
            AppParts::new()
                .state(Runs::default())
                .route("/posts/{id}", chosen::handler()),
        );

        assert_eq!(
            open(&app, "/posts/7?tab=comments").await,
            (200, json!([7, "comments"]))
        );
        assert_eq!(open(&app, "/posts/8").await, (200, json!([8, null])));
    }

    #[tokio::test]
    async fn a_param_of_the_wrong_type_is_not_found_and_the_loader_does_not_run() {
        let runs = Runs::default();
        let app = router(
            AppParts::new()
                .state(runs.clone())
                .route("/posts/{id}", chosen::handler()),
        );

        for path in [
            "/posts/abc",
            "/posts/-1",
            "/posts/99999999999",
            "/posts/7%00",
        ] {
            let (status, body) = open(&app, path).await;
            assert_eq!(status, 404, "{path}");
            assert_eq!(body["error"]["code"], "R1401", "{path}");
        }
        assert_eq!(runs.count(), 0);
    }

    #[tokio::test]
    async fn a_loader_that_names_the_database_reads_from_it() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let id: Uuid = "0190163d-8694-739b-aea5-966000000001".parse().unwrap();
        query!(
            "insert into posts (id, title, summary, likes) values ($1, 'First', '', 0)",
            id
        )
        .execute(database.db())
        .await?;
        let app = router(
            AppParts::new()
                .state(database.db().clone())
                .route("/posts/{id}", title::handler()),
        );

        assert_eq!(
            open(&app, &format!("/posts/{id}")).await,
            (200, json!("First"))
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_extractor_of_your_own_can_refuse_before_the_loader_runs() {
        let runs = Runs::default();
        let app = router(
            AppParts::new()
                .state(runs.clone())
                .route("/hello", greeting::handler()),
        );

        let (status, body) = open(&app, "/hello").await;
        assert_eq!(status, 403);
        assert_eq!(body["error"]["code"], "R3001");
        assert_eq!(runs.count(), 0);

        let request = Request::get("/hello")
            .header("accept-language", "cs")
            .body(Body::empty())
            .unwrap();
        assert_eq!(send(&app, request).await, (200, json!("cs")));
        assert_eq!(runs.count(), 1);
    }

    #[test]
    fn an_argument_that_nothing_can_provide_does_not_compile() -> vivuko::Result<()> {
        let source = "use vivuko_macros::loader;

pub struct Draft;

#[loader]
pub async fn load(id: u32, draft: Draft) -> vivuko::Result<u32> {
    let _ = draft;
    Ok(id)
}
";
        let refused = compile(source)?;
        assert!(!refused.passes());
        assert_eq!(refused.code(), Some("E0277"));
        assert_eq!(refused.line(), Some(6));
        assert!(refused.message().contains("Draft"), "{}", refused.message());

        let complete = compile(&source.replace("draft: Draft", "draft: vivuko::db::Db"))?;
        assert!(complete.passes(), "{}", complete.message());
        Ok(())
    }
}
