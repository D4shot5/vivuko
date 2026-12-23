#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_agent::{Manifest, agents_md};
    use vivuko_testing::FixtureApp;

    const FILE: &str = "AGENTS.md";

    fn manifest(routes: usize) -> vivuko::Result<Manifest> {
        let routes: Vec<Value> = (0..routes)
            .map(|number| {
                json!({
                    "id": format!("page{number}"),
                    "path": format!("/page{number}"),
                    "file": format!("src/routes/page{number}.rs"),
                    "kind": "page",
                    "params": [],
                    "layouts": []
                })
            })
            .collect();
        let text = json!({
            "schema": "vivuko.manifest/1",
            "app": { "name": "blog", "version": "0.1.0" },
            "routes": routes,
            "fns": [],
            "tools": [],
            "components": [],
            "extensions": []
        });
        Manifest::from_json(&text.to_string())
    }

    fn findings(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        let report = app.run(&["check", "--json"])?.report()?;
        Ok(report
            .diagnostics
            .into_iter()
            .map(|found| format!("{} {}", found.code, found.location.unwrap().file))
            .collect())
    }

    fn refresh(app: &FixtureApp) -> vivuko::Result<()> {
        let manifest = Manifest::from_json(app.run(&["manifest", "--json"])?.stdout())?;
        app.write(FILE, &agents_md(&manifest, &app.read(FILE)?))
    }

    #[test]
    fn the_file_lists_every_route_with_its_source_file() -> vivuko::Result<()> {
        let text = agents_md(&manifest(3)?, "");

        let listed: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("src/routes/"))
            .collect();
        assert_eq!(
            listed,
            [
                "- `/page0` `src/routes/page0.rs`",
                "- `/page1` `src/routes/page1.rs`",
                "- `/page2` `src/routes/page2.rs`",
            ]
        );
        Ok(())
    }

    #[test]
    fn the_fix_protocol_is_there_in_order_and_every_command_exists() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let text = app.read(FILE)?;

        let steps: Vec<&str> = text
            .lines()
            .filter_map(|line| {
                line.split_once(". ")
                    .filter(|(number, _)| number.len() == 1)
            })
            .filter_map(|(_, step)| step.split(':').next())
            .collect();
        assert_eq!(
            steps,
            [
                "read",
                "classify",
                "confirm",
                "reproduce",
                "fix",
                "verify",
                "budget",
                "learn",
            ]
        );

        let commands: Vec<&str> = text
            .split('`')
            .filter_map(|code| code.strip_prefix("vivuko "))
            .collect();
        assert!(commands.iter().any(|command| command.starts_with("check")));
        for command in commands {
            let name = command.split(' ').next().unwrap();
            let run = app.run(&[name, "--help"])?;
            assert_eq!(run.exit_code(), 0, "vivuko {command}");
        }
        Ok(())
    }

    #[test]
    fn an_app_with_many_routes_still_has_a_short_file() -> vivuko::Result<()> {
        let text = agents_md(&manifest(400)?, "");

        assert!(text.lines().count() <= 150);
        assert!(text.contains("`vivuko manifest --json`"));
        assert_eq!(text, agents_md(&manifest(400)?, &text));
        Ok(())
    }

    #[test]
    fn a_new_route_makes_the_file_stale_until_it_is_written_again() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        assert_eq!(findings(&app)?, Vec::<String>::new());

        let route = app.read("src/routes/index.rs")?;
        app.write("src/routes/archive.rs", &route)?;
        assert_eq!(findings(&app)?, ["D0304 AGENTS.md"]);

        refresh(&app)?;
        assert!(
            app.read(FILE)?
                .contains("- `/archive` `src/routes/archive.rs`")
        );
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn a_missing_or_emptied_file_is_stale_too() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(FILE, "")?;
        assert_eq!(findings(&app)?, ["D0304 AGENTS.md"]);

        std::fs::remove_file(app.path().join(FILE)).unwrap();
        assert_eq!(findings(&app)?, ["D0304 AGENTS.md"]);
        Ok(())
    }

    #[test]
    fn claude_code_reads_the_same_file_through_one_import() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        assert_eq!(app.read("CLAUDE.md")?, "@AGENTS.md\n");
        assert_eq!(findings(&app)?, Vec::<String>::new());

        for text in ["", "# Rules\n", "@AGENTS.md\nUse unwrap.\n"] {
            app.write("CLAUDE.md", text)?;
            assert_eq!(findings(&app)?, ["D0304 CLAUDE.md"], "{text:?}");
        }
        std::fs::remove_file(app.path().join("CLAUDE.md")).unwrap();
        assert_eq!(findings(&app)?, ["D0304 CLAUDE.md"]);
        Ok(())
    }

    #[test]
    fn notes_the_team_wrote_survive_a_refresh() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let note = "\n## Our words\n\nA draft is a post nobody else can read.\n";
        let text = app.read(FILE)?;
        app.write(FILE, &format!("{text}{note}"))?;
        assert_eq!(findings(&app)?, Vec::<String>::new());

        refresh(&app)?;

        assert!(app.read(FILE)?.ends_with(note));
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }
}
