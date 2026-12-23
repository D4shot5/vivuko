#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use vivuko_testing::FixtureApp;

    const LOCAL: &str = ".agents/skills/local/orders/SKILL.md";

    fn skill(line: &str) -> String {
        format!(
            "---\nname: orders\ndescription: Use when changing how an order is billed. Not for posts (vivuko-data).\n---\n\n# Orders\n\n{line}\n"
        )
    }

    fn shipped() -> Vec<(String, String)> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vivuko/skills");
        let mut folders: Vec<PathBuf> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_dir())
            .collect();
        folders.sort();
        folders
            .iter()
            .map(|path| {
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                (name, fs::read_to_string(path.join("SKILL.md")).unwrap())
            })
            .collect()
    }

    fn lint(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        let run = app.run(&["skills", "lint", "--json"])?;
        let report = run.report()?;
        assert_eq!(run.exit_code(), i32::from(report.has_errors()));
        Ok(report
            .diagnostics
            .into_iter()
            .map(|found| {
                let at = found.location.unwrap();
                format!("{} {}:{}", found.code, at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn every_skill_of_the_crate_is_copied_and_an_old_copy_is_replaced() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let skills = shipped();
        assert!(skills.iter().any(|(name, _)| name == "vivuko-guard-fix"));
        let (oldest, _) = &skills[0];
        app.write(&format!(".claude/skills/{oldest}/SKILL.md"), "old\n")?;

        assert_eq!(app.run(&["skills", "sync"])?.exit_code(), 0);

        for (name, text) in &skills {
            let copy = app.read(&format!(".claude/skills/{name}/SKILL.md"))?;
            assert_eq!(&copy, text, "{name}");
        }
        assert_eq!(lint(&app)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn what_the_team_wrote_survives_a_sync() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let (first, _) = &shipped()[0];
        let notes = format!(".claude/skills/{first}/NOTES.local.md");
        let own = skill("An order is billed once a month.");
        app.write(&notes, "Ask Ana first.\n")?;
        app.write(LOCAL, &own)?;

        assert_eq!(app.run(&["skills", "sync"])?.exit_code(), 0);

        assert_eq!(app.read(&notes)?, "Ask Ana first.\n");
        assert_eq!(app.read(LOCAL)?, own);
        Ok(())
    }

    #[test]
    fn copies_of_another_version_are_an_error() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        assert_eq!(app.run(&["skills", "sync"])?.exit_code(), 0);
        let lock = app.read(".vivuko/vivuko.lock")?;
        let version = format!("version = \"{}\"", env!("CARGO_PKG_VERSION"));
        let other = lock.replace(&version, "version = \"9.9.9\"");
        assert_ne!(other, lock);
        app.write(".vivuko/vivuko.lock", &other)?;

        let found = lint(&app)?;

        assert_eq!(found.len(), shipped().len());
        for line in found {
            assert!(line.starts_with("G9-SKILL-DRIFT .claude/skills/"), "{line}");
        }
        Ok(())
    }

    #[test]
    fn a_missing_command_code_or_path_is_an_error_on_its_line() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        assert_eq!(app.run(&["skills", "sync"])?.exit_code(), 0);
        for (good, bad) in [
            ("Run `vivuko check --json`.", "Run `vivuko inspect --json`."),
            ("Run `vivuko check --json`.", "Run `vivuko check --jsno`."),
            ("The answer is R1401.", "The answer is R1499."),
            ("Open `src/main.rs`.", "Open `src/mian.rs`."),
        ] {
            app.write(LOCAL, &skill(good))?;
            assert_eq!(lint(&app)?, Vec::<String>::new(), "{good}");

            app.write(LOCAL, &skill(bad))?;
            assert_eq!(lint(&app)?, [format!("G9-SKILL-DRIFT {LOCAL}:8")], "{bad}");
        }
        Ok(())
    }

    #[test]
    fn an_example_that_does_not_compile_fails_the_skill_test() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let good = skill("```rust\nfn total(cents: u32) -> u32 {\n    cents\n}\n```");
        app.write(LOCAL, &good)?;
        assert_eq!(app.run(&["skills", "test"])?.exit_code(), 0);

        app.write(LOCAL, &good.replace("    cents\n", "    \"cents\"\n"))?;
        let run = app.run(&["skills", "test", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let report = run.report()?;
        assert_eq!(report.count_errors(), 1);
        let location = report.diagnostics[0].location.as_ref().unwrap();
        assert_eq!((location.file.as_str(), location.line), (LOCAL, 10));
        Ok(())
    }
}
