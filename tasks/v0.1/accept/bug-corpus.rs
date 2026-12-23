#[cfg(test)]
mod tests {
    use std::path::Path;

    use vivuko_diag::Diagnostic;
    use vivuko_guard::corpus::{Layer, Row, check, v0_1};
    use vivuko_testing::FixtureApp;

    const WRONG_ID: Row = Row {
        class: "wrong-id",
        layer: Layer::Types,
        code: "E0308",
    };

    const MIXED_IDS: &str = r#"use vivuko::prelude::*;

#[derive(Id)]
pub struct AuthorId(Uuid);

fn author_page(author: AuthorId) -> String {
    author.to_string()
}

#[loader]
async fn load(id: PostId) -> Result<String> {
    Ok(author_page(id))
}
"#;

    const RIGHT_IDS: &str = r#"use vivuko::prelude::*;

#[derive(Id)]
pub struct AuthorId(Uuid);

fn author_page(author: AuthorId) -> String {
    author.to_string()
}

#[loader]
async fn load(id: AuthorId) -> Result<String> {
    Ok(author_page(id))
}
"#;

    const PANICS: &str = r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    let visits: u32 = "12".parse().unwrap();
    Ok(visits)
}
"#;

    fn check_sample(bug: &str, fixed: &str) -> vivuko::Result<Vec<Diagnostic>> {
        let app = FixtureApp::copy("blog")?;
        app.write("tests/corpus/wrong-id/bug.rs", bug)?;
        app.write("tests/corpus/wrong-id/fixed.rs", fixed)?;
        Ok(check(app.path(), &[WRONG_ID])?.diagnostics)
    }

    #[test]
    fn every_protection_of_this_version_stops_its_bug_where_the_map_says() -> vivuko::Result<()> {
        let rows: Vec<(&str, Layer)> = v0_1().iter().map(|row| (row.class, row.layer)).collect();
        assert_eq!(
            rows,
            [
                ("wrong-id", Layer::Types),
                ("missing-authorization", Layer::Types),
                ("unauthorized-read", Layer::Types),
                ("unbounded-list", Layer::Types),
                ("unvalidated-input", Layer::Types),
                ("cross-site-scripting", Layer::Types),
                ("sql-injection", Layer::Types),
                ("leaked-secret", Layer::Types),
                ("untrusted-agent-text", Layer::Types),
                ("unapproved-destructive-tool", Layer::Types),
                ("lossy-number", Layer::Lint),
                ("panic-in-request", Layer::Lint),
                ("unhandled-variant", Layer::Check),
                ("flaky-time-or-randomness", Layer::Lint),
                ("lock-held-across-await", Layer::Lint),
                ("instance-local-state", Layer::Lint),
            ]
        );
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert_eq!(check(&repo, v0_1())?.diagnostics, []);
        Ok(())
    }

    #[test]
    fn a_bug_stopped_by_its_type_and_a_clean_repair_pass() -> vivuko::Result<()> {
        assert_eq!(check_sample(MIXED_IDS, RIGHT_IDS)?, []);
        Ok(())
    }

    #[test]
    fn a_protection_without_a_sample_is_named() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let found = check(app.path(), &[WRONG_ID])?.diagnostics;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "G9-CLASS-UNTESTED");
        assert_eq!(found[0].evidence["class"], "wrong-id");
        Ok(())
    }

    #[test]
    fn a_bug_that_is_stopped_too_late_or_not_at_all_is_refused() -> vivuko::Result<()> {
        for (bug, stopped_by) in [(PANICS, "lint"), (RIGHT_IDS, "nothing")] {
            let found = check_sample(bug, RIGHT_IDS)?;
            assert_eq!(found.len(), 1, "{stopped_by}");
            assert_eq!(found[0].code, "G9-CLASS-UNTESTED");
            assert_eq!(found[0].evidence["class"], "wrong-id");
            assert_eq!(found[0].evidence["expected"], "types");
            assert_eq!(found[0].evidence["found"], stopped_by);
        }
        Ok(())
    }

    #[test]
    fn a_repair_that_a_guard_still_refuses_is_no_repair() -> vivuko::Result<()> {
        let found = check_sample(MIXED_IDS, PANICS)?;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "G9-CLASS-UNTESTED");
        assert_eq!(
            found[0].location.as_ref().unwrap().file,
            "tests/corpus/wrong-id/fixed.rs"
        );
        Ok(())
    }
}
