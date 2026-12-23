#[cfg(test)]
mod tests {
    use vivuko_diag::Diagnostic;
    use vivuko_testing::FixtureApp;

    const OLD: &str = "src/routes/old.rs";
    const NEW: &str = "src/routes/new.rs";
    const BASELINE: &str = ".vivuko/guard/baseline.json";
    const EXCEPTIONS: &str = ".vivuko/guard/exceptions.toml";

    const SWALLOWED: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#;

    const SWALLOWED_TWICE: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#;

    const SWALLOWED_LOWER: &str = r#"use vivuko::prelude::*;

const START: u32 = 1;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(START)
}
"#;

    const REPAIRED: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    Ok(1)
}
"#;

    const EXCUSED: &str = r#"use vivuko::prelude::*;

#[loader]
#[vivuko::exception("EXC-0001")]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#;

    const ENTRY: &str = r#"[[exception]]
id = "EXC-0001"
rule = "G3-SWALLOWED-ERROR"
path = "src/routes/old.rs"
item = "load"
reason = "the news file is optional"
until = "2999-12-31"
approved = "@lead"
"#;

    fn codes(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        let report = app.run(&["guard", "--fast", "--json"])?.report()?;
        Ok(report
            .diagnostics
            .into_iter()
            .filter(Diagnostic::is_error)
            .map(|found| format!("{} {}", found.code, found.location.unwrap().file))
            .collect())
    }

    fn app_with_an_old_finding() -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("minimal")?;
        app.write(OLD, SWALLOWED)?;
        assert_eq!(codes(&app)?, ["G3-SWALLOWED-ERROR src/routes/old.rs"]);
        let run = app.run(&["guard", "ratchet", "--tighten"])?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(codes(&app)?, Vec::<String>::new());
        Ok(app)
    }

    #[test]
    fn an_old_finding_passes_when_it_moves_and_a_new_one_fails() -> vivuko::Result<()> {
        let app = app_with_an_old_finding()?;
        app.write(OLD, SWALLOWED_LOWER)?;
        assert_eq!(codes(&app)?, Vec::<String>::new());

        app.write(OLD, SWALLOWED_TWICE)?;
        assert_eq!(codes(&app)?, ["G3-SWALLOWED-ERROR src/routes/old.rs"]);

        app.write(OLD, SWALLOWED)?;
        app.write(NEW, SWALLOWED)?;
        assert_eq!(codes(&app)?, ["G3-SWALLOWED-ERROR src/routes/new.rs"]);
        Ok(())
    }

    #[test]
    fn the_list_of_old_findings_never_takes_a_new_one() -> vivuko::Result<()> {
        let app = app_with_an_old_finding()?;
        let before = app.read(BASELINE)?;
        app.write(NEW, SWALLOWED)?;
        let run = app.run(&["guard", "ratchet", "--tighten"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(app.read(BASELINE)?, before);
        assert_eq!(codes(&app)?, ["G3-SWALLOWED-ERROR src/routes/new.rs"]);
        Ok(())
    }

    #[test]
    fn a_repaired_finding_cannot_come_back() -> vivuko::Result<()> {
        let app = app_with_an_old_finding()?;
        app.write(OLD, REPAIRED)?;
        let run = app.run(&["guard", "ratchet", "--tighten"])?;
        assert_eq!(run.exit_code(), 0);
        app.write(OLD, SWALLOWED)?;
        assert_eq!(codes(&app)?, ["G3-SWALLOWED-ERROR src/routes/old.rs"]);
        Ok(())
    }

    #[test]
    fn an_exception_needs_both_the_entry_and_the_mark_in_the_code() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(OLD, EXCUSED)?;
        app.write(EXCEPTIONS, ENTRY)?;
        assert_eq!(codes(&app)?, Vec::<String>::new());

        app.write(OLD, REPAIRED)?;
        assert_eq!(
            codes(&app)?,
            ["G9-EXCEPTION-ORPHAN .vivuko/guard/exceptions.toml"]
        );

        app.write(OLD, EXCUSED)?;
        app.write(EXCEPTIONS, "")?;
        assert_eq!(
            codes(&app)?,
            [
                "G9-EXCEPTION-ORPHAN src/routes/old.rs",
                "G3-SWALLOWED-ERROR src/routes/old.rs",
            ]
        );
        Ok(())
    }

    #[test]
    fn an_exception_past_its_end_date_fails_again() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(OLD, EXCUSED)?;
        app.write(EXCEPTIONS, &ENTRY.replace("2999-12-31", "2020-01-31"))?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let found = run.report()?.diagnostics;
        let expired = found
            .iter()
            .find(|one| one.code == "G9-ALLOW-EXPIRED")
            .unwrap();
        assert_eq!(expired.location.as_ref().unwrap().file, EXCEPTIONS);
        assert_eq!(expired.evidence["id"], "EXC-0001");
        assert_eq!(expired.evidence["until"], "2020-01-31");
        Ok(())
    }

    #[test]
    fn an_exception_without_reason_owner_or_end_date_excuses_nothing() -> vivuko::Result<()> {
        for field in ["reason", "approved", "until"] {
            let app = FixtureApp::copy("minimal")?;
            app.write(OLD, EXCUSED)?;
            let entry: String = ENTRY
                .lines()
                .filter(|line| !line.starts_with(field))
                .map(|line| format!("{line}\n"))
                .collect();
            app.write(EXCEPTIONS, &entry)?;
            let run = app.run(&["guard", "--fast", "--json"])?;
            assert_eq!(run.exit_code(), 1, "{field}");
            assert!(
                codes(&app)?.contains(&"G3-SWALLOWED-ERROR src/routes/old.rs".to_owned()),
                "{field}"
            );
        }
        Ok(())
    }
}
