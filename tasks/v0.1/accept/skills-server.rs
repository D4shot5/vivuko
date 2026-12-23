#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::Value;
    use vivuko_testing::FixtureApp;

    const SKILLS: [&str; 4] = [
        "vivuko-server-fns-tools",
        "vivuko-routes",
        "vivuko-data",
        "vivuko-view",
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

    fn with_example(skill: &str) -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("blog")?;
        let example = files(&format!("{skill}/example/after"));
        assert!(!example.is_empty(), "{skill}");
        for (path, text) in example {
            app.write(&path, &text)?;
        }
        Ok(app)
    }

    fn list(app: &FixtureApp, key: &str) -> vivuko::Result<Vec<Value>> {
        let run = app.run(&["manifest", "--json"])?;
        let manifest: Value = serde_json::from_str(run.stdout()).unwrap();
        Ok(manifest[key].as_array().unwrap().clone())
    }

    fn added(skill: &str, key: &str) -> vivuko::Result<Vec<Value>> {
        let before = list(&FixtureApp::copy("blog")?, key)?;
        let after = list(&with_example(skill)?, key)?;
        Ok(after
            .into_iter()
            .filter(|item| !before.contains(item))
            .collect())
    }

    #[test]
    fn the_example_of_every_skill_passes_every_check() -> vivuko::Result<()> {
        for skill in SKILLS {
            assert_eq!(
                findings(&with_example(skill)?)?,
                Vec::<String>::new(),
                "{skill}"
            );
        }
        Ok(())
    }

    #[test]
    fn the_tests_of_every_example_fail_without_its_code() -> vivuko::Result<()> {
        for skill in SKILLS {
            let app = FixtureApp::copy("blog")?;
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
    fn every_example_adds_what_its_skill_teaches() -> vivuko::Result<()> {
        let tools = added("vivuko-server-fns-tools", "tools")?;
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["scope"], "posts:write");

        let routes = added("vivuko-routes", "routes")?;
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0]["params"].as_array().unwrap().len(), 1);

        let loaded = added("vivuko-data", "routes")?;
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0]["loader"], true);

        let shown = added("vivuko-view", "routes")?;
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0]["kind"], "page");
        Ok(())
    }

    #[test]
    fn every_generator_command_in_the_skills_works_as_written() -> vivuko::Result<()> {
        for skill in ["vivuko-server-fns-tools", "vivuko-routes"] {
            let text = fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("skills")
                    .join(skill)
                    .join("SKILL.md"),
            )
            .unwrap();
            let commands: Vec<&str> = text
                .split('`')
                .filter_map(|code| code.strip_prefix("vivuko "))
                .filter(|command| command.starts_with("gen "))
                .collect();
            assert!(!commands.is_empty(), "{skill}");
            for command in commands {
                let app = FixtureApp::copy("blog")?;
                let args: Vec<&str> = command.split_whitespace().collect();
                assert_eq!(app.run(&args)?.exit_code(), 0, "vivuko {command}");
                assert_eq!(findings(&app)?, Vec::<String>::new(), "vivuko {command}");
            }
        }
        Ok(())
    }

    #[test]
    fn the_skills_hold_no_missing_command_code_path_or_broken_example() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        assert_eq!(app.run(&["skills", "sync"])?.exit_code(), 0);
        for skill in SKILLS {
            let copy = format!(".claude/skills/{skill}/SKILL.md");
            assert!(app.read(&copy).is_ok(), "{skill}");
        }

        for command in ["lint", "test"] {
            let run = app.run(&["skills", command, "--json"])?;
            assert!(run.report()?.diagnostics.is_empty(), "{command}");
            assert_eq!(run.exit_code(), 0, "{command}");
        }
        Ok(())
    }
}
