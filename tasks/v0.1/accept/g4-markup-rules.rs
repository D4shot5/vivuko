#[cfg(test)]
mod tests {
    use vivuko_diag::{Confidence, Diagnostic, Edit, FixKind};
    use vivuko_testing::FixtureApp;

    fn found_by_guard_rules(app: &FixtureApp) -> vivuko::Result<Vec<Diagnostic>> {
        let report = app.run(&["check", "--json"])?.report()?;
        Ok(report
            .diagnostics
            .into_iter()
            .filter(|found| found.code.starts_with("G4-"))
            .collect())
    }

    fn findings(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        Ok(found_by_guard_rules(app)?
            .into_iter()
            .map(|found| {
                let at = found.location.unwrap();
                format!("{} {}:{}", found.code, at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn a_link_written_as_a_string_is_found_with_the_route_to_use() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/about.rs",
            r#"use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! {
        <nav>
            <a href="/posts">"Posts"</a>
        </nav>
    }
}
"#,
        )?;
        let run = app.run(&["check", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(findings(&app)?, ["G4-RAW-HREF src/routes/about.rs:7"]);
        let fix = found_by_guard_rules(&app)?.remove(0).fix.unwrap();
        assert_eq!(
            (fix.kind, fix.confidence),
            (FixKind::Edit, Confidence::High)
        );
        assert_eq!(
            fix.edits,
            [Edit::new(7, 21, r#""/posts""#, "routes::posts::index()")]
        );
        Ok(())
    }

    #[test]
    fn a_link_to_a_page_that_does_not_exist_gets_no_guessed_route() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/about.rs",
            r#"use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! { <a href={"/articles"}>"Posts"</a> }
}
"#,
        )?;
        assert_eq!(findings(&app)?, ["G4-RAW-HREF src/routes/about.rs:5"]);
        let fix = found_by_guard_rules(&app)?.remove(0).fix.unwrap();
        assert_eq!(fix.kind, FixKind::Manual);
        assert_eq!(fix.edits, []);
        Ok(())
    }

    #[test]
    fn an_inline_script_and_an_inline_handler_are_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/about.rs",
            r#"use vivuko::prelude::*;

#[page]
fn page() -> View {
    view! {
        <section>
            <script>"track()"</script>
            <button onclick="save()">"Save"</button>
            <img src="/me.png" alt="Me" onError="hide()" />
        </section>
    }
}
"#,
        )?;
        assert_eq!(app.run(&["check", "--json"])?.exit_code(), 1);
        assert_eq!(
            findings(&app)?,
            [
                "G4-INLINE-SCRIPT src/routes/about.rs:7",
                "G4-INLINE-SCRIPT src/routes/about.rs:8",
                "G4-INLINE-SCRIPT src/routes/about.rs:9",
            ]
        );
        Ok(())
    }

    #[test]
    fn typed_links_outside_links_and_plain_text_pass() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/routes/about.rs",
            r##"use vivuko::prelude::*;

const HELP: &str = "<script> and <a href=\"/posts\"> are only text here";

#[page]
fn page() -> View {
    view! {
        <a href=routes::posts::index()>"Posts"</a>
        <a href="https://example.com/posts">"Elsewhere"</a>
        <a href="#top">"Top"</a>
        <p>"Write onclick=\"save()\" and <script> as text"</p>
        <p data-once="true">{HELP}</p>
    }
}
"##,
        )?;
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }
}
