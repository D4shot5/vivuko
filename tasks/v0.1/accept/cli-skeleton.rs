#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_cli::{Answer, Cli};
    use vivuko_diag::{Diagnostic, Error, Location, Report};
    use vivuko_testing::FixtureApp;

    fn finding() -> Diagnostic {
        Diagnostic::error("S0107", "`id` is `String` here and `Uuid` in the layout")
            .at(Location::new("src/routes/posts/{id}.rs", 9, 15))
            .with_fix("use `Uuid`")
    }

    fn run(args: &[&str]) -> (i32, String, String) {
        let cli = Cli::new()
            .command("clean", |_| Ok(Report::new().into()))
            .command("warned", |_| {
                let mut report = Report::new();
                report.push(Diagnostic::warn("S0107", "a warning about `id`"));
                Ok(report.into())
            })
            .command("found", |_| {
                let mut report = Report::new();
                report.push(finding());
                Ok(report.into())
            })
            .command("counted", |_| {
                Ok(Answer::data(json!({ "posts": 3 }), "3 posts"))
            })
            .command("broken", |_| {
                Err(Error::new("R2101", "no answer from 127.0.0.1:5432"))
            });
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = cli.run(args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn a_command_ends_with_the_same_exit_code_for_people_and_for_agents() {
        for (command, expected) in [
            ("clean", 0),
            ("warned", 0),
            ("counted", 0),
            ("found", 1),
            ("broken", 3),
        ] {
            assert_eq!(run(&[command]).0, expected, "{command}");
            assert_eq!(run(&[command, "--json"]).0, expected, "{command} --json");
        }
    }

    #[test]
    fn an_agent_reads_exactly_one_report_and_a_person_reads_plain_text() {
        let (_, json, _) = run(&["found", "--json"]);
        let report: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(report.schema, "vivuko.diag/1");
        assert_eq!(report.diagnostics, [finding()]);

        let (_, text, _) = run(&["found"]);
        assert!(serde_json::from_str::<Value>(&text).is_err());
        for part in [
            "S0107",
            "src/routes/posts/{id}.rs:9:15",
            "`id` is `String` here and `Uuid` in the layout",
            "use `Uuid`",
        ] {
            assert!(text.contains(part), "{part} is missing in:\n{text}");
        }
    }

    #[test]
    fn a_command_that_answers_with_data_prints_it_as_one_json_document() {
        let (_, printed, _) = run(&["counted", "--json"]);
        let answer: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(answer, json!({ "posts": 3 }));

        let (_, text, _) = run(&["counted"]);
        assert_eq!(text.trim_end(), "3 posts");
    }

    #[test]
    fn a_tool_that_fails_still_gives_an_agent_a_report_with_the_code() {
        let (_, json, _) = run(&["broken", "--json"]);
        let report: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.diagnostics[0].code, "R2101");
        assert_eq!(
            report.diagnostics[0].message,
            "no answer from 127.0.0.1:5432"
        );
    }

    #[test]
    fn a_command_that_does_not_exist_is_wrong_usage_and_names_the_ones_that_do() {
        for args in [
            &["fuond"][..],
            &["fuond", "--json"],
            &["--fuond"],
            &[""],
            &[],
        ] {
            let (code, out, err) = run(args);
            assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
            for command in ["clean", "warned", "counted", "found", "broken"] {
                assert!(err.contains(command), "{args:?} doesn't name {command}");
            }
        }
    }

    #[test]
    fn the_vivuko_program_answers_help_and_refuses_an_unknown_command() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let help = app.run(&["--help"])?;
        assert_eq!((help.exit_code(), help.stderr()), (0, ""));
        assert!(help.stdout().contains("--json"), "{}", help.stdout());

        let unknown = app.run(&["no-such-command", "--json"])?;
        assert_eq!((unknown.exit_code(), unknown.stdout()), (2, ""));
        assert!(
            unknown.stderr().contains("no-such-command"),
            "{}",
            unknown.stderr()
        );
        Ok(())
    }

    #[test]
    fn a_change_in_one_copy_of_an_app_is_not_seen_in_another() -> vivuko::Result<()> {
        let changed = FixtureApp::copy("minimal")?;
        let original = changed.read("Vivuko.toml")?;
        changed.write("Vivuko.toml", "edited = true\n")?;
        changed.write("src/routes/new/page.rs", "")?;

        assert_eq!(changed.read("Vivuko.toml")?, "edited = true\n");
        let fresh = FixtureApp::copy("minimal")?;
        assert_eq!(fresh.read("Vivuko.toml")?, original);
        assert!(fresh.read("src/routes/new/page.rs").is_err());
        Ok(())
    }
}
