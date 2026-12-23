#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::{HeaderMap, Request};
    use serde_json::{Value, json};
    use tokio::sync::{Notify, Semaphore};
    use tower::ServiceExt;
    use vivuko::db::{Db, query};
    use vivuko::types::Uuid;
    use vivuko_macros::server;
    use vivuko_policy::{Actor, Auth, Policy};
    use vivuko_rpc::{Begun, IdempotencyTable, Ticket};
    use vivuko_server::{AppParts, AuthProvider, State, router};
    use vivuko_testing::{IdempotencyStore, Model, Outcome, Step, TestDb};

    const FIRST: &str = "0190163d-8694-739b-aea5-966000000001";
    const SECOND: &str = "0190163d-8694-739b-aea5-966000000002";

    #[derive(Clone)]
    struct Gate {
        entered: Arc<Notify>,
        passes: Arc<Semaphore>,
    }

    impl Gate {
        fn with(passes: usize) -> Self {
            Self {
                entered: Arc::new(Notify::new()),
                passes: Arc::new(Semaphore::new(passes)),
            }
        }
    }

    struct Names;

    impl AuthProvider for Names {
        async fn actor(&self, headers: &HeaderMap) -> vivuko::Result<Option<Actor>> {
            let name = headers.get("x-name").and_then(|name| name.to_str().ok());
            Ok(name.map(|name| Actor::user(name, &[])))
        }
    }

    #[server]
    async fn like(id: Uuid, db: Db, gate: State<Gate>) -> vivuko::Result<i32> {
        let row = query!(
            "update posts set likes = likes + 1 where id = $1 returning likes",
            id
        )
        .fetch_one(&db)
        .await?;
        gate.0.entered.notify_one();
        gate.0.passes.acquire().await.unwrap().forget();
        Ok(row.likes)
    }

    #[server]
    async fn sign(user: Auth) -> vivuko::Result<String> {
        Ok(format!("signed by {}", user.id()))
    }

    async fn blog() -> vivuko::Result<TestDb> {
        let database = TestDb::new().await?;
        vivuko_db::migrate_framework(database.db()).await?;
        query!(
            "insert into posts (id, title, summary, likes) values
            ('0190163d-8694-739b-aea5-966000000001', 'First', '', 0),
            ('0190163d-8694-739b-aea5-966000000002', 'Second', '', 0)"
        )
        .execute(database.db())
        .await?;
        Ok(database)
    }

    fn instance(database: &TestDb, gate: &Gate) -> vivuko::Result<Router> {
        Ok(router(
            AppParts::new()
                .state(database.db().clone())
                .state(gate.clone())
                .auth(Policy::builder().build()?, Names)
                .server_fn(like::function())
                .server_fn(sign::function()),
        ))
    }

    async fn send(app: Router, path: &str, key: &str, name: &str, body: Value) -> (u16, Value) {
        let request = Request::post(path)
            .header("host", "blog.test")
            .header("origin", "https://blog.test")
            .header("sec-fetch-site", "same-origin")
            .header("content-type", "application/json")
            .header("x-vivuko-rpc", "1")
            .header("idempotency-key", key)
            .header("x-name", name)
            .body(Body::from(body.to_string()))
            .unwrap();
        let answer = app.oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn like_post(app: &Router, key: &str, id: &str) -> (u16, Value) {
        send(app.clone(), like::PATH, key, "ana", json!({ "id": id })).await
    }

    async fn likes(database: &TestDb) -> vivuko::Result<Vec<i32>> {
        let rows = query!("select likes from posts order by id limit 10")
            .fetch_all(database.db())
            .await?;
        Ok(rows.into_iter().map(|row| row.likes).collect())
    }

    #[tokio::test]
    async fn a_retry_on_another_instance_gets_the_first_answer_and_runs_nothing()
    -> vivuko::Result<()> {
        let database = blog().await?;
        let gate = Gate::with(10);
        let (one, two) = (instance(&database, &gate)?, instance(&database, &gate)?);

        let first = like_post(&one, "key-1", FIRST).await;
        let other_call = like_post(&two, "key-2", FIRST).await;
        let retried = like_post(&two, "key-1", FIRST).await;

        assert_eq!(first, (200, json!({ "ok": 1 })));
        assert_eq!(other_call, (200, json!({ "ok": 2 })));
        assert_eq!(retried, first);
        assert_eq!(likes(&database).await?, [2, 0]);
        Ok(())
    }

    #[tokio::test]
    async fn a_changing_call_without_a_usable_key_is_refused_and_runs_nothing() -> vivuko::Result<()>
    {
        let database = blog().await?;
        let app = instance(&database, &Gate::with(10))?;
        let too_long = "k".repeat(256);
        for key in [
            None,
            Some(""),
            Some(too_long.as_str()),
            Some("two words"),
            Some("key\t1"),
            Some("clé-1"),
        ] {
            let mut request = Request::post(like::PATH)
                .header("host", "blog.test")
                .header("origin", "https://blog.test")
                .header("sec-fetch-site", "same-origin")
                .header("content-type", "application/json")
                .header("x-vivuko-rpc", "1");
            if let Some(key) = key {
                request = request.header("idempotency-key", key.as_bytes());
            }
            let request = request
                .body(Body::from(json!({ "id": FIRST }).to_string()))
                .unwrap();

            let refused = app.clone().oneshot(request).await.unwrap();

            assert_eq!(refused.status().as_u16(), 422, "{key:?}");
            let body = to_bytes(refused.into_body(), usize::MAX).await.unwrap();
            let answer: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(answer["error"]["code"], "R1105", "{key:?}");
        }
        assert_eq!(likes(&database).await?, [0, 0]);

        let longest = like_post(&app, &"k".repeat(255), FIRST).await;
        assert_eq!(longest, (200, json!({ "ok": 1 })));
        Ok(())
    }

    #[tokio::test]
    async fn a_second_call_while_the_first_still_runs_is_told_to_wait() -> vivuko::Result<()> {
        let database = blog().await?;
        let gate = Gate::with(0);
        let (one, two) = (instance(&database, &gate)?, instance(&database, &gate)?);

        let (first, second) = tokio::join!(like_post(&one, "key-1", FIRST), async {
            gate.entered.notified().await;
            let second = like_post(&two, "key-1", FIRST).await;
            gate.passes.add_permits(1);
            second
        });

        assert_eq!(first, (200, json!({ "ok": 1 })));
        assert_eq!(second.0, 409);
        assert_eq!(second.1["error"]["code"], "R1104");
        assert_eq!(like_post(&two, "key-1", FIRST).await, first);
        assert_eq!(likes(&database).await?, [1, 0]);
        Ok(())
    }

    #[tokio::test]
    async fn a_key_that_comes_back_with_another_body_is_refused() -> vivuko::Result<()> {
        let database = blog().await?;
        let app = instance(&database, &Gate::with(10))?;

        like_post(&app, "key-1", FIRST).await;
        let (status, answer) = like_post(&app, "key-1", SECOND).await;

        assert_eq!(status, 422);
        assert_eq!(answer["error"]["code"], "R1103");
        assert_eq!(likes(&database).await?, [1, 0]);
        Ok(())
    }

    #[tokio::test]
    async fn a_call_the_client_dropped_leaves_nothing_behind_and_can_be_retried()
    -> vivuko::Result<()> {
        let database = blog().await?;
        let gate = Gate::with(0);
        let app = instance(&database, &gate)?;

        tokio::select! {
            biased;
            answer = like_post(&app, "key-1", FIRST) => panic!("answered: {answer:?}"),
            () = gate.entered.notified() => {}
        }
        gate.passes.add_permits(10);

        IdempotencyTable::new(database.db().clone())
            .released()
            .await?;
        let retried = like_post(&app, "key-1", FIRST).await;
        assert_eq!(retried, (200, json!({ "ok": 1 })));
        assert_eq!(likes(&database).await?, [1, 0]);
        Ok(())
    }

    #[tokio::test]
    async fn a_key_never_gives_one_user_the_answer_of_another() -> vivuko::Result<()> {
        let database = blog().await?;
        let app = instance(&database, &Gate::with(10))?;

        for name in ["ana", "ben", "ana"] {
            let answer = send(app.clone(), sign::PATH, "key-1", name, json!({})).await;
            assert_eq!(answer, (200, json!({ "ok": format!("signed by {name}") })));
        }
        Ok(())
    }

    struct Calls {
        table: IdempotencyTable,
        running: BTreeMap<u8, Ticket>,
    }

    impl Calls {
        async fn begin(&mut self, key: u8, body: u8) -> vivuko::Result<Outcome> {
            Ok(
                match self.table.begin(&format!("key-{key}"), &[body]).await? {
                    Begun::Run(ticket) => {
                        self.running.insert(key, ticket);
                        Outcome::Run
                    }
                    Begun::Replay(answer) => {
                        assert_eq!(answer, b"done");
                        Outcome::Replay
                    }
                    Begun::Mismatch => Outcome::Mismatch,
                    Begun::Busy => Outcome::Busy,
                },
            )
        }

        async fn apply(&mut self, step: Step) -> vivuko::Result<Outcome> {
            match step {
                Step::Begin { key, body } => self.begin(key, body).await,
                Step::Finish { key } => match self.running.remove(&key) {
                    Some(ticket) => ticket.finish(b"done").await.map(|()| Outcome::Finished),
                    None => Ok(Outcome::Ignored),
                },
                Step::Crash { key } => Ok(match self.running.remove(&key) {
                    Some(ticket) => {
                        drop(ticket);
                        self.table.released().await?;
                        Outcome::Released
                    }
                    None => Outcome::Ignored,
                }),
                Step::Expire { key } => Ok(if self.table.expire(&format!("key-{key}")).await? {
                    Outcome::Released
                } else {
                    Outcome::Ignored
                }),
            }
        }
    }

    #[tokio::test]
    async fn the_database_takes_the_same_steps_as_the_checked_model() -> vivuko::Result<()> {
        let begin = |key, body| Step::Begin { key, body };
        let finish = |key| Step::Finish { key };
        let crash = |key| Step::Crash { key };
        let expire = |key| Step::Expire { key };
        let steps = [
            begin(1, 7),
            begin(2, 7),
            begin(1, 7),
            expire(1),
            begin(1, 8),
            crash(1),
            finish(1),
            begin(1, 8),
            finish(1),
            begin(1, 8),
            begin(1, 7),
            crash(1),
            finish(2),
            expire(1),
            begin(1, 7),
            begin(2, 7),
        ];

        let database = blog().await?;
        let mut calls = Calls {
            table: IdempotencyTable::new(database.db().clone()),
            running: BTreeMap::new(),
        };
        let mut model = Model::new();
        for (number, step) in steps.into_iter().enumerate() {
            let expected = model.apply(step);
            assert_eq!(
                calls.apply(step).await?,
                expected,
                "step {number}: {step:?}"
            );
        }
        Ok(())
    }
}
