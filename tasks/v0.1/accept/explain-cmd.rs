#[cfg(test)]
mod tests {
    use vivuko_diag::{Entry, entry, registry};
    use vivuko_testing::FixtureApp;

    #[test]
    fn every_code_is_explained_as_json_exactly_as_the_registry_has_it() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        assert!(!registry().is_empty());
        for expected in registry() {
            let run = app.run(&["explain", &expected.code, "--json"])?;
            assert_eq!(run.exit_code(), 0, "{}", expected.code);
            let shown: Entry = serde_json::from_str(run.stdout()).unwrap();
            assert_eq!(&shown, expected);
        }
        Ok(())
    }

    #[test]
    fn a_person_reads_the_causes_the_fixes_and_what_not_to_do() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.run(&["explain", "R1401"])?;
        let known = entry("R1401").unwrap();
        assert_eq!(run.exit_code(), 0);
        assert!(run.stdout().starts_with("R1401"));
        let mut expected = vec![known.title.as_str(), known.summary.as_str()];
        expected.extend(known.verify.as_deref());
        for cause in &known.causes {
            expected.extend([&*cause.title, &*cause.confirm, &*cause.fix]);
        }
        for forbidden in &known.forbidden_fixes {
            expected.extend([&*forbidden.pattern, &*forbidden.reason]);
        }
        let missing: Vec<&str> = expected
            .into_iter()
            .filter(|text| !run.stdout().contains(text))
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
        Ok(())
    }

    #[test]
    fn one_cause_can_be_read_without_the_others() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.run(&["explain", "R1401", "--cause", "row-gone"])?;
        assert_eq!(run.exit_code(), 0);
        assert!(
            run.stdout()
                .contains("fix the link or the caller that still sends the old id")
        );
        assert!(
            !run.stdout()
                .contains("build the link from the row's own id")
        );
        Ok(())
    }

    #[test]
    fn an_unknown_code_is_refused_with_the_closest_known_one() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.run(&["explain", "R1410"])?;
        assert_eq!(run.exit_code(), 2);
        assert_eq!(run.stdout(), "");
        assert!(run.stderr().contains("R1410"));
        assert!(run.stderr().contains("R1401"));
        Ok(())
    }

    #[test]
    fn an_unknown_cause_is_refused_with_the_causes_there_are() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.run(&["explain", "R1401", "--cause", "row-lost"])?;
        assert_eq!(run.exit_code(), 2);
        assert_eq!(run.stdout(), "");
        assert!(run.stderr().contains("row-gone"));
        assert!(run.stderr().contains("id-from-wrong-source"));
        Ok(())
    }
}
