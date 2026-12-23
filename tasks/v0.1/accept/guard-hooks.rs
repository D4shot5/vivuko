#[cfg(test)]
mod tests {
    use serde_json::json;
    use vivuko_testing::FixtureApp;

    const SWALLOWED: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#;

    const REPAIRED: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<usize> {
    let news = std::fs::read_to_string("news.txt").map_err(|_| vivuko::not_found())?;
    Ok(news.len())
}
"#;

    #[test]
    fn an_agent_cannot_stop_while_the_guard_finds_an_error() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        app.write("src/routes/news.rs", SWALLOWED)?;
        let run = app.run_hook("Stop", json!({ "stop_hook_active": false }))?;
        assert_eq!(run.exit_code(), 2);
        assert!(run.stderr().contains("G3-SWALLOWED-ERROR"));
        assert!(run.stderr().contains("src/routes/news.rs"));
        Ok(())
    }

    #[test]
    fn an_agent_stops_freely_in_a_new_app_and_after_the_repair() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        let untouched = app.run_hook("Stop", json!({ "stop_hook_active": false }))?;
        assert_eq!(untouched.exit_code(), 0);

        app.write("src/routes/news.rs", SWALLOWED)?;
        let refused = app.run_hook("Stop", json!({ "stop_hook_active": false }))?;
        assert_eq!(refused.exit_code(), 2);

        app.write("src/routes/news.rs", REPAIRED)?;
        let repaired = app.run_hook("Stop", json!({ "stop_hook_active": true }))?;
        assert_eq!(repaired.exit_code(), 0);
        Ok(())
    }

    #[test]
    fn a_guard_that_cannot_run_does_not_let_the_agent_stop() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        app.write("Vivuko.toml", "[guard\n")?;
        assert_ne!(app.run(&["guard", "--fast", "--json"])?.exit_code(), 0);
        let run = app.run_hook("Stop", json!({ "stop_hook_active": false }))?;
        assert_eq!(run.exit_code(), 2);
        assert!(run.stderr().contains("Vivuko.toml"));
        Ok(())
    }

    #[test]
    fn a_commit_with_an_error_is_refused_until_the_error_is_gone() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        app.write("src/routes/news.rs", SWALLOWED)?;
        let refused = app.commit("feat: add news")?;
        assert_ne!(refused.exit_code(), 0);
        let shown = format!("{}{}", refused.stdout(), refused.stderr());
        assert!(shown.contains("G3-SWALLOWED-ERROR"));

        app.write("src/routes/news.rs", REPAIRED)?;
        assert_eq!(app.commit("feat: add news")?.exit_code(), 0);
        Ok(())
    }
}
