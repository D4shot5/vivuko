#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::process::{Command, Output};

    use serde_json::Value;
    use vivuko_testing::FixtureApp;

    fn xtask_guard(extra: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["guard", "--fast", "--json"])
            .args(extra)
            .output()
            .unwrap()
    }

    fn plant_every_mistake(app: &FixtureApp) -> vivuko::Result<()> {
        app.write(
            "crates/small/src/lib.rs",
            r#"//! A small crate.

// adds two numbers
#[rustfmt::skip]
fn add(a: u32, b: u32) -> u32 { a + b }

/// The sum of a number and one.
#[must_use]
pub fn next(number: Option<u32>) -> u32 { add(number.unwrap(), 1) }
"#,
        )?;
        let misspelled = ["rec", "ieve"].concat();
        app.write("docs/note.md", &format!("You {misspelled} a report.\n"))?;
        app.write("js/tests/small.test.ts", "// one\nexport const one = 1;\n")?;
        app.write(
            ".config/small.toml",
            "# the size of a page\npage_size = 20\n",
        )?;
        app.write("docs/bugs/BUG-0001.toml", "id = \"BUG-1\"\n")?;
        app.write("docs/decisions/0001-small.md", "# Small\n")?;
        app.write(".agents/skills/fw-small/SKILL.md", "# Small\n")?;
        app.write("tasks/v0.1/small.toml", "id = \"small\"\n")?;
        app.write(
            ".vivuko/guard/rules.toml",
            "[[rule]]\nid = \"G3-COMMENT\"\n",
        )?;
        app.write("crates/vivuko-diag/codes/S0998.toml", "code = \"S0998\"\n")?;
        app.write(
            "crates/vivuko-diag/codes/S0999.toml",
            r#"code = "S0999"
title = "Something went wrong"
kind = "cause"
severity = "error"
since = "0.1.0"
summary = "Something went wrong."
fix = "write the page"
"#,
        )
    }

    #[test]
    fn every_mistake_the_old_guard_found_is_still_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("framework-repo")?;
        plant_every_mistake(&app)?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let found: BTreeSet<String> = run
            .report()?
            .diagnostics
            .into_iter()
            .map(|one| one.code)
            .collect();
        let missed: Vec<&str> = [
            "G1-ADR-ENTRY",
            "G1-BUG-ENTRY",
            "G1-CONFIG-COMMENT",
            "G1-DIAG-ENTRY",
            "G1-DIAG-MESSAGE",
            "G1-FMT",
            "G1-RULE-ENTRY",
            "G1-SKILL-LINT",
            "G1-TASK-ENTRY",
            "G1-TYPOS",
            "G2-CLIPPY",
            "G3-COMMENT",
            "G3-COMMENT-TS",
            "G3-WORKAROUND",
        ]
        .into_iter()
        .filter(|code| !found.contains(*code))
        .collect();
        assert_eq!(missed, Vec::<&str>::new());
        Ok(())
    }

    #[test]
    fn a_clean_framework_repo_passes_without_a_finding() -> vivuko::Result<()> {
        let run = FixtureApp::copy("framework-repo")?.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.report()?.diagnostics, []);
        Ok(())
    }

    #[test]
    fn the_old_command_gives_the_answer_of_the_new_one() -> vivuko::Result<()> {
        let app = FixtureApp::copy("framework-repo")?;
        plant_every_mistake(&app)?;
        let new = app.run(&["guard", "--fast", "--json"])?;
        let old = xtask_guard(&["--root", app.path().to_str().unwrap()]);
        assert_eq!(old.status.code(), Some(new.exit_code()));
        let old: Value = serde_json::from_slice(&old.stdout).unwrap();
        let new: Value = serde_json::from_str(new.stdout()).unwrap();
        assert_eq!(old, new);
        Ok(())
    }

    #[test]
    fn this_repo_passes_its_own_guard() {
        let run = xtask_guard(&[]);
        let report: Value = serde_json::from_slice(&run.stdout).unwrap();
        assert_eq!(report["schema"], "vivuko.diag/1");
        assert_eq!(report["diagnostics"], serde_json::json!([]));
        assert_eq!(run.status.code(), Some(0));
    }
}
