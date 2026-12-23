#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    use vivuko_testing::FixtureApp;

    const TEMPLATES: [&str; 2] = ["minimal", "api"];

    fn create(template: &str) -> vivuko::Result<(FixtureApp, FixtureApp)> {
        let folder = FixtureApp::copy("empty")?;
        let run = folder.run(&["new", "shop", "--template", template, "--owner", "@ana"])?;
        assert_eq!(run.exit_code(), 0, "{template}: {}", run.stderr());
        let app = folder.enter("shop")?;
        Ok((folder, app))
    }

    fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.ends_with(".git") {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    found.insert(name.replace('\\', "/"), fs::read(&path).unwrap());
                }
            }
        }
        found
    }

    #[test]
    fn a_new_app_builds_passes_its_tests_and_passes_the_guard() -> vivuko::Result<()> {
        for template in TEMPLATES {
            let (_folder, app) = create(template)?;
            for command in [vec!["check"], vec!["test"], vec!["guard", "--fast"]] {
                let mut args = command.clone();
                args.push("--json");
                let run = app.run(&args)?;
                assert_eq!(run.exit_code(), 0, "{template} {command:?}");
                assert!(
                    run.report()?.diagnostics.is_empty(),
                    "{template} {command:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn the_tests_of_a_new_app_fail_when_its_first_route_is_gone() -> vivuko::Result<()> {
        for template in TEMPLATES {
            let (_folder, app) = create(template)?;
            fs::remove_file(app.path().join("src/routes/index.rs")).unwrap();

            assert_eq!(app.run(&["test"])?.exit_code(), 1, "{template}");
        }
        Ok(())
    }

    #[test]
    fn the_same_command_writes_the_same_files_every_time() -> vivuko::Result<()> {
        for template in TEMPLATES {
            let (_one, first) = create(template)?;
            let (_two, second) = create(template)?;

            let written = files(first.path());
            assert!(written.contains_key("src/main.rs"), "{template}");
            assert!(written.contains_key("AGENTS.md"), "{template}");
            assert_eq!(written, files(second.path()), "{template}");
        }
        Ok(())
    }

    #[test]
    fn the_files_that_guard_the_app_belong_to_the_owner() -> vivuko::Result<()> {
        for template in TEMPLATES {
            let (_folder, app) = create(template)?;
            let owners = app.read(".github/CODEOWNERS")?;
            for path in [
                "/AGENTS.md",
                "/Cargo.toml",
                "/Vivuko.toml",
                "/.vivuko/guard/",
                "/.claude/settings.json",
                "/.github/",
            ] {
                let line = format!("{path} @ana");
                assert!(owners.lines().any(|found| found == line), "{line}");
            }
        }
        Ok(())
    }

    #[test]
    fn an_existing_folder_is_never_overwritten() -> vivuko::Result<()> {
        let folder = FixtureApp::copy("empty")?;
        folder.write("shop/src/main.rs", "fn main() {}\n")?;
        let before = files(folder.path());

        let run = folder.run(&["new", "shop", "--template", "minimal", "--owner", "@ana"])?;

        assert_eq!(run.exit_code(), 2);
        assert!(run.stderr().contains("shop"));
        assert_eq!(files(folder.path()), before);
        Ok(())
    }

    #[test]
    fn a_wrong_name_or_an_unknown_template_writes_nothing() -> vivuko::Result<()> {
        let folder = FixtureApp::copy("empty")?;
        let before = files(folder.path());
        for wrong in [
            vec!["new", "", "--template", "minimal", "--owner", "@ana"],
            vec!["new", "../shop", "--template", "minimal", "--owner", "@ana"],
            vec!["new", "My Shop", "--template", "minimal", "--owner", "@ana"],
            vec!["new", "1shop", "--template", "minimal", "--owner", "@ana"],
            vec!["new", "shop", "--template", "saas", "--owner", "@ana"],
        ] {
            let run = folder.run(&wrong)?;
            assert_eq!(run.exit_code(), 2, "{wrong:?}");
            assert_eq!(files(folder.path()), before, "{wrong:?}");
        }
        Ok(())
    }
}
