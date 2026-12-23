#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use axum::http::response::Parts;
    use serde::Deserialize;
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use vivuko::types::{JsonSchema, Valid, Validate};
    use vivuko_macros::server;
    use vivuko_server::{AppParts, State, router};

    const SAME_SITE: [(&str, &str); 3] = [
        ("origin", "https://blog.test"),
        ("sec-fetch-site", "same-origin"),
        ("x-vivuko-rpc", "1"),
    ];

    #[derive(Clone, Default)]
    struct Runs(Arc<AtomicU32>);

    #[derive(Deserialize, JsonSchema, Validate)]
    struct NewPost {
        #[garde(length(min = 1))]
        title: String,
    }

    #[server]
    #[effect(read)]
    async fn preview(post: Valid<NewPost>, runs: State<Runs>) -> vivuko::Result<u32> {
        if post.title == "missing" {
            return Err(vivuko::not_found().with_source(std::io::Error::other("password=hunter2")));
        }
        Ok(runs.0.0.fetch_add(1, Ordering::SeqCst) + 1)
    }

    fn app(runs: &Runs) -> Router {
        router(
            AppParts::new()
                .state(runs.clone())
                .server_fn(preview::function()),
        )
    }

    async fn call(app: &Router, headers: &[(&str, &str)], body: &Value) -> (Parts, Value) {
        let mut request = Request::post(preview::PATH)
            .header("host", "blog.test")
            .header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::from(body.to_string())).unwrap();
        let (head, body) = app.clone().oneshot(request).await.unwrap().into_parts();
        let body = to_bytes(body, usize::MAX).await.unwrap();
        (head, serde_json::from_slice(&body).unwrap())
    }

    fn example(name: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../schemas/fixtures/rpc.v1/valid")
            .join(name);
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    fn shape(value: &Value) -> Value {
        match value {
            Value::Object(fields) => fields
                .iter()
                .map(|(name, value)| (name.clone(), shape(value)))
                .collect(),
            Value::Array(items) => items.iter().map(shape).collect(),
            Value::String(_) => json!("text"),
            other => other.clone(),
        }
    }

    #[tokio::test]
    async fn a_call_and_its_answer_look_like_the_published_examples() {
        let request = example("request.json");
        assert_eq!(request, json!({ "post": { "title": "First" } }));

        let (head, answer) = call(&app(&Runs::default()), &SAME_SITE, &request).await;

        assert_eq!(head.status.as_u16(), 200);
        assert_eq!(head.headers["x-vivuko-rpc"], "1");
        assert_eq!(head.headers["content-type"], "application/json");
        assert_eq!(answer, json!({ "ok": 1 }));
        assert_eq!(answer, example("answer.json"));
    }

    #[tokio::test]
    async fn every_error_has_the_published_shape_and_no_inner_details() {
        let app = app(&Runs::default());
        for (title, status, code, file) in [
            ("missing", 404, "R1401", "error.json"),
            ("", 422, "R1102", "error-with-fields.json"),
        ] {
            let body = json!({ "post": { "title": title } });
            let (head, answer) = call(&app, &SAME_SITE, &body).await;

            assert_eq!(head.status.as_u16(), status);
            assert_eq!(head.headers["x-vivuko-rpc"], "1");
            assert_eq!(answer["error"]["code"], code);
            let request_id = head.headers["x-request-id"].to_str().unwrap();
            assert_eq!(answer["error"]["request_id"], request_id);
            assert_eq!(shape(&answer), shape(&example(file)));
            assert!(!answer.to_string().contains("hunter2"), "{answer}");
        }
    }

    #[tokio::test]
    async fn a_call_without_a_version_the_server_knows_does_not_run() {
        let runs = Runs::default();
        let app = app(&runs);
        let body = json!({ "post": { "title": "First" } });

        for version in [
            None,
            Some(""),
            Some("0"),
            Some("2"),
            Some("01"),
            Some("1, 2"),
        ] {
            let mut headers = SAME_SITE[..2].to_vec();
            headers.extend(version.map(|version| ("x-vivuko-rpc", version)));
            let (head, answer) = call(&app, &headers, &body).await;
            assert_eq!(head.status.as_u16(), 400, "{version:?}");
            assert_eq!(answer["error"]["code"], "R1101", "{version:?}");
        }
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_call_from_another_site_does_not_run() {
        let runs = Runs::default();
        let app = app(&runs);
        let body = json!({ "post": { "title": "First" } });

        for (origin, site) in [
            ("https://evil.test", "cross-site"),
            ("https://evil.test", "same-origin"),
            ("https://blog.test", "cross-site"),
            ("https://blog.test.evil.test", "cross-site"),
            ("https://other.blog.test", "same-site"),
            ("https://shop.blog.test", "same-origin"),
            ("https://notblog.test", "same-origin"),
            ("null", "cross-site"),
        ] {
            let headers = [
                ("origin", origin),
                ("sec-fetch-site", site),
                ("x-vivuko-rpc", "1"),
            ];
            let (head, answer) = call(&app, &headers, &body).await;
            assert_eq!(head.status.as_u16(), 403, "{origin} {site}");
            assert_eq!(answer["error"]["code"], "R3002", "{origin} {site}");
        }
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
    }
}
