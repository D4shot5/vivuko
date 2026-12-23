#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_testing::FixtureApp;

    const POST_ROUTE: &str = "src/routes/posts/{id}.rs";

    const GEN_TOOL: [&str; 7] = [
        "gen",
        "fn",
        "posts.id",
        "bookmark",
        "--tool",
        "--scope",
        "posts:write",
    ];

    fn manifest(app: &FixtureApp) -> vivuko::Result<Value> {
        let run = app.run(&["manifest", "--json"])?;
        Ok(serde_json::from_str(run.stdout()).unwrap())
    }

    fn find<'a>(list: &'a Value, key: &str, wanted: &str) -> Option<&'a Value> {
        list.as_array()
            .unwrap()
            .iter()
            .find(|item| item[key] == wanted)
    }

    fn assert_clean(app: &FixtureApp) -> vivuko::Result<()> {
        for command in [vec!["check"], vec!["test"], vec!["guard", "--fast"]] {
            let mut args = command.clone();
            args.push("--json");
            let run = app.run(&args)?;
            assert!(run.report()?.diagnostics.is_empty(), "{command:?}");
            assert_eq!(run.exit_code(), 0, "{command:?}");
        }
        Ok(())
    }

    #[test]
    fn a_generated_route_is_in_the_app_and_passes_every_check() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;

        let run = app.run(&["gen", "route", "archive/{year}", "--loader"])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());

        let manifest = manifest(&app)?;
        let route = find(&manifest["routes"], "path", "/archive/{year}").unwrap();
        assert_eq!(route["file"], "src/routes/archive/{year}.rs");
        assert_eq!(route["loader"], true);
        assert_eq!(route["params"][0]["name"], "year");
        assert_clean(&app)
    }

    #[test]
    fn a_generated_tool_is_in_the_app_with_its_scope_and_passes_every_check() -> vivuko::Result<()>
    {
        let app = FixtureApp::copy("blog")?;

        let run = app.run(&GEN_TOOL)?;
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());

        let manifest = manifest(&app)?;
        let tool = find(&manifest["tools"], "name", "posts.bookmark").unwrap();
        assert_eq!(tool["fn"], "posts::bookmark");
        assert_eq!(tool["scope"], "posts:write");
        assert_eq!(tool["confirm"], false);
        assert!(find(&manifest["tools"], "name", "posts.like").is_some());
        assert_clean(&app)
    }

    #[test]
    fn a_function_without_the_tool_option_is_not_offered_to_agents() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let tools = manifest(&app)?["tools"].clone();

        let run = app.run(&["gen", "fn", "posts.id", "bookmark"])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());

        let manifest = manifest(&app)?;
        let function = find(&manifest["fns"], "name", "posts::bookmark").unwrap();
        assert_eq!(function["public"], json!(false));
        assert_eq!(manifest["tools"], tools);
        assert_clean(&app)
    }

    #[test]
    fn the_same_command_writes_the_same_bytes() -> vivuko::Result<()> {
        let first = FixtureApp::copy("blog")?;
        let second = FixtureApp::copy("blog")?;
        let before = first.read(POST_ROUTE)?;

        first.run(&GEN_TOOL)?;
        second.run(&GEN_TOOL)?;

        assert_ne!(first.read(POST_ROUTE)?, before);
        assert_eq!(first.read(POST_ROUTE)?, second.read(POST_ROUTE)?);
        Ok(())
    }

    #[test]
    fn a_name_that_is_taken_is_refused_and_no_file_changes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let before = app.read(POST_ROUTE)?;

        for taken in [
            vec!["gen", "route", "posts/{id}"],
            vec!["gen", "route", "posts/{slug}"],
            vec!["gen", "fn", "posts.id", "like"],
        ] {
            let run = app.run(&taken)?;
            assert_eq!(run.exit_code(), 2, "{taken:?}");
            assert_eq!(app.read(POST_ROUTE)?, before, "{taken:?}");
            assert!(app.read("src/routes/posts/{slug}.rs").is_err(), "{taken:?}");
        }
        Ok(())
    }

    #[test]
    fn a_tool_without_a_scope_or_with_a_destructive_name_is_not_written() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let before = app.read(POST_ROUTE)?;

        let no_scope = app.run(&["gen", "fn", "posts.id", "bookmark", "--tool"])?;
        assert_eq!(no_scope.exit_code(), 2);
        assert!(no_scope.stderr().contains("--scope"));

        let mut delete_all = GEN_TOOL;
        delete_all[3] = "delete_comments";
        let destructive = app.run(&delete_all)?;
        assert_eq!(destructive.exit_code(), 2);
        assert!(destructive.stderr().contains("S0304"));

        assert_eq!(app.read(POST_ROUTE)?, before);
        Ok(())
    }
}
