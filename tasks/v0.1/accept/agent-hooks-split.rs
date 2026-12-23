#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_testing::{FixtureApp, Run};

    const NEWS: &str = "src/routes/news.rs";

    fn after(app: &FixtureApp, tool: &str) -> vivuko::Result<Run> {
        let input: Value = json!({ "tool_name": tool, "tool_input": { "file_path": NEWS } });
        app.run_hook("PostToolUse", input)
    }

    #[test]
    fn an_edit_is_tidied_without_a_word_to_the_agent() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        app.write(
            NEWS,
            "use vivuko::prelude::*;\n\n#[loader]\nasync  fn load( ) -> Result<u32> { Ok(1) }\n",
        )?;
        let run = after(&app, "Edit")?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.stderr(), "");
        assert_eq!(
            app.read(NEWS)?,
            "use vivuko::prelude::*;\n\n#[loader]\nasync fn load() -> Result<u32> {\n    Ok(1)\n}\n"
        );
        Ok(())
    }

    #[test]
    fn an_edit_with_a_framework_mistake_is_reported_right_away() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        app.write(
            NEWS,
            r#"use vivuko::prelude::*;

const API_KEY: &str = "9f8b2c7e4d1a6053b7e2c41d";

#[loader]
async fn load() -> Result<usize> {
    Ok(API_KEY.len())
}
"#,
        )?;
        let run = after(&app, "Write")?;
        assert_eq!(run.exit_code(), 2);
        assert!(run.stderr().contains("G4-SECRET-LITERAL"));
        assert!(run.stderr().contains(NEWS));
        Ok(())
    }

    #[test]
    fn a_slow_check_waits_until_the_agent_stops() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        app.write(
            NEWS,
            r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u8> {
    let visits: i64 = 300;
    Ok(visits as u8)
}
"#,
        )?;
        assert_eq!(after(&app, "Edit")?.exit_code(), 0);
        let stop = app.run_hook("Stop", json!({ "stop_hook_active": false }))?;
        assert_eq!(stop.exit_code(), 2);
        assert!(stop.stderr().contains("G2-CLIPPY"));
        Ok(())
    }

    #[test]
    fn a_tool_that_only_reads_starts_no_check() -> vivuko::Result<()> {
        let app = FixtureApp::new_app("minimal")?;
        let untidy =
            "use vivuko::prelude::*;\n\n#[loader]\nasync  fn load( ) -> Result<u32> { Ok(1) }\n";
        app.write(NEWS, untidy)?;
        assert_eq!(after(&app, "Read")?.exit_code(), 0);
        assert_eq!(app.read(NEWS)?, untidy);
        Ok(())
    }
}
