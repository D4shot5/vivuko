#[cfg(test)]
mod tests {
    use std::time::Duration;

    use vivuko::cache::{CachePort, MemoryCache};
    use vivuko::db::{DbPort, DbRow, DbTx, DbValue, MemoryDb};
    use vivuko_testing::contract;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum CacheFault {
        NeverExpires,
        KeepsRemoved,
        MixesKeys,
    }

    struct BrokenCache(MemoryCache, CacheFault);

    impl BrokenCache {
        fn name<'a>(&self, key: &'a str) -> &'a str {
            if self.1 == CacheFault::MixesKeys {
                "shared"
            } else {
                key
            }
        }
    }

    impl CachePort for BrokenCache {
        async fn get(&self, key: &str) -> vivuko::Result<Option<Vec<u8>>> {
            self.0.get(self.name(key)).await
        }

        async fn put(&self, key: &str, value: Vec<u8>, ttl: Duration) -> vivuko::Result<()> {
            let ttl = if self.1 == CacheFault::NeverExpires {
                Duration::from_hours(24 * 365)
            } else {
                ttl
            };
            self.0.put(self.name(key), value, ttl).await
        }

        async fn remove(&self, key: &str) -> vivuko::Result<()> {
            if self.1 == CacheFault::KeepsRemoved {
                return Ok(());
            }
            self.0.remove(self.name(key)).await
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum DbFault {
        CommitsOnRollback,
        RollsBackOnCommit,
    }

    struct BrokenDb(MemoryDb, DbFault);

    struct BrokenTx(<MemoryDb as DbPort>::Tx, DbFault);

    impl DbPort for BrokenDb {
        type Tx = BrokenTx;

        async fn begin(&self) -> vivuko::Result<BrokenTx> {
            Ok(BrokenTx(self.0.begin().await?, self.1))
        }
    }

    impl DbTx for BrokenTx {
        async fn execute(&mut self, sql: &str, args: &[DbValue]) -> vivuko::Result<u64> {
            self.0.execute(sql, args).await
        }

        async fn fetch(&mut self, sql: &str, args: &[DbValue]) -> vivuko::Result<Vec<DbRow>> {
            self.0.fetch(sql, args).await
        }

        async fn commit(self) -> vivuko::Result<()> {
            if self.1 == DbFault::RollsBackOnCommit {
                return self.0.rollback().await;
            }
            self.0.commit().await
        }

        async fn rollback(self) -> vivuko::Result<()> {
            if self.1 == DbFault::CommitsOnRollback {
                return self.0.commit().await;
            }
            self.0.rollback().await
        }
    }

    #[tokio::test]
    async fn the_in_memory_cache_and_database_pass_their_contracts() {
        let cache = contract::cache(MemoryCache::new).await;
        assert_eq!(cache, Vec::<&str>::new());

        let db = contract::db(MemoryDb::new).await;
        assert_eq!(db, Vec::<&str>::new());
    }

    #[tokio::test]
    async fn a_cache_of_an_app_that_breaks_one_rule_fails_with_the_name_of_that_rule() {
        for (fault, rule) in [
            (CacheFault::NeverExpires, "an expired value is gone"),
            (CacheFault::KeepsRemoved, "a removed value is gone"),
            (CacheFault::MixesKeys, "two keys keep their own values"),
        ] {
            let failed = contract::cache(|clock| BrokenCache(MemoryCache::new(clock), fault)).await;
            assert!(failed.contains(&rule), "{rule}: {failed:?}");
            if fault != CacheFault::MixesKeys {
                assert_eq!(failed, [rule]);
            }
        }
    }

    #[tokio::test]
    async fn a_database_that_keeps_what_was_rolled_back_fails_only_that_rule() {
        let failed =
            contract::db(async || Ok(BrokenDb(MemoryDb::new().await?, DbFault::CommitsOnRollback)))
                .await;
        assert_eq!(failed, ["a rolled back change is gone"]);
    }

    #[tokio::test]
    async fn a_database_that_loses_what_was_committed_fails_the_contract() {
        let failed =
            contract::db(async || Ok(BrokenDb(MemoryDb::new().await?, DbFault::RollsBackOnCommit)))
                .await;
        assert!(failed.contains(&"a committed change stays"), "{failed:?}");
    }

    #[tokio::test]
    async fn a_change_that_is_dropped_before_its_commit_leaves_no_row() -> vivuko::Result<()> {
        let db = MemoryDb::new().await?;
        let mut setup = db.begin().await?;
        setup
            .execute("create table notes (title text not null)", &[])
            .await?;
        setup.commit().await?;

        let mut dropped = db.begin().await?;
        let title = DbValue::from("Lost'); drop table notes; --");
        let added = dropped
            .execute("insert into notes (title) values ($1)", &[title])
            .await?;
        assert_eq!(added, 1);
        drop(dropped);

        let mut after = db.begin().await?;
        let rows = after.fetch("select title from notes", &[]).await?;
        assert_eq!(rows.len(), 0);
        Ok(())
    }
}
