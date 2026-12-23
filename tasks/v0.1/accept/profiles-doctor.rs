#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use vivuko_diag::{Diagnostic, Severity};
    use vivuko_testing::{FixtureApp, Run};

    const NEWS: &str = "src/routes/news.rs";

    const SWALLOWED: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#;

    fn blocking(run: &Run) -> vivuko::Result<BTreeSet<String>> {
        let found = run.report()?.diagnostics;
        Ok(found
            .into_iter()
            .filter(Diagnostic::is_error)
            .map(|one| one.code)
            .collect())
    }

    fn guard(app: &FixtureApp, profile: &str) -> vivuko::Result<Run> {
        app.run(&["guard", "--fast", "--profile", profile, "--json"])
    }

    #[test]
    fn labs_shows_a_slip_that_agent_and_strict_refuse() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(NEWS, SWALLOWED)?;
        let labs = guard(&app, "labs")?;
        assert_eq!(labs.exit_code(), 0);
        let shown: Vec<Severity> = labs
            .report()?
            .diagnostics
            .into_iter()
            .filter(|found| found.code == "G3-SWALLOWED-ERROR")
            .map(|found| found.severity)
            .collect();
        assert_eq!(shown, [Severity::Warn]);
        for profile in ["agent", "strict"] {
            let run = guard(&app, profile)?;
            assert_eq!(run.exit_code(), 1, "{profile}");
            assert_eq!(
                blocking(&run)?,
                BTreeSet::from(["G3-SWALLOWED-ERROR".to_owned()]),
                "{profile}"
            );
        }
        Ok(())
    }

    #[test]
    fn labs_still_refuses_secrets_missing_auth_and_tools_without_scope() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            NEWS,
            r#"use vivuko::prelude::*;

const API_KEY: &str = "9f8b2c7e4d1a6053b7e2c41d";

/// Hide a post from the list.
#[server]
#[tool]
async fn hide(id: PostId, db: Db) -> Result<usize> {
    query!("update posts set hidden = true where id = $1", id).execute(&db).await?;
    Ok(API_KEY.len())
}
"#,
        )?;
        let run = guard(&app, "labs")?;
        assert_eq!(run.exit_code(), 1);
        let framework: BTreeSet<String> = blocking(&run)?
            .into_iter()
            .filter(|code| code.starts_with("G4-"))
            .collect();
        assert_eq!(
            framework,
            BTreeSet::from([
                "G4-FN-NO-AUTH".to_owned(),
                "G4-SECRET-LITERAL".to_owned(),
                "G4-TOOL-NO-SCOPE".to_owned(),
            ])
        );
        Ok(())
    }

    #[test]
    fn the_profile_in_vivuko_toml_counts_and_a_misspelled_one_is_refused() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(NEWS, SWALLOWED)?;
        assert_eq!(app.run(&["guard", "--fast", "--json"])?.exit_code(), 1);

        let settings = app.read("Vivuko.toml")?;
        let labs = settings.replace("profile = \"agent\"", "profile = \"labs\"");
        assert_ne!(labs, settings);
        app.write("Vivuko.toml", &labs)?;
        assert_eq!(app.run(&["guard", "--fast", "--json"])?.exit_code(), 0);

        let misspelled = guard(&app, "lab")?;
        assert_eq!(misspelled.exit_code(), 2);
        assert!(misspelled.stderr().contains("labs, agent, strict"));
        Ok(())
    }

    #[test]
    fn an_app_that_is_ready_for_agents_has_nothing_to_repair() -> vivuko::Result<()> {
        let run = FixtureApp::copy("agent-ready")?.run(&["agent", "doctor", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        assert_eq!(run.report()?.diagnostics, []);
        Ok(())
    }

    #[test]
    fn the_doctor_names_each_missing_part_and_its_repair() -> vivuko::Result<()> {
        let old_skill = "---\nname: vivuko-routes\ndescription: Use when adding a route.\nmetadata:\n  vivuko-version: \"0.0.1\"\n---\n";
        let parts = [
            (".claude/skills/vivuko-routes/SKILL.md", old_skill, "D0301"),
            (".claude/settings.json", "{}\n", "D0302"),
            (".mcp.json", "{ \"mcpServers\": {} }\n", "D0303"),
        ];
        let all_broken = FixtureApp::copy("agent-ready")?;
        for (path, text, code) in parts {
            let app = FixtureApp::copy("agent-ready")?;
            app.write(path, text)?;
            all_broken.write(path, text)?;
            let run = app.run(&["agent", "doctor", "--json"])?;
            assert_eq!(run.exit_code(), 1, "{path}");
            let found = run.report()?.diagnostics;
            assert_eq!(found.len(), 1, "{path}");
            assert_eq!(found[0].code, code);
            assert_eq!(found[0].location.as_ref().unwrap().file, path);
            assert!(found[0].fix.is_some(), "{path}");
        }
        let run = all_broken.run(&["agent", "doctor", "--json"])?;
        assert_eq!(
            blocking(&run)?,
            BTreeSet::from(["D0301".to_owned(), "D0302".to_owned(), "D0303".to_owned()])
        );
        Ok(())
    }
}
