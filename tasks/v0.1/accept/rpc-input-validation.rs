#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use serde::Deserialize;
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use vivuko::types::{JsonSchema, Valid, Validate};
    use vivuko_macros::server;
    use vivuko_server::{AppParts, State, router};
    use vivuko_testing::compile;

    #[derive(Clone, Default)]
    struct Runs(Arc<AtomicU32>);

    #[derive(Deserialize, JsonSchema, Validate)]
    struct Tag {
        #[garde(length(min = 1, max = 20))]
        name: String,
    }

    #[derive(Deserialize, JsonSchema, Validate)]
    struct NewPost {
        #[garde(length(min = 1, max = 100))]
        title: String,
        #[garde(length(max = 200))]
        summary: String,
        #[garde(range(max = 1000))]
        likes: u32,
        #[garde(dive)]
        tags: Vec<Tag>,
    }

    #[server]
    #[effect(read)]
    async fn preview(post: Valid<NewPost>, runs: State<Runs>) -> vivuko::Result<String> {
        runs.0.0.fetch_add(1, Ordering::SeqCst);
        Ok(format!("{} {}", post.title, post.tags.len()))
    }

    fn app(runs: &Runs) -> Router {
        router(
            AppParts::new()
                .state(runs.clone())
                .server_fn(preview::function()),
        )
    }

    async fn call(app: &Router, body: &str) -> (u16, Value) {
        let request = Request::post(preview::PATH)
            .header("host", "blog.test")
            .header("origin", "https://blog.test")
            .header("sec-fetch-site", "same-origin")
            .header("content-type", "application/json")
            .header("x-vivuko-rpc", "1")
            .body(Body::from(body.to_owned()))
            .unwrap();
        let answer = app.clone().oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    fn wrong_fields(answer: &Value) -> Vec<&str> {
        let fields = answer["error"]["fields"].as_array().unwrap();
        for field in fields {
            assert!(!field["message"].as_str().unwrap().is_empty(), "{answer}");
        }
        let mut paths: Vec<&str> = fields
            .iter()
            .map(|field| field["path"].as_str().unwrap())
            .collect();
        paths.sort_unstable();
        paths
    }

    #[tokio::test]
    async fn every_wrong_field_is_named_at_once_and_the_function_does_not_run() {
        let runs = Runs::default();
        let body = json!({ "post": {
        "title": "",
        "summary": "Short",
        "likes": 1001,
        "tags": [{ "name": "rust" }, { "name": "" }],
    } });

        let (status, answer) = call(&app(&runs), &body.to_string()).await;

        assert_eq!(status, 422);
        assert_eq!(answer["error"]["code"], "R1102");
        assert_eq!(
            wrong_fields(&answer),
            ["post.likes", "post.tags[1].name", "post.title"]
        );
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn input_at_the_edge_of_every_rule_still_runs() {
        let runs = Runs::default();
        let title = "é".repeat(50);
        let body = json!({ "post": {
        "title": title,
        "summary": "s".repeat(200),
        "likes": 1000,
        "tags": [],
    } });

        let answer = call(&app(&runs), &body.to_string()).await;

        assert_eq!(answer, (200, json!({ "ok": format!("{title} 0") })));
        assert_eq!(runs.0.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn input_of_the_wrong_shape_names_the_field_and_never_runs() {
        let runs = Runs::default();
        let app = app(&runs);
        let good = json!({ "title": "First", "summary": "", "likes": 1, "tags": [] });
        let mut wrong_type = good.clone();
        wrong_type["likes"] = json!("many");
        let mut missing = good;
        missing.as_object_mut().unwrap().remove("title");

        for (post, path) in [(wrong_type, "post.likes"), (missing, "post.title")] {
            let (status, answer) = call(&app, &json!({ "post": post }).to_string()).await;
            assert_eq!(status, 422, "{answer}");
            assert_eq!(answer["error"]["code"], "R1102", "{answer}");
            assert_eq!(wrong_fields(&answer), [path], "{answer}");
        }

        for body in ["", "{", "null", "[]", "\"post\""] {
            let (status, answer) = call(&app, body).await;
            assert_eq!(status, 422, "{body:?}");
            assert_eq!(answer["error"]["code"], "R1102", "{body:?}");
        }
        assert_eq!(runs.0.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn the_answer_does_not_repeat_what_the_caller_typed() {
        let secret = "hunter2".repeat(40);
        let body = json!({ "post": {
        "title": secret,
        "summary": secret,
        "likes": "hunter2",
        "tags": [],
    } });

        let (status, answer) = call(&app(&Runs::default()), &body.to_string()).await;

        assert_eq!(status, 422);
        assert!(!answer.to_string().contains("hunter2"), "{answer}");
    }

    #[test]
    fn a_valid_value_exists_only_after_its_rules_were_checked() -> vivuko::Result<()> {
        let refused = Valid::check(Tag {
            name: String::new(),
        });
        assert_eq!(refused.err().unwrap().code(), "R1102");
        let checked = Valid::check(Tag {
            name: "rust".to_owned(),
        })?;
        assert_eq!(checked.name, "rust");

        let source = "use vivuko::types::{Valid, Validate};

#[derive(Validate)]
pub struct Tag {
    #[garde(length(min = 1))]
    pub name: String,
}

pub fn make(tag: Tag) -> vivuko::Result<Valid<Tag>> {
    Valid::check(tag)
}
";
        let complete = compile(source)?;
        assert!(complete.passes(), "{}", complete.message());
        for by_hand in ["Ok(Valid(tag))", "Ok(tag.into())"] {
            let by_hand = compile(&source.replace("Valid::check(tag)", by_hand))?;
            assert!(!by_hand.passes());
            assert_eq!(by_hand.line(), Some(10));
        }
        Ok(())
    }
}
