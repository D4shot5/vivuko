#[cfg(test)]
mod tests {
    use vivuko_testing::{FixtureApp, Run};

    const SEED: &str = "insert into posts (id, title, summary, likes) values
    ('0190163d-8694-739b-aea5-966000000001', 'First', '', 0);
";

    const TITLES: &str = r#"use vivuko::db::{Db, query};

pub async fn count(db: &Db) -> vivuko::Result<usize> {
    let rows = query!("select title from posts limit 5").fetch_all(db).await?;
    Ok(rows.len())
}
"#;

    fn works(app: &FixtureApp, args: &[&str]) -> vivuko::Result<Run> {
        let run = app.run(args)?;
        assert_eq!(run.exit_code(), 0, "{args:?}: {}", run.stderr());
        Ok(run)
    }

    fn new_migration(app: &FixtureApp, name: &str, sql: &str) -> vivuko::Result<String> {
        let path = works(app, &["db", "new", name])?.stdout().trim().to_owned();
        assert!(path.starts_with("migrations/"), "{path}");
        assert!(path.ends_with(&format!("_{name}.sql")), "{path}");
        app.write(&path, sql)?;
        Ok(path)
    }

    fn with_titles(sql: &str) -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("blog")?;
        works(&app, &["db", "migrate"])?;
        app.write("src/db/titles.rs", &TITLES.replace("title from", sql))?;
        let modules = app.read("src/db/mod.rs")?;
        app.write("src/db/mod.rs", &format!("pub mod titles;\n{modules}"))?;
        Ok(app)
    }

    #[test]
    fn a_new_migration_runs_once_however_often_migrate_is_called() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        works(&app, &["db", "migrate"])?;
        new_migration(&app, "tags", "create table tags (name text primary key);\n")?;
        for _ in 0..2 {
            let report = works(&app, &["db", "migrate", "--json"])?.report()?;
            assert_eq!(report.diagnostics, []);
        }

        app.write(
            "seeds/tags.sql",
            "insert into tags (name) values ('rust');\n",
        )?;
        works(&app, &["db", "seed"])?;
        Ok(())
    }

    #[test]
    fn a_migration_that_fails_is_named_and_leaves_no_half_of_itself() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        let right = "create table tags (name text primary key);\n";
        let path = new_migration(&app, "tags", &format!("{right}drop table no_such_table;\n"))?;

        let failed = app.run(&["db", "migrate", "--json"])?;
        assert_eq!(failed.exit_code(), 1);
        let report = failed.report()?;
        assert_eq!(report.diagnostics.len(), 1);
        let found = &report.diagnostics[0];
        assert_eq!(found.code, "R2201");
        assert_eq!(found.location.as_ref().unwrap().file, path);
        assert!(found.message.contains("no_such_table"), "{}", found.message);
        assert!(found.fix.is_some());

        app.write(&path, right)?;
        works(&app, &["db", "migrate"])?;
        Ok(())
    }

    #[test]
    fn reset_gives_back_a_migrated_database_without_rows() -> vivuko::Result<()> {
        let app = FixtureApp::copy("blog")?;
        app.write("seeds/dev.sql", SEED)?;
        works(&app, &["db", "migrate"])?;
        works(&app, &["db", "seed"])?;

        let again = app.run(&["db", "seed"])?;
        assert_eq!(again.exit_code(), 1);

        works(&app, &["db", "reset"])?;
        works(&app, &["db", "seed"])?;
        Ok(())
    }

    #[test]
    fn a_query_without_fresh_offline_data_is_an_error_until_prepare_has_run() -> vivuko::Result<()>
    {
        let app = with_titles("title from")?;
        for sql in [None, Some("title, likes from")] {
            if let Some(sql) = sql {
                app.write("src/db/titles.rs", &TITLES.replace("title from", sql))?;
            }
            let stale = app.run(&["db", "prepare", "--check", "--json"])?;
            assert_eq!(stale.exit_code(), 1);
            let report = stale.report()?;
            assert_eq!(report.diagnostics.len(), 1);
            let found = &report.diagnostics[0];
            assert_eq!(found.code, "S0601");
            let location = found.location.as_ref().unwrap();
            assert_eq!(
                (location.file.as_str(), location.line),
                ("src/db/titles.rs", 4)
            );
            let fix = found.fix.as_ref().unwrap().summary.as_deref();
            assert_eq!(fix, Some("vivuko db prepare"));

            works(&app, &["db", "prepare"])?;
            let fresh = works(&app, &["db", "prepare", "--check", "--json"])?;
            assert_eq!(fresh.report()?.diagnostics, []);
        }
        Ok(())
    }

    #[test]
    fn prepare_asks_the_database_and_refuses_sql_it_does_not_accept() -> vivuko::Result<()> {
        let app = with_titles("headline from")?;
        let refused = app.run(&["db", "prepare", "--json"])?;
        assert_eq!(refused.exit_code(), 1);
        let report = refused.report()?;
        assert_eq!(report.diagnostics.len(), 1);
        let found = &report.diagnostics[0];
        let location = found.location.as_ref().unwrap();
        assert_eq!(
            (location.file.as_str(), location.line),
            ("src/db/titles.rs", 4)
        );
        assert!(found.message.contains("headline"), "{}", found.message);

        let still_stale = app.run(&["db", "prepare", "--check"])?;
        assert_eq!(still_stale.exit_code(), 1);
        Ok(())
    }
}
