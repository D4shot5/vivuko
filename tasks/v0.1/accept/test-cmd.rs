#[cfg(test)]
mod tests {
    use vivuko_testing::{FixtureApp, Run};

    const PASSES: &str = "#[test]
fn one_and_one_is_two() {
    assert_eq!(1 + 1, 2);
}
";

    const FAILS: &str = "#[test]
fn one_and_one_is_three() {
    assert_eq!(1 + 1, 3);
}
";

    fn app(index: &str, about: &str) -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("minimal")?;
        for (file, tests) in [("index", index), ("about", about)] {
            app.write(&format!("src/routes/{file}.rs"), tests)?;
        }
        Ok(app)
    }

    fn messages(run: &Run) -> vivuko::Result<Vec<String>> {
        let found = run.report()?.diagnostics;
        Ok(found.into_iter().map(|one| one.message).collect())
    }

    #[test]
    fn a_failed_test_is_a_finding_on_the_line_of_its_assert() -> vivuko::Result<()> {
        let run = app(PASSES, FAILS)?.run(&["test", "--json"])?;

        assert_eq!(run.exit_code(), 1);
        let found = run.report()?.diagnostics;
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("one_and_one_is_three"));
        let at = found[0].location.as_ref().unwrap();
        assert_eq!((at.file.as_str(), at.line), ("src/routes/about.rs", 3));
        Ok(())
    }

    #[test]
    fn an_app_whose_tests_pass_gives_an_empty_report() -> vivuko::Result<()> {
        let run = app(PASSES, PASSES)?.run(&["test", "--json"])?;

        assert_eq!(run.exit_code(), 0);
        assert_eq!(messages(&run)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn only_the_tests_of_the_named_route_run() -> vivuko::Result<()> {
        let app = app(PASSES, FAILS)?;

        let index = app.run(&["test", "index", "--json"])?;
        assert_eq!(index.exit_code(), 0);
        assert_eq!(messages(&index)?, Vec::<String>::new());

        let about = app.run(&["test", "about", "--json"])?;
        assert_eq!(about.exit_code(), 1);
        assert_eq!(messages(&about)?.len(), 1);
        Ok(())
    }

    #[test]
    fn a_route_that_does_not_exist_is_wrong_usage_and_runs_nothing() -> vivuko::Result<()> {
        let run = app(FAILS, FAILS)?.run(&["test", "no-such-route", "--json"])?;

        assert_eq!((run.exit_code(), run.stdout()), (2, ""));
        assert!(run.stderr().contains("no-such-route"), "{}", run.stderr());
        Ok(())
    }
}
