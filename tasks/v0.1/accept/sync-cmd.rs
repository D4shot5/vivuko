#[cfg(test)]
mod tests {
    use serde_json::Value;
    use vivuko_testing::{FixtureApp, Run};

    const AGENTS: &str = "AGENTS.md";
    const SKILL: &str = ".claude/skills/vivuko-routes/SKILL.md";

    const POPULAR: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load(db: Db) -> Result<usize> {
    let rows = query!("select id from posts where likes > 10 limit 5")
        .fetch_all(&db)
        .await?;
    Ok(rows.len())
}

#[page]
fn page(popular: usize) -> View {
    view! { <p>{popular}</p> }
}
"#;

    fn changed(run: &Run) -> Vec<String> {
        let answer: Value = serde_json::from_str(run.stdout()).unwrap();
        serde_json::from_value(answer["changed"].clone()).unwrap()
    }

    #[test]
    fn one_command_refreshes_everything_that_is_generated() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let skill = app.read(SKILL)?;
        app.write("src/routes/popular.rs", POPULAR)?;
        app.write(SKILL, "edited by hand\n")?;
        assert_eq!(app.run(&["check", "--json"])?.exit_code(), 1);

        let run = app.run(&["sync", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        let changed = changed(&run);
        assert_eq!(changed.len(), 4, "{changed:?}");
        assert!(changed.contains(&AGENTS.to_owned()));
        assert!(changed.contains(&SKILL.to_owned()));
        assert!(changed.iter().any(|path| path.ends_with("manifest.json")));
        let query = changed
            .iter()
            .find(|path| path.starts_with(".sqlx/query-"))
            .unwrap();
        assert!(
            app.read(query)?
                .contains("select id from posts where likes > 10 limit 5")
        );
        assert_eq!(app.read(SKILL)?, skill);
        assert!(app.read(AGENTS)?.contains("/popular"));
        assert_eq!(app.run(&["check", "--json"])?.exit_code(), 0);
        Ok(())
    }

    #[test]
    fn a_second_sync_has_nothing_to_change() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write("src/routes/popular.rs", POPULAR)?;
        assert_eq!(app.run(&["sync", "--json"])?.exit_code(), 0);
        let agents = app.read(AGENTS)?;
        let again = app.run(&["sync", "--json"])?;
        assert_eq!(again.exit_code(), 0);
        assert_eq!(changed(&again), Vec::<String>::new());
        assert_eq!(app.read(AGENTS)?, agents);
        Ok(())
    }

    #[test]
    fn text_a_person_wrote_in_agents_md_stays() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let own = "\n## Our team\n\nAsk Ada before you change the prices.\n";
        let before = app.read(AGENTS)?;
        app.write(AGENTS, &format!("{before}{own}"))?;
        app.write("src/routes/popular.rs", POPULAR)?;
        assert_eq!(app.run(&["sync", "--json"])?.exit_code(), 0);
        let after = app.read(AGENTS)?;
        assert!(after.ends_with(own));
        assert!(after.contains("/popular"));
        Ok(())
    }

    #[test]
    fn an_app_that_cannot_be_read_is_left_as_it_was() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let agents = app.read(AGENTS)?;
        app.write(SKILL, "edited by hand\n")?;
        app.write("src/routes/popular.rs", "fn page( -> {\n")?;
        let run = app.run(&["sync", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let found = run.report()?.diagnostics;
        assert_eq!(
            found[0].location.as_ref().unwrap().file,
            "src/routes/popular.rs"
        );
        assert_eq!(app.read(AGENTS)?, agents);
        assert_eq!(app.read(SKILL)?, "edited by hand\n");
        Ok(())
    }
}
