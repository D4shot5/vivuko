#[cfg(test)]
mod tests {
    use vivuko_diag::Diagnostic;
    use vivuko_testing::FixtureApp;

    fn found_by_guard_rules(app: &FixtureApp) -> vivuko::Result<Vec<Diagnostic>> {
        let report = app.run(&["check", "--json"])?.report()?;
        Ok(report
            .diagnostics
            .into_iter()
            .filter(|found| found.code.starts_with("G4-"))
            .collect())
    }

    fn findings(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        Ok(found_by_guard_rules(app)?
            .into_iter()
            .map(|found| {
                let at = found.location.unwrap();
                format!("{} {}:{}", found.code, at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn a_static_that_can_change_is_found_however_it_is_written() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/services/visits.rs",
            r#"use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, RwLock};

type Shared = RwLock<HashMap<String, u64>>;

static TOTAL: AtomicU64 = AtomicU64::new(0);
static BY_PAGE: LazyLock<Shared> = LazyLock::new(Shared::default);

pub fn count() -> u64 {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    CALLS.fetch_add(1, Ordering::Relaxed);
    TOTAL.fetch_add(1, Ordering::Relaxed)
}
"#,
        )?;
        assert_eq!(app.run(&["check", "--json"])?.exit_code(), 1);
        assert_eq!(
            findings(&app)?,
            [
                "G4-GLOBAL-MUTABLE-STATE src/services/visits.rs:7",
                "G4-GLOBAL-MUTABLE-STATE src/services/visits.rs:8",
                "G4-GLOBAL-MUTABLE-STATE src/services/visits.rs:11",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_static_that_never_changes_passes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/services/labels.rs",
            r#"use std::sync::{LazyLock, Mutex};

static SITE: &str = "Blog";
static LABELS: LazyLock<Vec<String>> = LazyLock::new(|| vec![SITE.to_owned()]);

pub fn labels() -> Vec<String> {
    let copy = Mutex::new(LABELS.clone());
    copy.into_inner().unwrap_or_default()
}
"#,
        )?;
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn a_catch_all_arm_on_the_apps_own_enum_is_found() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/domain/status.rs",
            r#"pub enum Status {
    Draft,
    Published,
    Archived,
}
"#,
        )?;
        app.write(
            "src/services/labels.rs",
            r#"use crate::domain::status::Status as S;

pub fn label(status: &S) -> &'static str {
    match status {
        S::Draft => "Draft",
        _ => "Public",
    }
}

pub fn is_open(status: S) -> bool {
    match status {
        S::Draft => true,
        other => matches!(other, S::Published),
    }
}
"#,
        )?;
        assert_eq!(app.run(&["check", "--json"])?.exit_code(), 1);
        assert_eq!(
            findings(&app)?,
            [
                "G4-WILDCARD-OWN-ENUM src/services/labels.rs:6",
                "G4-WILDCARD-OWN-ENUM src/services/labels.rs:13",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_catch_all_arm_on_a_foreign_enum_or_a_number_passes() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/services/labels.rs",
            r#"use std::io::ErrorKind;

pub fn label(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::NotFound => "missing",
        _ => "broken",
    }
}

pub fn size(posts: u32) -> &'static str {
    match posts {
        0 => "empty",
        _ => "some",
    }
}
"#,
        )?;
        assert_eq!(findings(&app)?, Vec::<String>::new());
        Ok(())
    }
}
