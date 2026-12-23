#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;
    use vivuko_macros::chain;
    use vivuko_server::{AppParts, router};

    mod root {
        use vivuko_macros::{error_page, layout};
        use vivuko_render::View;
        use vivuko_server::Failure;

        #[layout]
        pub fn layout(children: View) -> View {
            View::element(
                "main",
                vec![
                    View::title("Blog"),
                    View::meta("description", "All posts"),
                    View::meta("author", "Ana"),
                    children,
                ],
            )
        }

        #[error_page]
        pub fn error(failure: Failure) -> View {
            View::text(format!("root {} {}", failure.status(), failure.code()))
        }
    }

    mod admin {
        use vivuko_macros::{error_page, layout, loader};
        use vivuko_render::View;
        use vivuko_server::Failure;

        #[loader]
        pub async fn load() -> vivuko::Result<()> {
            Err(vivuko::forbidden())
        }

        #[layout]
        pub fn layout(children: View) -> View {
            View::element("section", vec![children])
        }

        #[error_page]
        pub fn error(failure: Failure) -> View {
            View::text(format!("admin {} {}", failure.status(), failure.code()))
        }
    }

    mod missing {
        use vivuko_macros::{loader, page};
        use vivuko_render::View;

        #[loader]
        pub async fn load() -> vivuko::Result<String> {
            Err(vivuko::not_found())
        }

        #[page]
        pub fn page(title: String) -> View {
            View::text(title)
        }
    }

    mod payment {
        use vivuko_macros::{loader, page};
        use vivuko_render::View;

        #[loader]
        pub async fn load() -> vivuko::Result<String> {
            Err(
                vivuko::Error::new("APP-PAY-001", "card 4242 was declined by the bank")
                    .with_source(std::io::Error::other("password=hunter2")),
            )
        }

        #[page]
        pub fn page(title: String) -> View {
            View::text(title)
        }
    }

    mod first {
        use vivuko_macros::page;
        use vivuko_render::View;

        #[page]
        pub fn page() -> View {
            View::element(
                "h1",
                vec![
                    View::title("First"),
                    View::meta("description", "One post"),
                    View::text("Hello"),
                ],
            )
        }
    }

    mod hostile {
        use vivuko_macros::page;
        use vivuko_render::View;

        #[page]
        pub fn page() -> View {
            View::element(
                "h1",
                vec![
                    View::title("</title><script>alert(1)</script>"),
                    View::meta("description", r#""><script>alert(2)</script>"#),
                ],
            )
        }
    }

    async fn open(app: Router, path: &str) -> (u16, String) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let answer = app.oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn a_failing_page_shows_the_nearest_error_page_inside_its_layouts() {
        let app = router(AppParts::new().page(
            "/admin/posts",
            chain![
                root { layout, error },
                admin { layout, error },
                missing { load, page }
            ],
        ));

        let (status, html) = open(app, "/admin/posts").await;

        assert_eq!(status, 404);
        assert!(
            html.contains("<main><section>admin 404 R1401</section></main>"),
            "{html}"
        );
    }

    #[tokio::test]
    async fn a_layout_that_fails_itself_is_replaced_by_the_error_page_above_it() {
        let app = router(AppParts::new().page(
            "/admin",
            chain![
                root { layout, error },
                admin {
                    load,
                    layout,
                    error
                },
                first { page }
            ],
        ));

        let (status, html) = open(app, "/admin").await;

        assert_eq!(status, 403);
        assert!(html.contains("<main>root 403 R3001</main>"), "{html}");
        assert!(!html.contains("Hello"), "{html}");
    }

    #[tokio::test]
    async fn without_an_error_page_the_visitor_sees_the_code_and_no_details() {
        let app = router(AppParts::new().page("/pay", chain![payment { load, page }]));

        let (status, html) = open(app, "/pay").await;

        assert_eq!(status, 500);
        assert!(html.contains("APP-PAY-001"), "{html}");
        for secret in ["4242", "declined", "hunter2"] {
            assert!(!html.contains(secret), "{html}");
        }
    }

    #[tokio::test]
    async fn the_innermost_title_and_description_win_and_the_rest_stays() {
        let app =
            router(AppParts::new().page("/posts/first", chain![root { layout }, first { page }]));

        let (status, html) = open(app, "/posts/first").await;

        assert_eq!(status, 200);
        let (head, body) = html.split_once("</head>").unwrap();
        assert!(head.contains("<title>First</title>"), "{html}");
        assert!(
            head.contains(r#"<meta name="description" content="One post">"#),
            "{html}"
        );
        assert!(
            head.contains(r#"<meta name="author" content="Ana">"#),
            "{html}"
        );
        assert_eq!(html.matches("<title>").count(), 1);
        assert_eq!(html.matches(r#"name="description""#).count(), 1);
        assert!(body.contains("<main><h1>Hello</h1></main>"), "{html}");
    }

    #[tokio::test]
    async fn a_title_or_description_can_not_leave_its_tag() {
        let app = router(AppParts::new().page("/hostile", chain![hostile { page }]));

        let (_, html) = open(app, "/hostile").await;

        let title = "<title>&lt;/title&gt;&lt;script&gt;alert(1)&lt;/script&gt;</title>";
        let description = r#"content="&quot;&gt;&lt;script&gt;alert(2)&lt;/script&gt;">"#;
        assert!(html.contains(title), "{html}");
        assert!(html.contains(description), "{html}");
    }
}
