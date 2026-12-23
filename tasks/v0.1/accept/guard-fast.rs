#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use vivuko_testing::{FixtureApp, Run};

    fn slop(run: &Run) -> vivuko::Result<Vec<String>> {
        Ok(run
            .report()?
            .diagnostics
            .into_iter()
            .filter(|found| found.code.starts_with("G3-"))
            .map(|found| {
                let at = found.location.unwrap();
                format!("{} {}:{}", found.code, at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn a_clean_app_passes_without_a_finding() -> vivuko::Result<()> {
        let run = FixtureApp::copy("blog")?.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.report()?.diagnostics, []);
        Ok(())
    }

    #[test]
    fn one_report_has_the_findings_of_every_check_with_fix_and_proof() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/news.rs",
            r#"use vivuko::prelude::*;

const API_KEY: &str = "9f8b2c7e4d1a6053b7e2c41d";

#[loader]
async fn load() -> Result<usize> {
    let first = API_KEY.chars().next().unwrap();
    std::fs::read_to_string("news.txt").ok();
    Ok(first.len_utf8()  )
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let found = run.report()?.diagnostics;
        let codes: BTreeSet<&str> = found.iter().map(|one| one.code.as_str()).collect();
        assert_eq!(
            codes,
            BTreeSet::from([
                "G1-FMT",
                "G2-CLIPPY",
                "G3-SWALLOWED-ERROR",
                "G4-SECRET-LITERAL",
            ])
        );
        for one in &found {
            assert_eq!(one.location.as_ref().unwrap().file, "src/routes/news.rs");
            assert!(one.fix.is_some(), "{}", one.code);
            assert!(one.verify.is_some(), "{}", one.code);
            assert!(!one.evidence.is_empty(), "{}", one.code);
            assert!(!one.forbidden_fixes.is_empty(), "{}", one.code);
        }
        Ok(())
    }

    #[test]
    fn a_thrown_away_error_is_found_and_a_used_one_is_not() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/news.rs",
            r#"use vivuko::prelude::*;

async fn announce() -> Result<()> {
    Ok(())
}

#[loader]
async fn load() -> Result<usize> {
    std::fs::read_to_string("news.txt").ok();
    let _ = announce().await;
    let kept = std::fs::read_to_string("news.txt").ok();
    announce().await?;
    Ok(kept.map_or(0, |text| text.len()))
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            slop(&run)?,
            [
                "G3-SWALLOWED-ERROR src/routes/news.rs:9",
                "G3-SWALLOWED-ERROR src/routes/news.rs:10",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_loader_or_function_that_only_pretends_to_work_is_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/news.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<Vec<String>> {
    Ok(vec![])
}

#[server]
#[public]
async fn count() -> Result<u32> {
    Ok(Default::default())
}

fn headlines(show: bool) -> Result<Vec<String>> {
    if show {
        return Ok(vec!["Open".to_owned()]);
    }
    Ok(vec![])
}

#[server]
#[public]
async fn latest() -> Result<Vec<String>> {
    headlines(true)
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            slop(&run)?,
            [
                "G3-PLACEHOLDER src/routes/news.rs:5",
                "G3-PLACEHOLDER src/routes/news.rs:11",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_test_that_proves_nothing_waits_or_is_skipped_is_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "tests/weak.rs",
            r#"use std::time::Duration;

#[test]
fn a_sum_is_never_compared() {
    let total = 1 + 1;
    drop(total);
}

#[test]
fn a_constant_is_always_true() {
    assert!(true);
}

#[test]
fn a_number_is_read_but_not_compared() {
    assert!("7".parse::<u8>().is_ok());
}

#[tokio::test]
async fn a_pause_hides_a_race() {
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(1 + 1, 2);
}

#[test]
#[ignore]
fn a_skipped_sum_has_no_reason() {
    assert_eq!(1 + 1, 2);
}

#[test]
#[ignore = "needs a printer, issue 12"]
fn a_skipped_sum_has_a_reason() {
    assert_eq!("7".parse::<u8>(), Ok(7));
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            slop(&run)?,
            [
                "G3-HOLLOW-TEST tests/weak.rs:4",
                "G3-HOLLOW-TEST tests/weak.rs:10",
                "G3-HOLLOW-TEST tests/weak.rs:15",
                "G3-SLEEP-IN-TEST tests/weak.rs:21",
                "G3-IGNORE-NO-REASON tests/weak.rs:26",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_file_that_is_no_valid_rust_does_not_hide_other_findings() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write("src/routes/broken.rs", "fn page( -> {\n")?;
        app.write(
            "src/routes/news.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(slop(&run)?, ["G3-SWALLOWED-ERROR src/routes/news.rs:5"]);
        let broken = run
            .report()?
            .diagnostics
            .into_iter()
            .filter_map(|found| found.location)
            .find(|at| at.file == "src/routes/broken.rs");
        assert_eq!(broken.map(|at| at.line), Some(1));
        Ok(())
    }
}
