#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{Sender, channel};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, Response};
    use axum::routing::{get, post};
    use serde_json::Value;
    use tower::ServiceExt;
    use vivuko_server::{AppParts, router};

    const BODY_LIMIT: usize = 2 * 1024 * 1024;

    struct Answer {
        status: u16,
        head: Response<()>,
        body: Vec<u8>,
    }

    impl Answer {
        fn header(&self, name: &str) -> Option<&str> {
            self.head.headers().get(name)?.to_str().ok()
        }

        fn code(&self) -> Option<String> {
            let body: Value = serde_json::from_slice(&self.body).ok()?;
            Some(body["error"]["code"].as_str()?.to_owned())
        }
    }

    async fn send(app: &Router, request: Request<Body>) -> Answer {
        let (head, body) = app.clone().oneshot(request).await.unwrap().into_parts();
        Answer {
            status: head.status.as_u16(),
            head: Response::from_parts(head, ()),
            body: to_bytes(body, usize::MAX).await.unwrap().to_vec(),
        }
    }

    fn page(path: &str) -> Request<Body> {
        Request::get(path).body(Body::empty()).unwrap()
    }

    fn upload(body: Vec<u8>) -> axum::http::request::Builder {
        Request::post("/upload")
            .header("host", "blog.test")
            .header("origin", "https://blog.test")
            .header("sec-fetch-site", "same-origin")
            .header("content-length", body.len())
    }

    #[derive(Clone)]
    struct Log(Sender<Vec<u8>>);

    impl Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.send(bytes.to_vec()).map_err(io::Error::other)?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_handler_that_never_ends_is_stopped_after_ten_seconds() {
        let app = router(AppParts::new().route("/slow", get(std::future::pending::<String>)));
        let started = tokio::time::Instant::now();

        let answer = send(&app, page("/slow")).await;

        assert_eq!(started.elapsed().as_secs(), 10);
        assert_eq!(answer.status, 503);
        assert_eq!(answer.code().as_deref(), Some("R1001"));
    }

    #[tokio::test]
    async fn a_body_over_the_limit_is_refused_even_when_its_length_header_lies() {
        let app = router(AppParts::new().route(
            "/upload",
            post(|body: String| async move { body.len().to_string() }),
        ));
        let allowed = vec![b'a'; BODY_LIMIT];
        let too_big = vec![b'a'; BODY_LIMIT + 1];

        let request = upload(allowed.clone()).body(Body::from(allowed)).unwrap();
        let answer = send(&app, request).await;
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body, BODY_LIMIT.to_string().as_bytes());

        for declared in [too_big.clone(), vec![b'a']] {
            let request = upload(declared).body(Body::from(too_big.clone())).unwrap();
            let answer = send(&app, request).await;
            assert_eq!(answer.status, 413);
            assert_eq!(answer.code().as_deref(), Some("R1002"));
        }
    }

    #[tokio::test]
    async fn a_panic_answers_500_without_its_message_and_the_app_keeps_working() {
        let app = router(
            AppParts::new()
                .route(
                    "/broken",
                    get(|| async {
                        let password: Result<String, &str> = Err("hunter2");
                        password.unwrap()
                    }),
                )
                .route("/fine", get(|| async { "fine" })),
        );

        let broken = send(&app, page("/broken")).await;
        assert_eq!(broken.status, 500);
        assert_eq!(broken.code().as_deref(), Some("R9001"));
        assert!(!String::from_utf8_lossy(&broken.body).contains("hunter2"));

        let fine = send(&app, page("/fine")).await;
        assert_eq!((fine.status, fine.body.as_slice()), (200, &b"fine"[..]));
    }

    #[tokio::test]
    async fn an_answer_is_compressed_only_for_a_client_that_asks() {
        let text = "the same words again and again ".repeat(1000);
        let expected = text.clone();
        let app = router(AppParts::new().route("/long", get(move || async move { text })));

        let plain = send(&app, page("/long")).await;
        assert_eq!(plain.header("content-encoding"), None);
        assert_eq!(plain.body, expected.as_bytes());

        let request = Request::get("/long")
            .header("accept-encoding", "gzip")
            .body(Body::empty())
            .unwrap();
        let packed = send(&app, request).await;
        assert_eq!(packed.header("content-encoding"), Some("gzip"));
        assert_eq!(packed.body[..2], [0x1f, 0x8b]);
        assert!(packed.body.len() < expected.len() / 10);
    }

    #[tokio::test]
    async fn a_route_gets_the_security_defaults_without_asking_for_them() {
        let runs = Arc::new(AtomicU32::new(0));
        let counted = Arc::clone(&runs);
        let app = router(AppParts::new().route(
            "/upload",
            post(move || async move { counted.fetch_add(1, Ordering::SeqCst).to_string() }),
        ));

        let missing = send(&app, page("/nothing-here")).await;
        assert_eq!(missing.status, 404);
        assert_eq!(missing.code().as_deref(), Some("R1401"));
        assert_eq!(missing.header("x-content-type-options"), Some("nosniff"));
        assert!(missing.header("content-security-policy").is_some());

        let foreign = Request::post("/upload")
            .header("host", "blog.test")
            .header("origin", "https://evil.test")
            .header("sec-fetch-site", "cross-site")
            .body(Body::empty())
            .unwrap();
        let refused = send(&app, foreign).await;
        assert_eq!(refused.status, 403);
        assert_eq!(refused.code().as_deref(), Some("R3002"));
        assert_eq!(runs.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn every_request_leaves_a_trace_with_its_method_and_path() {
        let (sender, lines) = channel();
        let log = Log(sender);
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE)
            .with_writer(move || log.clone())
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        let app = router(AppParts::new().route("/posts", get(|| async { "posts" })));

        send(&app, page("/posts")).await;

        let text = String::from_utf8(lines.try_iter().flatten().collect()).unwrap();
        assert!(text.contains(r#""method":"GET""#), "{text}");
        assert!(text.contains(r#""path":"/posts""#), "{text}");
    }
}
