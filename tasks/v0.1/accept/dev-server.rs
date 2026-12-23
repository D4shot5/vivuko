#[cfg(test)]
mod tests {
    use vivuko_testing::FixtureApp;

    const PAGE: &str = "src/routes/index.rs";

    fn page(text: &str) -> String {
        format!(
            r#"use vivuko::prelude::*;

#[page]
fn page() -> View {{
    view! {{ <h1>{text}</h1> }}
}}
"#
        )
    }

    #[tokio::test]
    async fn an_edit_shows_up_at_the_same_address_without_a_restart() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(PAGE, &page(r#""First""#))?;
        let mut dev = app.dev(&[]).await?;
        let address = dev.url().to_owned();
        let (status, body) = dev.get("/").await?;
        assert_eq!(status, 200);
        assert!(body.contains("<h1>First</h1>"));

        app.write(PAGE, &page(r#""Second""#))?;
        assert_eq!(dev.settle().await?.diagnostics, []);
        let (status, body) = dev.get("/").await?;
        assert_eq!(status, 200);
        assert!(body.contains("<h1>Second</h1>"));
        assert_eq!(dev.url(), address);
        Ok(())
    }

    #[tokio::test]
    async fn a_broken_edit_shows_its_error_and_never_the_old_page() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(PAGE, &page(r#""First""#))?;
        let mut dev = app.dev(&[]).await?;
        assert_eq!(dev.get("/").await?.0, 200);

        app.write(PAGE, &page("{missing}"))?;
        let found = dev.settle().await?.diagnostics;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "D0102");
        let at = found[0].location.as_ref().unwrap();
        assert_eq!((at.file.as_str(), at.line), (PAGE, 5));
        assert_eq!(found[0].causes[0].code, "E0425");

        let (status, body) = dev.get("/").await?;
        assert_eq!(status, 500);
        assert!(body.contains("D0102"));
        assert!(body.contains("src/routes/index.rs:5"));
        assert!(!body.contains("<h1>First</h1>"));
        Ok(())
    }

    #[tokio::test]
    async fn the_page_comes_back_after_the_repair() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(PAGE, &page("{missing}"))?;
        let mut dev = app.dev(&[]).await?;
        let (status, body) = dev.get("/").await?;
        assert_eq!(status, 500);
        assert!(body.contains("D0102"));

        app.write(PAGE, &page(r#""Repaired""#))?;
        assert_eq!(dev.settle().await?.diagnostics, []);
        let (status, body) = dev.get("/").await?;
        assert_eq!(status, 200);
        assert!(body.contains("<h1>Repaired</h1>"));
        assert!(!body.contains("D0102"));
        Ok(())
    }

    #[tokio::test]
    async fn several_quick_edits_end_with_the_last_one() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(PAGE, &page(r#""First""#))?;
        let mut dev = app.dev(&[]).await?;
        app.write(PAGE, &page("{missing}"))?;
        app.write(PAGE, &page(r#""Third""#))?;
        app.write("src/routes/about.rs", &page(r#""About""#))?;
        assert_eq!(dev.settle().await?.diagnostics, []);
        assert!(dev.get("/").await?.1.contains("<h1>Third</h1>"));
        let (status, body) = dev.get("/about").await?;
        assert_eq!(status, 200);
        assert!(body.contains("<h1>About</h1>"));
        Ok(())
    }
}
