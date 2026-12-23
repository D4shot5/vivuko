#[cfg(test)]
mod tests {
    use vivuko_testing::FixtureApp;

    fn layer_findings(app: &FixtureApp) -> vivuko::Result<Vec<String>> {
        let report = app.run(&["guard", "--fast", "--json"])?.report()?;
        Ok(report
            .diagnostics
            .into_iter()
            .filter(|found| found.code == "G6-LAYER")
            .map(|found| {
                let at = found.location.unwrap();
                format!("{}:{}", at.file, at.line)
            })
            .collect())
    }

    #[test]
    fn a_new_app_has_every_folder_of_the_layout() -> vivuko::Result<()> {
        let empty = FixtureApp::copy("empty")?;
        let run = empty.run(&["new", "shop", "--template", "api"])?;
        assert_eq!(run.exit_code(), 0);
        let missing: Vec<&str> = [
            "src/routes",
            "src/components",
            "src/services",
            "src/domain",
            "src/db",
            "src/jobs",
            "migrations",
            "tests",
            "specs",
            "bugs",
        ]
        .into_iter()
        .filter(|folder| !empty.path().join("shop").join(folder).is_dir())
        .collect();
        assert_eq!(missing, Vec::<&str>::new());
        Ok(())
    }

    #[test]
    fn domain_code_that_reaches_the_database_is_an_error() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/domain/ranking.rs",
            r#"use crate::db::Posts;
use crate::{db, domain};
use vivuko::db::Db;

pub fn rank(_posts: &Posts, _db: &Db) -> u32 {
    let _ = db::posts::PAGE_SIZE;
    crate::db::posts::PAGE_SIZE + domain::BASE
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            layer_findings(&app)?,
            [
                "src/domain/ranking.rs:1",
                "src/domain/ranking.rs:2",
                "src/domain/ranking.rs:3",
                "src/domain/ranking.rs:7",
            ]
        );
        Ok(())
    }

    #[test]
    fn async_code_in_the_domain_is_an_error() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/domain/ranking.rs",
            r#"pub struct Ranking;

pub async fn rank(likes: u32) -> u32 {
    likes
}

impl Ranking {
    pub async fn best(&self) -> u32 {
        1
    }
}
"#,
        )?;
        let run = app.run(&["guard", "--fast", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        assert_eq!(
            layer_findings(&app)?,
            ["src/domain/ranking.rs:3", "src/domain/ranking.rs:8"]
        );
        Ok(())
    }

    #[test]
    fn plain_rules_in_the_domain_and_queries_in_services_pass() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write(
            "src/domain/ranking.rs",
            r#"use vivuko::time::Timestamp;
use vivuko::types::Valid;

pub fn is_open(now: Timestamp, closes: Timestamp) -> bool {
    now < closes
}

pub fn unwrap_title(title: Valid<String>) -> String {
    title.into_inner()
}
"#,
        )?;
        app.write(
            "src/services/ranking.rs",
            r#"use crate::db::Posts;
use crate::domain::ranking::is_open;
use vivuko::time::Timestamp;

pub async fn open_posts(_posts: &Posts, now: Timestamp) -> bool {
    is_open(now, now)
}
"#,
        )?;
        assert_eq!(layer_findings(&app)?, Vec::<String>::new());
        Ok(())
    }
}
