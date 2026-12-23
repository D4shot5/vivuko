#[cfg(test)]
mod tests {
    use vivuko_testing::{FixtureApp, compile};

    const FILE: &str = "src/routes/numbers.rs";

    const SOURCE: &str = r#"use vivuko::prelude::*;

/// Double a number.
#[server]
#[tool(scope = "numbers:read")]
#[effect(read)]
async fn double(number: u32, _user: Auth) -> Result<u32> {
    let text = format!("{number}");
    Ok(text.len() as u32 + number * 2)
}
"#;

    #[test]
    fn the_shown_code_is_complete_and_holds_none_of_our_macros() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(FILE, SOURCE)?;

        let run = app.run(&["expand", FILE])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());
        for ours in ["#[server", "#[tool", "#[effect"] {
            assert!(!run.stdout().contains(ours), "{ours}");
        }

        let path = "\npub const SHOWN: &str = double::PATH;\n";
        let shown = compile(&format!("{}{path}", run.stdout()))?;
        assert!(shown.passes(), "{}", shown.message());
        Ok(())
    }

    #[test]
    fn macros_that_are_not_ours_stay_as_they_were_written() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(FILE, SOURCE)?;

        let run = app.run(&["expand", FILE])?;

        assert!(run.stdout().contains(r#"format!("{number}")"#));
        Ok(())
    }

    #[test]
    fn a_file_without_our_macros_is_shown_unchanged() -> vivuko::Result<()> {
        let plain = "pub fn double(number: u32) -> u32 {\n    number * 2\n}\n";
        let app = FixtureApp::copy("minimal")?;
        app.write("src/numbers.rs", plain)?;

        let run = app.run(&["expand", "src/numbers.rs"])?;

        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.stdout(), plain);
        assert_eq!(app.read("src/numbers.rs")?, plain);
        Ok(())
    }

    #[test]
    fn a_file_that_does_not_parse_is_an_error_on_its_line() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(FILE, "use vivuko::prelude::*;\n\nfn broken( {\n")?;

        let run = app.run(&["expand", FILE, "--json"])?;

        assert_eq!(run.exit_code(), 1);
        let report = run.report()?;
        assert_eq!(report.count_errors(), 1);
        let location = report.diagnostics[0].location.as_ref().unwrap();
        assert_eq!(location.file, FILE);
        assert_eq!(location.line, 3);
        Ok(())
    }

    #[test]
    fn a_file_that_does_not_exist_is_wrong_usage() -> vivuko::Result<()> {
        let run = FixtureApp::copy("minimal")?.run(&["expand", "src/routes/nowhere.rs"])?;

        assert_eq!(run.exit_code(), 2);
        assert_eq!(run.stdout(), "");
        assert!(run.stderr().contains("src/routes/nowhere.rs"));
        Ok(())
    }
}
