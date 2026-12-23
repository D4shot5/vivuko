#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use serde_json::{Value, json};
    use vivuko::db::query;
    use vivuko_testing::{FixtureApp, TestApp};

    const ABOUT: &str = r#"use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! { <h1>"About this blog"</h1> }
}
"#;

    async fn dev_routes(app: &TestApp) -> vivuko::Result<Vec<String>> {
        let answer = app.dev_agent().call("routes.list", json!({})).await?;
        Ok(answer["routes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|route| route["path"].as_str().unwrap().to_owned())
            .collect())
    }

    #[test]
    fn the_example_depends_on_vivuko_and_nothing_else() {
        let manifest =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/blog-sqlx/Cargo.toml");
        let output = Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--no-deps",
                "--offline",
                "--format-version",
                "1",
            ])
            .arg("--manifest-path")
            .arg(manifest)
            .output()
            .unwrap();
        let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();

        let blog = metadata["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|package| package["name"] == "blog-sqlx")
            .unwrap();
        let dependencies = blog["dependencies"].as_array().unwrap();
        assert!(!dependencies.is_empty());
        for dependency in dependencies {
            assert_eq!(dependency["name"], "vivuko");
        }
    }

    #[test]
    fn the_example_passes_every_check_as_it_is() -> vivuko::Result<()> {
        let example = FixtureApp::example("blog-sqlx")?;
        for command in [vec!["check"], vec!["test"], vec!["guard", "--fast"]] {
            let mut args = command.clone();
            args.push("--json");
            let run = example.run(&args)?;
            assert_eq!(run.exit_code(), 0, "{command:?}");
            assert!(run.report()?.diagnostics.is_empty(), "{command:?}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_visitor_reads_posts_from_the_database_and_hostile_text_stays_text()
    -> vivuko::Result<()> {
        let app = FixtureApp::example("blog-sqlx")?.start(&[]).await?;
        query!(
            "insert into posts (id, title, summary, likes)
         values ('0190163d-8694-739b-aea5-966c26f8ad91', '<script>alert(1)</script>', '', 0)"
        )
        .execute(app.db())
        .await?;

        for path in ["/posts", "/posts/0190163d-8694-739b-aea5-966c26f8ad91"] {
            let page = app.get(path).send().await?;
            assert_eq!(page.status(), 200, "{path}");
            assert!(
                page.text()
                    .contains("&lt;script&gt;alert(1)&lt;/script&gt;")
            );
            assert!(!page.text().contains("<script>alert(1)"), "{path}");
        }

        let gone = app
            .get("/posts/0190163d-8694-739b-aea5-000000000000")
            .send()
            .await?;
        assert_eq!(gone.status(), 404);
        Ok(())
    }

    #[tokio::test]
    async fn the_route_an_agent_added_is_listed_and_answers() -> vivuko::Result<()> {
        let app = FixtureApp::example("blog-sqlx")?.start(&[]).await?;

        assert_eq!(
            dev_routes(&app).await?,
            ["/", "/archive", "/posts", "/posts/new", "/posts/{id}"]
        );
        assert_eq!(app.get("/archive").send().await?.status(), 200);
        Ok(())
    }

    #[tokio::test]
    async fn a_route_file_an_agent_writes_is_in_the_dev_server_at_the_next_start()
    -> vivuko::Result<()> {
        let example = FixtureApp::example("blog-sqlx")?;
        example.write("src/routes/about.rs", ABOUT)?;

        let app = example.start(&[]).await?;

        assert!(dev_routes(&app).await?.contains(&"/about".to_owned()));
        let page = app.get("/about").send().await?;
        assert_eq!(page.status(), 200);
        assert!(page.text().contains("<h1>About this blog</h1>"));
        Ok(())
    }
}
