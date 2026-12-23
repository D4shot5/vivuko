#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::extract::Path;
    use axum::http::Request;
    use axum::routing::get;
    use serde_json::Value;
    use tokio::sync::Barrier;
    use tower::ServiceExt;
    use vivuko_otel::json_logs;
    use vivuko_server::{AppParts, router};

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

    struct Answer {
        status: u16,
        request_id: String,
        body: Vec<u8>,
    }

    fn start_log() -> (tracing::subscriber::DefaultGuard, Receiver<Vec<u8>>) {
        let (sender, written) = channel();
        let log = Log(sender);
        let guard = tracing::subscriber::set_default(json_logs(move || log.clone()));
        (guard, written)
    }

    fn lines(written: &Receiver<Vec<u8>>) -> Vec<Value> {
        let text = String::from_utf8(written.try_iter().flatten().collect()).unwrap();
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    async fn send(app: &Router, request: Request<Body>) -> Answer {
        let answer = app.clone().oneshot(request).await.unwrap();
        let request_id = answer.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        Answer {
            status: answer.status().as_u16(),
            request_id,
            body: to_bytes(answer.into_body(), usize::MAX)
                .await
                .unwrap()
                .to_vec(),
        }
    }

    fn open(path: &str) -> axum::http::request::Builder {
        Request::get(path)
    }

    #[tokio::test]
    async fn every_log_line_of_a_request_has_its_id_and_its_trace() {
        let (_guard, written) = start_log();
        let app = router(AppParts::new().route(
            "/posts/{id}",
            get(|| async {
                tracing::info!("loading a post");
                "post"
            }),
        ));
        let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
        let request = open("/posts/7")
            .header("traceparent", format!("00-{trace}-00f0670000a902b7-01"))
            .body(Body::empty())
            .unwrap();

        let answer = send(&app, request).await;

        let lines = lines(&written);
        assert!(lines.iter().any(|line| line["message"] == "loading a post"));
        for line in &lines {
            assert_eq!(line["request_id"], answer.request_id.as_str(), "{line}");
            assert_eq!(line["trace_id"], trace, "{line}");
        }
        let finished = lines.iter().find(|line| line["status"] == 200).unwrap();
        assert_eq!(finished["method"], "GET");
        assert_eq!(finished["path"], "/posts/7");
    }

    #[tokio::test]
    async fn requests_that_run_at_the_same_time_keep_their_own_ids() {
        let (_guard, written) = start_log();
        let meeting = Arc::new(Barrier::new(2));
        let app = router(AppParts::new().route(
            "/posts/{id}",
            get(move |Path(id): Path<u32>| async move {
                meeting.wait().await;
                tracing::info!("post {id}");
                meeting.wait().await;
                "post"
            }),
        ));

        let (first, second) = tokio::join!(
            send(&app, open("/posts/1").body(Body::empty()).unwrap()),
            send(&app, open("/posts/2").body(Body::empty()).unwrap()),
        );

        assert_ne!(first.request_id, second.request_id);
        let lines = lines(&written);
        for (answer, message) in [(&first, "post 1"), (&second, "post 2")] {
            let ids: Vec<&Value> = lines
                .iter()
                .filter(|line| line["message"] == message)
                .map(|line| &line["request_id"])
                .collect();
            assert_eq!(ids, [answer.request_id.as_str()], "{message}");
        }
    }

    #[tokio::test]
    async fn an_error_answer_names_the_id_that_finds_its_log_line() {
        let (_guard, written) = start_log();
        let app = router(AppParts::new());

        let answer = send(&app, open("/missing").body(Body::empty()).unwrap()).await;

        assert_eq!(answer.status, 404);
        let body: Value = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(body["error"]["code"], "R1401");
        assert_eq!(body["error"]["request_id"], answer.request_id.as_str());
        let logged = lines(&written)
            .into_iter()
            .find(|line| line["request_id"] == answer.request_id.as_str())
            .unwrap();
        assert_eq!(logged["path"], "/missing");
    }

    #[tokio::test]
    async fn passwords_and_tokens_in_a_request_never_reach_the_log() {
        let (_guard, written) = start_log();
        let app = router(AppParts::new().route("/login", get(|| async { "in" })));
        let request = open("/login?token=hunter2&next=/posts")
            .header("authorization", "Bearer hunter2")
            .header("cookie", "session=hunter2")
            .header("x-api-key", "hunter2")
            .body(Body::empty())
            .unwrap();

        send(&app, request).await;

        let lines = lines(&written);
        assert!(lines.iter().any(|line| line["path"] == "/login"));
        for line in &lines {
            assert!(!line.to_string().contains("hunter2"), "{line}");
        }
    }

    #[tokio::test]
    async fn a_request_id_a_client_made_up_is_not_taken_over() {
        let (_guard, written) = start_log();
        let app = router(AppParts::new().route("/", get(|| async { "home" })));

        let mut seen = Vec::new();
        for forged in ["\"},{\"level\":\"INFO", "same", "same", &"a".repeat(5000)] {
            let request = open("/")
                .header("x-request-id", forged)
                .body(Body::empty())
                .unwrap();
            let answer = send(&app, request).await;
            assert_ne!(answer.request_id, forged);
            assert!(!seen.contains(&answer.request_id));
            seen.push(answer.request_id);
        }

        for line in lines(&written) {
            assert!(seen.iter().any(|id| line["request_id"] == id.as_str()));
        }
    }
}
