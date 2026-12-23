#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::{HeaderMap, Request};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use vivuko_macros::{loader, public};
    use vivuko_policy::{Actor, Auth, Policy};
    use vivuko_server::{AppParts, AuthProvider, State, router};
    use vivuko_testing::compile;

    #[derive(Clone, Default)]
    struct Runs(Arc<AtomicU32>);

    struct Names;

    impl AuthProvider for Names {
        async fn actor(&self, headers: &HeaderMap) -> vivuko::Result<Option<Actor>> {
            match headers.get("x-name").and_then(|name| name.to_str().ok()) {
                Some("ana") => Ok(Some(Actor::user("ana", &["editor"]))),
                Some("broken") => Err(vivuko::Error::new(
                    "APP-LOGIN-001",
                    "the session store at 127.0.0.1 refused the connection",
                )),
                _ => Ok(None),
            }
        }
    }

    #[loader]
    async fn drafts(user: Auth, runs: State<Runs>) -> vivuko::Result<String> {
        runs.0.0.fetch_add(1, Ordering::SeqCst);
        Ok(user.id().to_owned())
    }

    #[public]
    #[loader]
    async fn greeting(user: Option<Auth>) -> vivuko::Result<Option<String>> {
        Ok(user.map(|user| user.id().to_owned()))
    }

    fn parts(runs: &Runs) -> AppParts {
        AppParts::new()
            .state(runs.clone())
            .route("/drafts", drafts::handler())
            .route("/greeting", greeting::handler())
    }

    fn app(runs: &Runs) -> vivuko::Result<Router> {
        let policy = Policy::builder().role("editor", &["posts:write"]).build()?;
        Ok(router(parts(runs).auth(policy, Names)))
    }

    async fn open(app: &Router, path: &str, name: Option<&str>) -> (u16, Value) {
        let mut request = Request::get(path);
        if let Some(name) = name {
            request = request.header("x-name", name);
        }
        let request = request.body(Body::empty()).unwrap();
        let answer = app.clone().oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn a_function_that_asks_for_auth_gets_the_user_who_calls() -> vivuko::Result<()> {
        let app = app(&Runs::default())?;
        assert_eq!(
            open(&app, "/drafts", Some("ana")).await,
            (200, json!("ana"))
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_unknown_caller_gets_401_and_the_function_does_not_run() -> vivuko::Result<()> {
        let runs = Runs::default();
        let no_provider = router(parts(&runs));
        for (app, name) in [
            (app(&runs)?, None),
            (app(&runs)?, Some("mallory")),
            (app(&runs)?, Some("")),
            (no_provider, Some("ana")),
        ] {
            let (status, body) = open(&app, "/drafts", name).await;
            assert_eq!(status, 401, "{name:?}");
            assert_eq!(body["error"]["code"], "R3003", "{name:?}");
        }
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn a_login_check_that_fails_lets_nobody_in_and_shows_no_details() -> vivuko::Result<()> {
        let runs = Runs::default();
        let (status, body) = open(&app(&runs)?, "/drafts", Some("broken")).await;

        assert_eq!(status, 500);
        assert_eq!(body["error"]["code"], "APP-LOGIN-001");
        assert!(!body.to_string().contains("127.0.0.1"), "{body}");
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn a_public_function_answers_with_and_without_a_user() -> vivuko::Result<()> {
        let app = app(&Runs::default())?;
        assert_eq!(open(&app, "/greeting", None).await, (200, Value::Null));
        assert_eq!(
            open(&app, "/greeting", Some("ana")).await,
            (200, json!("ana"))
        );
        Ok(())
    }

    #[test]
    fn only_a_public_function_may_run_without_the_user_it_names() -> vivuko::Result<()> {
        let source = "use vivuko_macros::{loader, public};
use vivuko_policy::Auth;

#[public]
#[loader]
pub async fn greeting(user: Option<Auth>) -> vivuko::Result<bool> {
    Ok(user.is_some())
}
";
        let complete = compile(source)?;
        assert!(complete.passes(), "{}", complete.message());

        let not_public = compile(&source.replace("#[public]", ""))?;
        assert!(!not_public.passes());
        assert_eq!(not_public.line(), Some(6));
        assert!(
            not_public.message().contains("#[public]"),
            "{}",
            not_public.message()
        );

        let both = source
            .replace("Option<Auth>", "Auth")
            .replace("user.is_some()", "user.id().is_empty()");
        let both = compile(&both)?;
        assert!(!both.passes());
        assert!(both.message().contains("#[public]"), "{}", both.message());
        Ok(())
    }
}
