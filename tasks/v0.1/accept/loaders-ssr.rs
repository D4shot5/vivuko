#[cfg(test)]
mod tests {
    use std::future::{Future, poll_fn};
    use std::pin::pin;
    use std::sync::Arc;
    use std::task::Poll;

    use axum::body::{Body, HttpBody, to_bytes};
    use axum::http::Request;
    use tokio::sync::{Barrier, Notify};
    use tower::ServiceExt;
    use vivuko_macros::chain;
    use vivuko_server::{AppParts, router};
    use vivuko_testing::compile;

    #[derive(Clone)]
    struct Meeting(Arc<Barrier>);

    #[derive(Clone, Default)]
    struct Gate {
        entered: Arc<Notify>,
        open: Arc<Notify>,
    }

    #[derive(Clone)]
    struct Site(&'static str);

    #[derive(Clone)]
    struct Section(&'static str);

    #[derive(Clone)]
    struct Post(&'static str);

    mod root {
        use super::{Meeting, Site};
        use vivuko_macros::{layout, loader};
        use vivuko_render::View;
        use vivuko_server::State;

        #[loader]
        pub async fn load(meeting: State<Meeting>) -> vivuko::Result<Site> {
            meeting.0.0.wait().await;
            Ok(Site("Blog"))
        }

        #[layout]
        pub fn layout(site: Site, children: View) -> View {
            View::element("main", vec![View::text(site.0), children])
        }
    }

    mod section {
        use super::{Meeting, Section};
        use vivuko_macros::{layout, loader};
        use vivuko_render::View;
        use vivuko_server::State;

        #[loader]
        pub async fn load(meeting: State<Meeting>) -> vivuko::Result<Section> {
            meeting.0.0.wait().await;
            Ok(Section("Posts"))
        }

        #[layout]
        pub fn layout(section: Section, children: View) -> View {
            View::element("section", vec![View::text(section.0), children])
        }
    }

    mod post {
        use super::{Meeting, Post};
        use vivuko_macros::{loader, page};
        use vivuko_render::View;
        use vivuko_server::State;

        #[loader]
        pub async fn load(meeting: State<Meeting>) -> vivuko::Result<Post> {
            meeting.0.0.wait().await;
            Ok(Post("First"))
        }

        #[page]
        pub fn page(post: Post) -> View {
            View::element("h1", vec![View::text(post.0)])
        }
    }

    mod slow {
        use super::{Gate, Post};
        use vivuko_macros::{loader, page};
        use vivuko_render::View;
        use vivuko_server::State;

        #[loader]
        pub async fn load(gate: State<Gate>) -> vivuko::Result<Post> {
            gate.0.entered.notify_one();
            gate.0.open.notified().await;
            Ok(Post("Late"))
        }

        #[page]
        pub fn page(post: Post) -> View {
            View::element("h1", vec![View::text(post.0)])
        }
    }

    mod hostile {
        use super::Post;
        use vivuko_macros::{loader, page};
        use vivuko_render::View;

        #[loader]
        pub async fn load() -> vivuko::Result<Post> {
            Ok(Post(r#"</h1><script>alert("1")</script> & more"#))
        }

        #[page]
        pub fn page(post: Post) -> View {
            View::element("h1", vec![View::text(post.0)])
        }
    }

    fn open(path: &str) -> Request<Body> {
        Request::get(path).body(Body::empty()).unwrap()
    }

    async fn text(body: Body) -> String {
        let bytes = to_bytes(body, usize::MAX).await.unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn all_loaders_of_a_page_run_at_the_same_time() {
        let app = router(
            AppParts::new()
                .state(Meeting(Arc::new(Barrier::new(3))))
                .page(
                    "/posts",
                    chain![
                        root { load, layout },
                        section { load, layout },
                        post { load, page }
                    ],
                ),
        );

        let answer = app.oneshot(open("/posts")).await.unwrap();

        assert_eq!(answer.status().as_u16(), 200);
        let html = text(answer.into_body()).await;
        assert!(
            html.contains("<main>Blog<section>Posts<h1>First</h1></section></main>"),
            "{html}"
        );
    }

    #[tokio::test]
    async fn nothing_is_sent_before_the_whole_page_is_ready() {
        let gate = Gate::default();
        let app = router(
            AppParts::new()
                .state(gate.clone())
                .page("/slow", chain![slow { load, page }]),
        );
        let mut answer = pin!(app.oneshot(open("/slow")));
        tokio::select! {
            biased;
            _ = &mut answer => panic!("an answer came before the loader was done"),
            () = gate.entered.notified() => {}
        }
        let waiting =
            poll_fn(|context| Poll::Ready(answer.as_mut().poll(context).is_pending())).await;
        assert!(waiting);

        gate.open.notify_one();
        let answer = answer.await.unwrap();

        let length = answer.body().size_hint().exact();
        let html = text(answer.into_body()).await;
        assert!(html.contains("<h1>Late</h1>"), "{html}");
        assert_eq!(length, Some(html.len().try_into().unwrap()));
    }

    #[tokio::test]
    async fn a_value_with_markup_in_it_shows_as_text() {
        let app = router(AppParts::new().page("/hostile", chain![hostile { load, page }]));

        let answer = app.oneshot(open("/hostile")).await.unwrap();

        let html = text(answer.into_body()).await;
        let shown =
            "<h1>&lt;/h1&gt;&lt;script&gt;alert(&quot;1&quot;)&lt;/script&gt; &amp; more</h1>";
        assert!(html.contains(shown), "{html}");
        assert!(!html.contains("<script>alert"), "{html}");
    }

    #[test]
    fn a_page_that_asks_for_data_no_loader_returns_does_not_compile() -> vivuko::Result<()> {
        let source = "pub struct Post;

pub mod post {
    use super::Post;
    use vivuko_macros::{loader, page};
    use vivuko_render::View;

    #[loader]
    pub async fn load() -> vivuko::Result<Post> {
        Ok(Post)
    }

    #[page]
    pub fn page(_post: Post) -> View {
        View::text(1)
    }
}

pub fn route() -> vivuko_server::Chain {
    vivuko_macros::chain![post { load, page }]
}
";
        let complete = compile(source)?;
        assert!(complete.passes(), "{}", complete.message());

        let without_loader = source.replace("post { load, page }", "post { page }");
        let other_data = source
            .replace("vivuko::Result<Post>", "vivuko::Result<u32>")
            .replace("Ok(Post)", "Ok(1)");
        for wrong in [without_loader, other_data] {
            let refused = compile(&wrong)?;
            assert!(!refused.passes(), "{wrong}");
            assert_eq!(refused.code(), Some("S0401"), "{wrong}");
            assert!(refused.message().contains("Post"), "{}", refused.message());
        }
        Ok(())
    }
}
