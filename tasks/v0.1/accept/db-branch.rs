#[cfg(test)]
mod tests {
    use std::thread;

    use serde_json::Value;
    use vivuko::config::{Config, Source};
    use vivuko::db::{Db, query};
    use vivuko::types::Secret;
    use vivuko_testing::{FixtureApp, Run};

    #[derive(Config)]
    struct Connection {
        database_url: Secret<String>,
    }

    const SEED: &str = "insert into posts (id, title, summary, likes) values
    ('0190163d-8694-739b-aea5-966000000001', 'First', '', 0),
    ('0190163d-8694-739b-aea5-966000000002', 'Second', '', 0);
";

    fn blog() -> vivuko::Result<FixtureApp> {
        let blog = FixtureApp::copy("blog")?;
        blog.write("seeds/dev.sql", SEED)?;
        for command in ["migrate", "seed"] {
            let run = blog.run(&["db", command])?;
            assert_eq!(run.exit_code(), 0, "db {command}: {}", run.stderr());
        }
        Ok(blog)
    }

    async fn open(run: &Run) -> vivuko::Result<Db> {
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());
        let answer: Value = serde_json::from_str(run.stdout()).unwrap();
        let url = answer["database_url"].as_str().unwrap();
        let source = Source::from_parts("", &[("DATABASE_URL", url)])?;
        Db::connect(&Connection::load(&source)?.database_url).await
    }

    async fn titles(db: &Db) -> vivuko::Result<Vec<String>> {
        let rows = query!("select title from posts order by id limit 10")
            .fetch_all(db)
            .await?;
        Ok(rows.into_iter().map(|row| row.title).collect())
    }

    #[tokio::test]
    async fn a_branch_has_the_rows_of_the_dev_database_and_keeps_its_changes_to_itself()
    -> vivuko::Result<()> {
        let blog = blog()?;
        let first = open(&blog.run(&["db", "branch", "agent-one", "--json"])?).await?;
        assert_eq!(titles(&first).await?, ["First", "Second"]);

        query!("delete from posts where title = 'First'")
            .execute(&first)
            .await?;
        let second = open(&blog.run(&["db", "branch", "agent-two", "--json"])?).await?;

        assert_eq!(titles(&first).await?, ["Second"]);
        assert_eq!(titles(&second).await?, ["First", "Second"]);
        Ok(())
    }

    #[tokio::test]
    async fn asking_for_the_same_branch_again_keeps_the_work_in_it() -> vivuko::Result<()> {
        let blog = blog()?;
        let before = open(&blog.run(&["db", "branch", "agent-one", "--json"])?).await?;
        query!("update posts set title = 'Changed' where title = 'First'")
            .execute(&before)
            .await?;

        let after = open(&blog.run(&["db", "branch", "agent-one", "--json"])?).await?;
        assert_eq!(titles(&after).await?, ["Changed", "Second"]);
        Ok(())
    }

    #[tokio::test]
    async fn agents_that_branch_at_the_same_time_each_get_a_copy() -> vivuko::Result<()> {
        let blog = blog()?;
        let names = ["agent-1", "agent-2", "agent-3", "agent-4"];
        let runs: Vec<Run> = thread::scope(|scope| {
            let started = names.map(|name| {
                let blog = &blog;
                scope.spawn(move || blog.run(&["db", "branch", name, "--json"]))
            });
            started
                .into_iter()
                .map(|run| run.join().unwrap())
                .collect::<vivuko::Result<_>>()
        })?;

        let mut branches = Vec::new();
        for run in &runs {
            branches.push(open(run).await?);
        }
        for (branch, name) in branches.iter().zip(names) {
            query!("update posts set title = $1 where title = 'First'", name)
                .execute(branch)
                .await?;
        }
        for (branch, name) in branches.iter().zip(names) {
            assert_eq!(titles(branch).await?, [name, "Second"]);
        }
        Ok(())
    }

    #[test]
    fn a_name_that_is_no_plain_word_is_wrong_usage_and_makes_nothing() -> vivuko::Result<()> {
        let blog = blog()?;
        let too_long = "a".repeat(64);
        for name in [
            "",
            "../main",
            "two words",
            "x\"; drop table posts; --",
            &too_long,
        ] {
            let run = blog.run(&["db", "branch", name, "--json"])?;
            assert_eq!(run.exit_code(), 2, "{name:?}");
            assert!(!run.stdout().contains("database_url"), "{name:?}");
        }
        Ok(())
    }
}
