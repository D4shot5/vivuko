#[cfg(test)]
mod tests {
    use std::time::Duration;

    use proptest::test_runner::{Config, TestCaseError, TestRunner};
    use tokio::runtime::Runtime;
    use vivuko::cache::{Cache, CachePort, MemoryCache};
    use vivuko::db::{DbPort, DbRow, DbTx, DbValue, MemoryDb};
    use vivuko::time::Timestamp;
    use vivuko_testing::FakeClock;
    use vivuko_testing::model::{
        CacheStep, DbStep, cache_steps, db_steps, every_cache, every_db, replay_cache, replay_db,
    };

    struct ForgetsToRemove(MemoryCache);

    impl CachePort for ForgetsToRemove {
        async fn get(&self, key: &str) -> vivuko::Result<Option<Vec<u8>>> {
            self.0.get(key).await
        }

        async fn put(&self, key: &str, value: Vec<u8>, ttl: Duration) -> vivuko::Result<()> {
            self.0.put(key, value, ttl).await
        }

        async fn remove(&self, _key: &str) -> vivuko::Result<()> {
            Ok(())
        }
    }

    struct CommitsAnyway(MemoryDb);

    struct CommitsAnywayTx(<MemoryDb as DbPort>::Tx);

    impl DbPort for CommitsAnyway {
        type Tx = CommitsAnywayTx;

        async fn begin(&self) -> vivuko::Result<CommitsAnywayTx> {
            Ok(CommitsAnywayTx(self.0.begin().await?))
        }
    }

    impl DbTx for CommitsAnywayTx {
        async fn execute(&mut self, sql: &str, args: &[DbValue]) -> vivuko::Result<u64> {
            self.0.execute(sql, args).await
        }

        async fn fetch(&mut self, sql: &str, args: &[DbValue]) -> vivuko::Result<Vec<DbRow>> {
            self.0.fetch(sql, args).await
        }

        async fn commit(self) -> vivuko::Result<()> {
            self.0.commit().await
        }

        async fn rollback(self) -> vivuko::Result<()> {
            self.0.commit().await
        }
    }

    fn clock() -> FakeClock {
        FakeClock::at(Timestamp::parse("2027-01-01T00:00:00Z").unwrap())
    }

    fn failed(reason: impl std::fmt::Debug) -> TestCaseError {
        TestCaseError::fail(format!("{reason:?}"))
    }

    #[test]
    fn random_cache_steps_give_the_same_results_in_the_model_and_every_adapter() {
        let runtime = Runtime::new().unwrap();
        let caches = runtime.block_on(every_cache(&clock())).unwrap();
        let adapters: Vec<&str> = caches.iter().map(|(name, _)| *name).collect();
        assert_eq!(adapters, ["memory"]);

        let mut runner = TestRunner::new(Config::with_cases(256));
        let result = runner.run(&cache_steps(), |steps| {
            runtime.block_on(async {
                let clock = clock();
                let caches = every_cache(&clock).await.map_err(failed)?;
                for (_, cache) in &caches {
                    replay_cache(cache, &clock, &steps).await.map_err(failed)?;
                }
                Ok(())
            })
        });
        result.unwrap();
    }

    #[test]
    fn random_database_steps_give_the_same_rows_in_the_model_and_every_adapter() {
        let runtime = Runtime::new().unwrap();
        let databases = runtime.block_on(every_db()).unwrap();
        let adapters: Vec<&str> = databases.iter().map(|(name, _)| *name).collect();
        assert_eq!(adapters, ["memory", "postgres", "sqlite"]);

        let mut runner = TestRunner::new(Config::with_cases(32));
        let result = runner.run(&db_steps(), |steps| {
            runtime.block_on(async {
                let databases = every_db().await.map_err(failed)?;
                for (_, db) in &databases {
                    replay_db(db, &steps).await.map_err(failed)?;
                }
                Ok(())
            })
        });
        result.unwrap();
    }

    #[tokio::test]
    async fn a_value_is_gone_once_its_time_is_over_or_it_is_removed() {
        let steps = [
            CacheStep::Get { key: 1 },
            CacheStep::Put {
                key: 1,
                value: 7,
                ttl_secs: 10,
            },
            CacheStep::Wait { secs: 9 },
            CacheStep::Get { key: 1 },
            CacheStep::Wait { secs: 1 },
            CacheStep::Get { key: 1 },
            CacheStep::Put {
                key: 1,
                value: 8,
                ttl_secs: 10,
            },
            CacheStep::Put {
                key: 2,
                value: 9,
                ttl_secs: 10,
            },
            CacheStep::Remove { key: 1 },
            CacheStep::Get { key: 1 },
            CacheStep::Get { key: 2 },
        ];
        let clock = clock();
        for (name, cache) in every_cache(&clock).await.unwrap() {
            let read = replay_cache(&cache, &clock, &steps).await.unwrap();
            assert_eq!(read, [None, Some(7), None, None, Some(9)], "{name}");
        }
    }

    #[tokio::test]
    async fn a_rolled_back_change_leaves_the_rows_as_they_were() {
        let steps = [
            DbStep::Insert { key: 1, value: 10 },
            DbStep::Begin,
            DbStep::Update { key: 1, value: 11 },
            DbStep::Insert { key: 2, value: 20 },
            DbStep::RollBack,
            DbStep::Begin,
            DbStep::Insert { key: 3, value: 30 },
            DbStep::Commit,
            DbStep::Insert { key: 3, value: 31 },
            DbStep::Delete { key: 9 },
        ];
        for (name, db) in every_db().await.unwrap() {
            let rows = replay_db(&db, &steps).await.unwrap();
            assert_eq!(rows, [(1, 10), (3, 30)], "{name}");
        }
    }

    #[tokio::test]
    async fn an_adapter_that_forgets_to_remove_is_caught_at_the_step_that_shows_it() {
        let clock = clock();
        let broken = Cache::new(ForgetsToRemove(MemoryCache::new(clock.clone())));
        let steps = [
            CacheStep::Put {
                key: 1,
                value: 7,
                ttl_secs: 60,
            },
            CacheStep::Remove { key: 1 },
            CacheStep::Get { key: 1 },
        ];
        let mismatch = replay_cache(&broken, &clock, &steps).await.unwrap_err();
        assert_eq!(mismatch.step(), 2);
        assert_eq!(mismatch.expected(), "None");
        assert_eq!(mismatch.found(), "Some(7)");
    }

    #[tokio::test]
    async fn an_adapter_that_keeps_a_rolled_back_row_is_caught_at_the_rollback() {
        let broken = CommitsAnyway(MemoryDb::new().await.unwrap());
        let steps = [
            DbStep::Begin,
            DbStep::Insert { key: 1, value: 10 },
            DbStep::RollBack,
        ];
        let mismatch = replay_db(&broken, &steps).await.unwrap_err();
        assert_eq!(mismatch.step(), 2);
        assert_eq!(mismatch.expected(), "[]");
        assert_eq!(mismatch.found(), "[(1, 10)]");
    }
}
