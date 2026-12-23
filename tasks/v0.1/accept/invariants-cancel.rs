#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use tokio::task::yield_now;
    use vivuko::db::{Db, query};
    use vivuko::types::Uuid;
    use vivuko_macros::server;
    use vivuko_server::AppParts;
    use vivuko_testing::{TestApp, cancel_each_await, run_test};

    const INVARIANTS: &str = "select id from posts where likes < 0;
select sum(likes) from posts having sum(likes) <> 100;
";

    #[server]
    async fn move_like(from: Uuid, to: Uuid, db: Db) -> vivuko::Result<()> {
        query!(
            "update posts set likes = likes + case when id = $1 then -1 else 1 end
            where id in ($1, $2)",
            from,
            to
        )
        .execute(&db)
        .await?;
        Ok(())
    }

    #[server]
    async fn move_like_in_two_steps(from: Uuid, to: Uuid, db: Db) -> vivuko::Result<()> {
        query!("update posts set likes = likes - 1 where id = $1", from)
            .execute(&db)
            .await?;
        query!("update posts set likes = likes + 1 where id = $1", to)
            .execute(&db)
            .await?;
        Ok(())
    }

    fn id(last: u8) -> Uuid {
        format!("0190163d-8694-739b-aea5-9660000000{last:02}")
            .parse()
            .unwrap()
    }

    async fn blog() -> vivuko::Result<TestApp> {
        let parts = AppParts::new()
            .server_fn(move_like::function())
            .server_fn(move_like_in_two_steps::function());
        let app = TestApp::spawn(parts).await?.invariants(INVARIANTS);
        for (number, title) in [(1, "First"), (2, "Second")] {
            query!(
                "insert into posts (id, title, summary, likes) values ($1, $2, '', 50)",
                id(number),
                title
            )
            .execute(app.db())
            .await?;
        }
        Ok(app)
    }

    async fn set_likes(app: &TestApp, likes: i32) -> vivuko::Result<()> {
        query!("update posts set likes = $1 where id = $2", likes, id(1))
            .execute(app.db())
            .await?;
        Ok(())
    }

    #[tokio::test]
    async fn a_test_that_passes_still_fails_when_it_leaves_a_broken_invariant() -> vivuko::Result<()>
    {
        run_test(blog().await?, |_app| async { Ok(()) }).await?;

        let broken = run_test(
            blog().await?,
            |app| async move { set_likes(&app, 51).await },
        )
        .await;
        let broken = broken.err().unwrap();
        assert!(
            broken.message().contains("sum(likes) <> 100"),
            "{}",
            broken.message()
        );
        assert!(
            !broken.message().contains("likes < 0"),
            "{}",
            broken.message()
        );
        Ok(())
    }

    #[tokio::test]
    async fn every_broken_invariant_is_named_not_only_the_first() -> vivuko::Result<()> {
        let app = blog().await?;
        app.check_invariants().await?;

        set_likes(&app, -1).await?;

        let broken = app.check_invariants().await.err().unwrap();
        for query in ["likes < 0", "sum(likes) <> 100"] {
            assert!(broken.message().contains(query), "{}", broken.message());
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_call_is_dropped_once_at_each_of_its_awaits() -> vivuko::Result<()> {
        let app = blog().await?;
        let reached = [const { AtomicU32::new(0) }; 4];
        let reached = &reached;

        let dropped = cancel_each_await(&app, || async move {
            for (step, count) in reached.iter().enumerate() {
                count.fetch_add(1, Ordering::SeqCst);
                if step < 3 {
                    yield_now().await;
                }
            }
            Ok::<(), vivuko::Error>(())
        })
        .await?;

        assert_eq!(dropped, 3);
        let reached: Vec<u32> = reached
            .iter()
            .map(|count| count.load(Ordering::SeqCst))
            .collect();
        assert_eq!(reached, [4, 3, 2, 1]);
        Ok(())
    }

    #[tokio::test]
    async fn a_change_in_two_steps_is_caught_when_it_is_dropped_between_them() -> vivuko::Result<()>
    {
        let app = blog().await?;
        let db = app.db().clone();

        let whole = cancel_each_await(&app, || move_like(id(1), id(2), db.clone())).await?;
        assert!(whole >= 1, "{whole}");
        app.check_invariants().await?;

        let halves = cancel_each_await(&app, || move_like_in_two_steps(id(1), id(2), db.clone()));
        let broken = halves.await.err().unwrap();
        assert!(
            broken.message().contains("sum(likes) <> 100"),
            "{}",
            broken.message()
        );
        Ok(())
    }
}
