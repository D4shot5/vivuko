#[cfg(test)]
mod tests {
    use vivuko_diag::Diagnostic;
    use vivuko_testing::FixtureApp;

    fn check(app: &FixtureApp) -> vivuko::Result<Vec<Diagnostic>> {
        Ok(app.run(&["check", "--json"])?.report()?.diagnostics)
    }

    fn place(found: &Diagnostic) -> (&str, usize, Option<usize>) {
        let at = found.location.as_ref().unwrap();
        (at.file.as_str(), at.line, at.col)
    }

    fn rustc_code(found: &Diagnostic) -> (&str, &str) {
        let cause = found.causes.first().unwrap();
        (cause.source.as_str(), cause.code.as_str())
    }

    #[test]
    fn an_error_inside_a_loader_is_on_the_line_and_column_that_were_written() -> vivuko::Result<()>
    {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/about.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    let visits: u32 = "many";
    Ok(visits)
}
"#,
        )?;
        let run = app.run(&["check", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let found = check(&app)?;
        assert_eq!(found.len(), 1);
        assert_eq!(place(&found[0]), ("src/routes/about.rs", 5, Some(23)));
        assert_eq!(rustc_code(&found[0]), ("rustc", "E0308"));
        Ok(())
    }

    #[test]
    fn an_error_only_in_generated_code_is_shown_on_the_function_that_caused_it()
    -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/about.rs",
            r#"use vivuko::prelude::*;

pub struct Clipboard;

#[loader]
async fn load(clipboard: Clipboard) -> Result<u32> {
    drop(clipboard);
    Ok(1)
}
"#,
        )?;
        let found = check(&app)?;
        assert_eq!(found.len(), 1);
        assert_eq!(place(&found[0]), ("src/routes/about.rs", 6, Some(26)));
        assert_eq!(rustc_code(&found[0]), ("rustc", "E0277"));
        assert_eq!(
            found[0].causes[0].remapped_from.as_deref(),
            Some("expanded #[loader]")
        );
        Ok(())
    }

    #[test]
    fn a_param_of_the_wrong_type_gets_our_code_and_keeps_the_one_of_rustc() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/users/_layout.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load(id: u32) -> Result<u32> {
    Ok(id)
}
"#,
        )?;
        app.write(
            "src/routes/users/{id}.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load(id: String) -> Result<String> {
    Ok(id)
}
"#,
        )?;
        let found = check(&app)?;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "S0107");
        assert_eq!(place(&found[0]), ("src/routes/users/{id}.rs", 4, Some(15)));
        assert_eq!(rustc_code(&found[0]), ("rustc", "E0308"));
        assert_eq!(found[0].evidence["expected"], "u32");
        assert_eq!(found[0].evidence["found"], "String");
        Ok(())
    }

    #[test]
    fn two_errors_in_plain_code_stay_two_findings_on_their_own_lines() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/about.rs",
            r#"use vivuko::prelude::*;

fn first() -> u32 {
    missing_one()
}

fn second() -> u32 {
    missing_two()
}

#[loader]
async fn load() -> Result<u32> {
    Ok(first() + second())
}
"#,
        )?;
        let found = check(&app)?;
        let places: Vec<_> = found.iter().map(place).collect();
        assert_eq!(
            places,
            [
                ("src/routes/about.rs", 4, Some(5)),
                ("src/routes/about.rs", 8, Some(5)),
            ]
        );
        for error in &found {
            assert_eq!(rustc_code(error), ("rustc", "E0425"));
            assert_eq!(error.causes[0].remapped_from, None);
        }
        Ok(())
    }

    #[test]
    fn an_app_that_compiles_has_no_findings() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.run(&["check", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.report()?.diagnostics, []);
        Ok(())
    }
}
