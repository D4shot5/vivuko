#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use tokio::sync::oneshot;
    use vivuko::db::{Db, query};
    use vivuko_testing::{TestDb, compile};

    const TITLES: &str = "use vivuko::db::{Db, query};

pub async fn count(db: &Db) -> vivuko::Result<usize> {
    let rows = query!(\"select title from posts limit 5\").fetch_all(db).await?;
    Ok(rows.len())
}
";

    async fn titles(db: &Db) -> vivuko::Result<Vec<String>> {
        let rows = query!("select title from posts order by title limit 10")
            .fetch_all(db)
            .await?;
        Ok(rows.into_iter().map(|row| row.title).collect())
    }

    #[tokio::test]
    async fn a_value_with_sql_in_it_is_stored_as_it_was_given() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let db = database.db();
        let hostile = "'); drop table posts; --";
        for title in ["Hello", hostile] {
            query!(
                "insert into posts (id, title, summary, likes) values (uuidv7(), $1, '', 0)",
                title
            )
            .execute(db)
            .await?;
        }
        assert_eq!(titles(db).await?, [hostile, "Hello"]);

        let other = TestDb::new().await?;
        assert_eq!(titles(other.db()).await?, Vec::<String>::new());
        Ok(())
    }

    #[tokio::test]
    async fn the_same_checked_query_runs_on_sqlite() -> vivuko::Result<()> {
        let database = TestDb::sqlite().await?;
        let db = database.db();
        let title = "O'Hara";
        query!(
            "insert into posts (id, title, summary, likes)
            values ('0190163d-8694-739b-aea5-966c26f8ad91', $1, '', 3)",
            title
        )
        .execute(db)
        .await?;

        let row = query!("select title, likes from posts where title = $1", title)
            .fetch_one(db)
            .await?;

        assert_eq!((row.title.as_str(), row.likes), ("O'Hara", 3));
        Ok(())
    }

    #[test]
    fn sql_that_does_not_fit_the_tables_does_not_compile() -> vivuko::Result<()> {
        let right = compile(TITLES)?;
        assert!(right.passes(), "{}", right.message());

        for wrong in [
            "\"select headline from posts limit 5\"",
            "\"select title from articles limit 5\"",
            "\"select title of posts limit 5\"",
            "&format!(\"select title from {}\", \"posts\")",
        ] {
            let refused = compile(&TITLES.replace("\"select title from posts limit 5\"", wrong))?;
            assert!(!refused.passes(), "{wrong} compiled");
            assert_eq!(refused.line(), Some(4), "{wrong}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_transaction_that_ends_well_keeps_all_its_changes() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let db = database.db();

        let answer = db
            .tx(async |tx| {
                for title in ["First", "Second"] {
                    query!(
                    "insert into posts (id, title, summary, likes) values (uuidv7(), $1, '', 0)",
                    title
                )
                .execute(&mut *tx)
                .await?;
                }
                Ok(7)
            })
            .await?;

        assert_eq!(answer, 7);
        assert_eq!(titles(db).await?, ["First", "Second"]);
        Ok(())
    }

    #[tokio::test]
    async fn a_transaction_that_fails_gives_its_error_and_leaves_nothing() -> vivuko::Result<()> {
        let database = TestDb::with_pool(1, Duration::from_secs(5)).await?;
        let db = database.db();

        let failed: vivuko::Result<()> = db
            .tx(async |tx| {
                query!(
                    "insert into posts (id, title, summary, likes) values (uuidv7(), 'Lost', '', 0)"
                )
                .execute(&mut *tx)
                .await?;
                Err(vivuko::not_found())
            })
            .await;

        assert_eq!(failed.unwrap_err().code(), "R1401");
        assert_eq!(titles(db).await?, Vec::<String>::new());
        Ok(())
    }

    #[tokio::test]
    async fn a_transaction_dropped_halfway_leaves_nothing_on_its_connection() -> vivuko::Result<()>
    {
        let database = TestDb::with_pool(1, Duration::from_secs(5)).await?;
        let db = database.db();
        let (inserted, halfway) = oneshot::channel();

        let work = db.tx(async move |tx| {
            query!(
                "insert into posts (id, title, summary, likes) values (uuidv7(), 'Lost', '', 0)"
            )
            .execute(&mut *tx)
            .await?;
            inserted.send(()).unwrap();
            pending::<vivuko::Result<()>>().await
        });
        tokio::select! {
            ended = work => ended?,
            reached = halfway => reached.unwrap(),
        }

        assert_eq!(titles(db).await?, Vec::<String>::new());
        Ok(())
    }

    #[tokio::test]
    async fn a_request_that_gets_no_connection_fails_with_a_code_and_the_next_one_works()
    -> vivuko::Result<()> {
        let database = TestDb::with_pool(1, Duration::from_millis(100)).await?;
        let db = database.db();

        let refused = db.tx(async |_tx| titles(db).await).await.unwrap_err();
        assert_eq!(refused.code(), "R2101");
        assert!(refused.message().contains("1/1"), "{refused}");

        assert_eq!(titles(db).await?, Vec::<String>::new());
        Ok(())
    }
}
