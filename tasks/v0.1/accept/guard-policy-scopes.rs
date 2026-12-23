#[cfg(test)]
mod tests {
    use vivuko_diag::Severity;
    use vivuko_testing::FixtureApp;

    const SETTINGS: &str = r#"[guard]
profile = "agent"
max_diff_lines = { agent = 300, strict = 600 }
allowed_scopes = ["posts:write"]

[guard.protected]
paths = [".vivuko/guard/**", ".github/**", "Vivuko.toml#guard"]
"#;

    const OWNERS: &str = "/docs/ @ben\n/Vivuko.toml @ana\n/.github/ @ana\n/.vivuko/guard/ @ana\n";

    const ARCHIVE: &str = r#"use vivuko::prelude::*;

/// Hide a post from the list.
#[server]
#[tool(scope = "posts:hide")]
async fn hide(id: PostId, _user: Auth, db: Db) -> Result<()> {
    query!("update posts set hidden = true where id = $1", id).execute(&db).await?;
    Ok(())
}
"#;

    fn blog() -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("blog")?;
        app.write("Vivuko.toml", SETTINGS)?;
        app.write(".github/CODEOWNERS", OWNERS)?;
        Ok(app)
    }

    fn policy(
        base: &FixtureApp,
        change: &FixtureApp,
        approved_by: Option<&str>,
    ) -> vivuko::Result<Vec<String>> {
        let base = base.path().to_str().unwrap();
        let mut args = vec!["guard", "policy", "--json", "--base", base];
        if let Some(login) = approved_by {
            args.extend(["--approved-by", login]);
        }
        let run = change.run(&args)?;
        let report = run.report()?;
        assert_eq!(run.exit_code(), i32::from(!report.diagnostics.is_empty()));
        assert!(
            report
                .diagnostics
                .iter()
                .all(|found| found.severity == Severity::Error)
        );
        Ok(report
            .diagnostics
            .into_iter()
            .map(|found| {
                let at = found.location.unwrap();
                format!("{} {}:{}", found.code, at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn a_tool_with_a_scope_nobody_approved_is_refused_in_ci_only() -> vivuko::Result<()> {
        let base = blog()?;
        let change = blog()?;
        assert_eq!(policy(&base, &change, None)?, Vec::<String>::new());

        change.write("src/routes/archive.rs", ARCHIVE)?;

        assert_eq!(
            policy(&base, &change, None)?,
            ["G5-SCOPE-UNKNOWN src/routes/archive.rs:5"]
        );
        let inner_loop = change.run(&["guard", "--fast", "--json"])?.report()?;
        assert!(
            inner_loop
                .diagnostics
                .iter()
                .all(|found| found.code != "G5-SCOPE-UNKNOWN")
        );
        Ok(())
    }

    #[test]
    fn an_agent_cannot_add_the_scope_to_the_list_itself() -> vivuko::Result<()> {
        let base = blog()?;
        let change = blog()?;
        change.write("src/routes/archive.rs", ARCHIVE)?;
        let longer = SETTINGS.replace("\"posts:write\"", "\"posts:write\", \"posts:hide\"");
        change.write("Vivuko.toml", &longer)?;

        let refused = ["G9-LOOSEN Vivuko.toml:4"];
        assert_eq!(policy(&base, &change, None)?, refused);
        assert_eq!(policy(&base, &change, Some("@helper-bot"))?, refused);
        assert_eq!(policy(&base, &change, Some("@ben"))?, refused);
        assert_eq!(policy(&base, &change, Some("@ana"))?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn nobody_becomes_an_owner_in_the_change_that_needs_one() -> vivuko::Result<()> {
        let base = blog()?;
        let change = blog()?;
        let longer = SETTINGS.replace("\"posts:write\"", "\"posts:write\", \"posts:hide\"");
        change.write("Vivuko.toml", &longer)?;
        change.write(
            ".github/CODEOWNERS",
            &OWNERS.replace("@ana", "@ana @helper-bot"),
        )?;

        let found = policy(&base, &change, Some("@helper-bot"))?;

        assert!(found.contains(&"G9-LOOSEN Vivuko.toml:4".to_owned()));
        Ok(())
    }

    #[test]
    fn every_way_to_weaken_the_guard_settings_is_refused() -> vivuko::Result<()> {
        let base = blog()?;
        for (from, to) in [
            ("profile = \"agent\"", "profile = \"labs\""),
            ("agent = 300", "agent = 30000"),
            ("\"Vivuko.toml#guard\"", "\"README.md\""),
            ("allowed_scopes = [\"posts:write\"]", ""),
            (SETTINGS, "\n"),
        ] {
            let change = blog()?;
            let weaker = SETTINGS.replace(from, to);
            assert_ne!(weaker, SETTINGS);
            change.write("Vivuko.toml", &weaker)?;

            let found = policy(&base, &change, None)?;
            assert!(
                found
                    .iter()
                    .any(|line| line.starts_with("G9-LOOSEN Vivuko.toml:")),
                "{from} became {to}: {found:?}"
            );
            let approved = policy(&base, &change, Some("@ana"))?;
            assert!(
                approved.iter().all(|line| !line.starts_with("G9-LOOSEN")),
                "{from} became {to}: {approved:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_change_outside_the_guard_settings_needs_no_owner() -> vivuko::Result<()> {
        let base = blog()?;
        let change = blog()?;
        change.write(
            "Vivuko.toml",
            &format!("{SETTINGS}\n[agent]\nenabled = true\n"),
        )?;

        assert_eq!(policy(&base, &change, None)?, Vec::<String>::new());
        Ok(())
    }
}
