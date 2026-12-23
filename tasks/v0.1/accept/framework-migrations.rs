#[cfg(test)]
mod tests {
    use vivuko::db::query;
    use vivuko_db::{check_framework, migrate_framework};
    use vivuko_testing::{FixtureApp, TestDb};

    #[tokio::test]
    async fn the_release_step_creates_the_idempotency_table_once() -> vivuko::Result<()> {
        let database = TestDb::new().await?;

        let first = migrate_framework(database.db()).await?;
        let second = migrate_framework(database.db()).await?;

        assert_eq!(first, ["0001_idempotency"]);
        assert!(second.is_empty(), "{second:?}");
        check_framework(database.db()).await?;
        let rows = query!(r#"select count(*) as "count!" from vivuko_idempotency"#)
            .fetch_one(database.db())
            .await?;
        assert_eq!(rows.count, 0);
        Ok(())
    }

    #[tokio::test]
    async fn releases_that_start_at_the_same_time_apply_each_migration_once() -> vivuko::Result<()>
    {
        let database = TestDb::new().await?;
        let db = database.db();

        let (one, two, three, four) = tokio::join!(
            migrate_framework(db),
            migrate_framework(db),
            migrate_framework(db),
            migrate_framework(db),
        );

        let applied = [one?, two?, three?, four?].concat();
        assert_eq!(applied, ["0001_idempotency"]);
        Ok(())
    }

    #[tokio::test]
    async fn a_starting_instance_without_the_tables_is_refused_and_creates_nothing()
    -> vivuko::Result<()> {
        let database = TestDb::new().await?;

        for _ in 0..2 {
            let refused = check_framework(database.db()).await.err().unwrap();
            assert_eq!(refused.code(), "S0903");
            assert!(
                refused.message().contains("vivuko_idempotency"),
                "{}",
                refused.message()
            );
        }

        assert_eq!(
            migrate_framework(database.db()).await?,
            ["0001_idempotency"]
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_app_starts_only_after_the_migrate_command_which_can_run_again() -> vivuko::Result<()>
    {
        let blog = FixtureApp::copy("blog")?;
        let refused = blog.start(&[]).await.err().unwrap();
        assert_eq!(refused.code(), "S0903");

        for round in 1..=2 {
            let run = blog.run(&["db", "migrate", "--json"])?;
            assert_eq!(run.exit_code(), 0, "round {round}: {}", run.stderr());
            assert_eq!(run.report()?.count_errors(), 0, "round {round}");
        }

        let started = blog.start(&[]).await?;
        let rows = query!(r#"select count(*) as "count!" from vivuko_idempotency"#)
            .fetch_one(started.db())
            .await?;
        assert_eq!(rows.count, 0);
        Ok(())
    }
}
