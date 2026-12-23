#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::net::TcpListener;

    use vivuko_testing::FixtureApp;

    const PAGE: &str = "src/routes/index.rs";

    fn copy_that_says(text: &str) -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            PAGE,
            &format!(
                r#"use vivuko::prelude::*;

#[page]
fn page() -> View {{
    view! {{ <h1>"{text}"</h1> }}
}}
"#
            ),
        )?;
        Ok(app)
    }

    #[tokio::test]
    async fn three_copies_started_together_each_answer_on_their_own_port() -> vivuko::Result<()> {
        let apps = [
            copy_that_says("One")?,
            copy_that_says("Two")?,
            copy_that_says("Three")?,
        ];
        let auto = ["--port", "auto"];
        let (one, two, three) =
            tokio::try_join!(apps[0].dev(&auto), apps[1].dev(&auto), apps[2].dev(&auto))?;
        let ports: BTreeSet<u16> = [&one, &two, &three]
            .into_iter()
            .map(|dev| {
                let port = dev.url().strip_prefix("http://127.0.0.1:").unwrap();
                port.parse().unwrap()
            })
            .collect();
        assert_eq!(ports.len(), 3);
        assert!(!ports.contains(&0));
        for (dev, text) in [(&one, "One"), (&two, "Two"), (&three, "Three")] {
            let (status, body) = dev.get("/").await?;
            assert_eq!(status, 200);
            assert!(body.contains(&format!("<h1>{text}</h1>")));
        }
        Ok(())
    }

    #[tokio::test]
    async fn stopping_one_copy_leaves_the_other_running() -> vivuko::Result<()> {
        let first = copy_that_says("One")?;
        let second = copy_that_says("Two")?;
        let auto = ["--port", "auto"];
        let (one, mut two) = tokio::try_join!(first.dev(&auto), second.dev(&auto))?;
        let address = two.url().to_owned();
        drop(one);

        let (status, body) = two.get("/").await?;
        assert_eq!(status, 200);
        assert!(body.contains("<h1>Two</h1>"));

        second.write(PAGE, &first.read(PAGE)?.replace("One", "Still here"))?;
        assert_eq!(two.settle().await?.diagnostics, []);
        assert_eq!(two.url(), address);
        assert!(two.get("/").await?.1.contains("<h1>Still here</h1>"));
        Ok(())
    }

    #[test]
    fn a_chosen_port_that_is_taken_is_an_error_and_not_another_port() -> vivuko::Result<()> {
        let taken = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        let app = FixtureApp::copy("minimal")?;
        let run = app.run(&["dev", "--port", &port.to_string(), "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let found = run.report()?.diagnostics;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "D0101");
        assert_eq!(found[0].evidence["port"], port);
        assert_eq!(
            found[0].fix.as_ref().unwrap().summary.as_deref(),
            Some("vivuko dev --port auto")
        );
        Ok(())
    }
}
