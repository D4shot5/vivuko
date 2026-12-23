#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::body::{Body, to_bytes};
    use axum::http::{Method, Request};
    use axum::{Router, routing::any};
    use serde_json::Value;
    use tower::ServiceExt;
    use vivuko_server::SameOrigin;

    const CHANGES: [Method; 4] = [Method::POST, Method::PUT, Method::PATCH, Method::DELETE];
    const OWN: &str = "https://blog.example";

    struct Answer {
        status: u16,
        body: String,
        writes: usize,
    }

    async fn send(method: Method, headers: &[(&str, &str)]) -> Answer {
        let writes = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&writes);
        let app = Router::new()
            .route(
                "/posts",
                any(move || async move {
                    seen.fetch_add(1, Ordering::SeqCst);
                    "done"
                }),
            )
            .layer(SameOrigin::new());
        let mut request = Request::builder()
            .method(method)
            .uri("/posts")
            .header("host", "blog.example");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let answer = app
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), 4096).await.unwrap();
        Answer {
            status,
            body: String::from_utf8(body.to_vec()).unwrap(),
            writes: writes.load(Ordering::SeqCst),
        }
    }

    fn from<'a>(origin: &'a str, site: &'a str) -> [(&'a str, &'a str); 3] {
        [
            ("origin", origin),
            ("sec-fetch-site", site),
            ("cookie", "session=ana"),
        ]
    }

    #[tokio::test]
    async fn a_change_from_another_site_is_refused_before_it_runs() {
        for method in CHANGES {
            for (origin, site) in [
                ("https://evil.example", "cross-site"),
                ("https://evil.example", "same-origin"),
                (OWN, "cross-site"),
                (OWN, "none"),
                ("https://shop.blog.example", "same-site"),
                ("https://shop.blog.example", "same-origin"),
                ("https://notblog.example", "same-origin"),
                ("https://blog.example.evil.example", "same-origin"),
                ("https://blog.example:8443", "same-origin"),
                ("https://blog.example@evil.example", "same-origin"),
                ("null", "same-origin"),
                ("", "same-origin"),
            ] {
                let answer = send(method.clone(), &from(origin, site)).await;
                assert_eq!(answer.status, 403, "{method} {origin} {site}");
                assert_eq!(answer.writes, 0, "{method} {origin} {site}");
            }
        }
    }

    #[tokio::test]
    async fn a_change_that_does_not_say_where_it_comes_from_is_refused() {
        let own = from(OWN, "same-origin");
        for headers in [&own[1..], &[own[0], own[2]], &own[2..], &[]] {
            let answer = send(Method::POST, headers).await;
            assert_eq!((answer.status, answer.writes), (403, 0), "{headers:?}");
        }
    }

    #[tokio::test]
    async fn a_change_from_the_app_itself_needs_no_token() {
        for method in CHANGES {
            let answer = send(method.clone(), &from(OWN, "same-origin")).await;
            assert_eq!((answer.status, answer.writes), (200, 1), "{method}");
            assert_eq!(answer.body, "done");
        }
    }

    #[tokio::test]
    async fn a_link_from_another_site_still_opens_the_page() {
        for method in [Method::GET, Method::HEAD] {
            let answer = send(method.clone(), &from("https://evil.example", "cross-site")).await;
            assert_eq!((answer.status, answer.writes), (200, 1), "{method}");
        }
    }

    #[tokio::test]
    async fn only_a_bearer_token_replaces_the_check_of_the_origin() {
        let agent = send(Method::POST, &[("authorization", "Bearer agent-token")]).await;
        assert_eq!((agent.status, agent.writes), (200, 1));

        for login in ["Basic YW5hOnNlY3JldA==", "Bearer", "Bearer ", ""] {
            let answer = send(Method::POST, &[("authorization", login)]).await;
            assert_eq!((answer.status, answer.writes), (403, 0), "{login:?}");
        }
    }

    #[tokio::test]
    async fn the_refusal_gives_its_code_and_names_both_headers() {
        let answer = send(Method::POST, &from("https://evil.example", "cross-site")).await;
        let body: Value = serde_json::from_str(&answer.body).unwrap();
        assert_eq!(body["error"]["code"], "R3002");
        let message = body["error"]["message"].as_str().unwrap();
        for part in ["Origin", "Sec-Fetch-Site"] {
            assert!(message.contains(part), "{part}: {message}");
        }
    }
}
