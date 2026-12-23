#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use vivuko_macros::server;
    use vivuko_server::{AppParts, State, router};
    use vivuko_testing::compile;

    #[derive(Clone, Default)]
    struct Runs(Arc<AtomicU32>);

    #[server]
    #[effect(read)]
    async fn score(id: u32, times: u32, runs: State<Runs>) -> vivuko::Result<u32> {
        if id != 7 {
            return Err(vivuko::not_found());
        }
        runs.0.0.fetch_add(1, Ordering::SeqCst);
        Ok(id * times)
    }

    fn app(runs: &Runs) -> Router {
        router(
            AppParts::new()
                .state(runs.clone())
                .server_fn(score::function()),
        )
    }

    async fn send(app: &Router, method: &str, path: &str, body: String) -> (u16, Option<Value>) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "blog.test")
            .header("origin", "https://blog.test")
            .header("sec-fetch-site", "same-origin")
            .header("content-type", "application/json")
            .header("x-vivuko-rpc", "1")
            .body(Body::from(body))
            .unwrap();
        let answer = app.clone().oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).ok())
    }

    #[tokio::test]
    async fn a_server_function_gives_the_same_answer_over_http_and_in_rust() -> vivuko::Result<()> {
        let runs = Runs::default();
        let app = app(&runs);

        let body = json!({ "times": 2, "id": 7 }).to_string();
        assert_eq!(score::PATH, format!("/_fn/{}", score::ID));
        assert_eq!(
            send(&app, "POST", score::PATH, body).await,
            (200, Some(json!({ "ok": 14 })))
        );

        assert_eq!(score(7, 3, State(runs.clone())).await?, 21);
        assert_eq!(runs.0.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[tokio::test]
    async fn an_error_of_the_function_answers_with_its_status_and_code() {
        let body = json!({ "id": 8, "times": 1 }).to_string();
        let (status, answer) = send(&app(&Runs::default()), "POST", score::PATH, body).await;
        let answer = answer.unwrap();
        assert_eq!(status, 404);
        assert_eq!(answer["error"]["code"], "R1401");
        assert_eq!(answer.get("ok"), None);
    }

    #[tokio::test]
    async fn opening_the_address_of_a_function_does_not_run_it() {
        let runs = Runs::default();
        let app = app(&runs);
        for method in ["GET", "HEAD", "PUT", "DELETE"] {
            let body = json!({ "id": 7, "times": 1 }).to_string();
            let (status, _) = send(&app, method, score::PATH, body).await;
            assert_eq!(status, 405, "{method}");
        }
        let path = format!("{}?id=7&times=1", score::PATH);
        let (status, _) = send(&app, "GET", &path, String::new()).await;
        assert_eq!(status, 405);
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn the_id_of_a_function_changes_only_with_its_name_or_its_types() {
        fn first() -> &'static str {
            mod blog {
                use vivuko_macros::server;

                #[server]
                pub async fn like(id: u32) -> vivuko::Result<u32> {
                    Ok(id)
                }
            }
            blog::like::ID
        }

        fn after_other_work() -> [&'static str; 2] {
            mod blog {
                use vivuko_macros::server;

                pub const STEP: u32 = 10;

                #[server]
                pub async fn share(id: u32) -> vivuko::Result<u32> {
                    Ok(id)
                }

                /// Likes a post ten times.
                #[server]
                pub async fn like(id: u32) -> vivuko::Result<u32> {
                    Ok(id * STEP)
                }
            }
            [blog::like::ID, blog::share::ID]
        }

        fn with_another_type() -> &'static str {
            mod blog {
                use vivuko_macros::server;

                #[server]
                pub async fn like(id: String) -> vivuko::Result<String> {
                    Ok(id)
                }
            }
            blog::like::ID
        }

        fn in_another_file() -> &'static str {
            mod comments {
                use vivuko_macros::server;

                #[server]
                pub async fn like(id: u32) -> vivuko::Result<u32> {
                    Ok(id)
                }
            }
            comments::like::ID
        }

        let [like, share] = after_other_work();
        assert_eq!(first(), like);
        assert_ne!(first(), share);
        assert_ne!(first(), with_another_type());
        assert_ne!(first(), in_another_file());
    }

    #[test]
    fn a_server_function_that_is_not_async_or_returns_no_result_does_not_compile()
    -> vivuko::Result<()> {
        let source = "use vivuko_macros::server;

#[server]
pub async fn like(id: u32) -> vivuko::Result<u32> {
    Ok(id)
}
";
        let complete = compile(source)?;
        assert!(complete.passes(), "{}", complete.message());

        let not_async = source.replace("async ", "");
        let no_result = source
            .replace("vivuko::Result<u32>", "u32")
            .replace("Ok(id)", "id");
        for wrong in [not_async, no_result] {
            let refused = compile(&wrong)?;
            assert!(!refused.passes(), "{wrong}");
            assert_eq!(refused.code(), Some("S0305"), "{wrong}");
            assert_eq!(refused.line(), Some(4), "{wrong}");
            assert!(refused.message().contains("like"), "{}", refused.message());
        }
        Ok(())
    }
}
