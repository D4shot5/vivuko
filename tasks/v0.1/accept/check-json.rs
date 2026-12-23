#[cfg(test)]
mod tests {
    use vivuko_diag::{Diagnostic, Report};
    use vivuko_testing::FixtureApp;

    const WRONG_NAME: &str = "src/routes/posts/[slug].rs";
    const SAME_URL: &str = "src/routes/posts/{slug}.rs";

    fn check(app: &FixtureApp) -> vivuko::Result<(i32, Report)> {
        let run = app.run(&["check", "--json"])?;
        Ok((run.exit_code(), run.report()?))
    }

    fn place(found: &Diagnostic) -> (&str, &str, usize) {
        let location = found.location.as_ref().unwrap();
        (found.code.as_str(), location.file.as_str(), location.line)
    }

    #[test]
    fn an_app_without_mistakes_has_no_findings() -> vivuko::Result<()> {
        let (exit_code, report) = check(&FixtureApp::copy("blog")?)?;
        assert_eq!((exit_code, report), (0, Report::new()));
        Ok(())
    }

    #[test]
    fn a_mistake_is_reported_with_its_file_line_code_and_fix() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(WRONG_NAME, "")?;

        let (exit_code, report) = check(&app)?;
        assert_eq!(exit_code, 1);
        assert_eq!(report.diagnostics.len(), 1);
        let found = &report.diagnostics[0];
        assert_eq!(place(found), ("S0101", WRONG_NAME, 1));
        let fix = found.fix.as_ref().unwrap().summary.as_deref().unwrap();
        assert!(fix.contains("{slug}.rs"), "{fix}");
        Ok(())
    }

    #[test]
    fn every_mistake_is_in_one_report_in_the_same_order_each_time() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(SAME_URL, "")?;
        app.write(WRONG_NAME, "")?;
        app.write("src/routes/sign-in.rs", "")?;
        app.write("src/routes/sign_in.rs", "")?;

        let (exit_code, first) = check(&app)?;
        assert_eq!(exit_code, 1);
        let codes: Vec<&str> = first
            .diagnostics
            .iter()
            .map(|found| found.code.as_str())
            .collect();
        assert_eq!(codes, ["S0101", "S0102", "S0103"]);
        for _ in 0..3 {
            assert_eq!(check(&app)?.1, first);
        }
        Ok(())
    }

    #[test]
    fn a_person_sees_the_same_mistakes_as_an_agent() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(WRONG_NAME, "")?;
        app.write(SAME_URL, "")?;

        let (exit_code, report) = check(&app)?;
        let person = app.run(&["check"])?;
        assert_eq!(person.exit_code(), exit_code);
        assert_eq!(report.diagnostics.len(), 2);
        for found in &report.diagnostics {
            let (code, file, _) = place(found);
            for part in [code, file, found.message.as_str()] {
                assert!(person.stdout().contains(part), "{part}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_half_written_file_does_not_hide_the_other_mistakes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write("src/routes/posts/new.rs", "pub fn page( {\n")?;
        app.write(WRONG_NAME, "")?;

        let (exit_code, report) = check(&app)?;
        assert_eq!(exit_code, 1);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|found| place(found) == ("S0101", WRONG_NAME, 1)),
            "{report:?}"
        );
        Ok(())
    }
}
