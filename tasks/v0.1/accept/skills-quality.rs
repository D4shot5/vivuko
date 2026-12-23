#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use vivuko_server::AppParts;
    use vivuko_testing::{FixtureApp, TestApp};

    const SKILLS: [&str; 4] = [
        "vivuko-db",
        "vivuko-testing",
        "vivuko-guard-fix",
        "vivuko-debug",
    ];

    fn files(folder: &str) -> Vec<(String, String)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("skills")
            .join(folder);
        let mut found = Vec::new();
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(&root).unwrap().to_string_lossy();
                    found.push((name.replace('\\', "/"), fs::read_to_string(&path).unwrap()));
                }
            }
        }
        found
    }

    fn findings(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        let mut found = Vec::new();
        for command in [&["check"][..], &["guard", "--fast"], &["test"]] {
            let run = app.run(&[command, &["--json"]].concat())?;
            let codes = run.report()?.diagnostics.into_iter().map(|one| one.code);
            found.extend(codes.map(|code| format!("{command:?}: {code}")));
            if run.exit_code() != 0 {
                found.push(format!("{command:?}: exit code {}", run.exit_code()));
            }
        }
        Ok(found)
    }

    fn skill_text(skill: &str) -> String {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills");
        fs::read_to_string(folder.join(skill).join("SKILL.md")).unwrap()
    }

    fn before(skill: &str) -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("blog")?;
        for (path, text) in files(&format!("{skill}/example/before")) {
            app.write(&path, &text)?;
        }
        Ok(app)
    }

    fn after(skill: &str) -> vivuko::Result<FixtureApp> {
        let app = before(skill)?;
        let example = files(&format!("{skill}/example/after"));
        assert!(!example.is_empty(), "{skill}");
        for (path, text) in example {
            app.write(&path, &text)?;
        }
        Ok(app)
    }

    #[test]
    fn the_example_of_every_skill_passes_every_check() -> vivuko::Result<()> {
        for skill in SKILLS {
            assert_eq!(findings(&after(skill)?)?, Vec::<String>::new(), "{skill}");
        }
        Ok(())
    }

    #[test]
    fn the_tests_in_an_example_fail_before_the_work_is_done() -> vivuko::Result<()> {
        for skill in ["vivuko-db", "vivuko-debug"] {
            let app = before(skill)?;
            assert_eq!(app.run(&["test"])?.exit_code(), 0, "{skill}");
            for (path, text) in files(&format!("{skill}/example/after")) {
                if path.starts_with("tests/") {
                    app.write(&path, &text)?;
                }
            }
            assert_eq!(app.run(&["test"])?.exit_code(), 1, "{skill}");
        }
        Ok(())
    }

    #[test]
    fn the_test_a_skill_teaches_finds_a_bug_the_old_tests_miss() -> vivuko::Result<()> {
        let old = before("vivuko-testing")?;
        let new = after("vivuko-testing")?;
        let bug = files("vivuko-testing/example/bug");
        assert!(!bug.is_empty());
        for (path, text) in bug {
            old.write(&path, &text)?;
            new.write(&path, &text)?;
        }

        assert_eq!(old.run(&["test"])?.exit_code(), 0);
        assert_eq!(new.run(&["test"])?.exit_code(), 1);
        Ok(())
    }

    #[test]
    fn a_guard_finding_is_fixed_in_the_code_and_not_in_the_guard() -> vivuko::Result<()> {
        let found = before("vivuko-guard-fix")?
            .run(&["guard", "--fast", "--json"])?
            .report()?;
        assert_eq!(found.count_errors(), 1);
        assert!(skill_text("vivuko-guard-fix").contains(&found.diagnostics[0].code));

        let changed = files("vivuko-guard-fix/example/after");
        assert!(!changed.is_empty());
        for (path, text) in changed {
            assert!(path.starts_with("src/"), "{path}");
            assert!(!text.contains("#[allow"), "{path}");
            assert!(!text.contains("#[expect"), "{path}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn the_debug_skill_names_only_tools_the_dev_server_has() -> vivuko::Result<()> {
        let tools = TestApp::spawn(AppParts::new())
            .await?
            .dev_agent()
            .tools()
            .await?;
        let text = skill_text("vivuko-debug");

        let named: Vec<&str> = text
            .split('`')
            .filter(|code| {
                code.starts_with("errors.") || ["logs", "trace", "render"].contains(code)
            })
            .collect();

        assert!(named.contains(&"errors.latest"));
        for name in named {
            assert!(tools.contains(&name.to_owned()), "{name}");
        }
        Ok(())
    }

    #[test]
    fn the_skills_hold_no_missing_command_code_path_or_broken_example() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        assert_eq!(app.run(&["skills", "sync"])?.exit_code(), 0);
        for skill in SKILLS {
            let copy = format!(".claude/skills/{skill}/SKILL.md");
            assert_eq!(app.read(&copy)?, skill_text(skill), "{skill}");
        }

        for command in ["lint", "test"] {
            let run = app.run(&["skills", command, "--json"])?;
            assert!(run.report()?.diagnostics.is_empty(), "{command}");
            assert_eq!(run.exit_code(), 0, "{command}");
        }
        Ok(())
    }
}
