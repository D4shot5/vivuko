#[cfg(test)]
mod tests {
    use vivuko_testing::FixtureApp;

    const ABOUT: &str = "src/routes/about.rs";

    const UNTIDY: &str = r#"use vivuko::prelude::*;

#[page]
fn page( ) -> View {
    view! { <a href="/posts">"Posts"</a> }
}
"#;

    const TIDY: &str = r#"use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! { <a href=routes::posts::index()>"Posts"</a> }
}
"#;

    const NO_SCOPE: &str = r#"use vivuko::prelude::*;

/// Count the posts.
#[server]
#[tool]
async fn count(_user: Auth) -> Result<usize> {
    Ok(1)
}
"#;

    #[test]
    fn formatting_and_certain_repairs_are_done_for_you() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(ABOUT, UNTIDY)?;
        let run = app.run(&["fix", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.report()?.diagnostics, []);
        assert_eq!(app.read(ABOUT)?, TIDY);
        Ok(())
    }

    #[test]
    fn a_second_run_changes_nothing() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(ABOUT, UNTIDY)?;
        app.write("src/routes/count.rs", NO_SCOPE)?;
        let first = app.run(&["fix", "--json"])?;
        let after_first = [app.read(ABOUT)?, app.read("src/routes/count.rs")?];
        let second = app.run(&["fix", "--json"])?;
        let after_second = [app.read(ABOUT)?, app.read("src/routes/count.rs")?];
        assert_eq!(after_first[0], TIDY);
        assert_eq!(after_second, after_first);
        assert_eq!(second.exit_code(), first.exit_code());
        assert_eq!(second.report()?, first.report()?);
        Ok(())
    }

    #[test]
    fn a_repair_that_needs_a_person_is_left_and_named() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write("src/routes/count.rs", NO_SCOPE)?;
        let run = app.run(&["fix", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(app.read("src/routes/count.rs")?, NO_SCOPE);
        let left: Vec<String> = run
            .report()?
            .diagnostics
            .into_iter()
            .filter(|found| found.code.starts_with("G4-"))
            .map(|found| found.code)
            .collect();
        assert_eq!(left, ["G4-TOOL-NO-SCOPE"]);
        Ok(())
    }

    #[test]
    fn only_changed_files_are_touched_when_asked() -> vivuko::Result<()> {
        let app = FixtureApp::copy("untidy-blog")?;
        let committed = app.read("src/routes/old.rs")?;
        app.write(ABOUT, UNTIDY)?;
        app.run(&["fix", "--changed", "--json"])?;
        assert_eq!(app.read(ABOUT)?, TIDY);
        assert_eq!(app.read("src/routes/old.rs")?, committed);

        app.run(&["fix", "--json"])?;
        assert_ne!(app.read("src/routes/old.rs")?, committed);
        Ok(())
    }

    #[test]
    fn a_file_that_is_no_valid_rust_is_reported_and_left_as_it_is() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let broken = "fn page( -> {\n  <a href=\"/posts\">\n";
        app.write("src/routes/broken.rs", broken)?;
        app.write(ABOUT, UNTIDY)?;
        let run = app.run(&["fix", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(app.read("src/routes/broken.rs")?, broken);
        assert_eq!(app.read(ABOUT)?, TIDY);
        let named = run
            .report()?
            .diagnostics
            .into_iter()
            .filter_map(|found| found.location)
            .any(|at| at.file == "src/routes/broken.rs" && at.line == 1);
        assert!(named);
        Ok(())
    }
}
