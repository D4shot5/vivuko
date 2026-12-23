#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko::db::query;
    use vivuko::raw::sqlx;
    use vivuko_testing::{FixtureApp, TestDb, compile};

    const RATES: &str = r#"use vivuko::db::{Page, repo};

pub struct Rate {
    pub currency: String,
    pub cents: i64,
}

#[repo(external, read = "public")]
impl Rates {
    pub async fn all(&self, page: Page) -> vivuko::Result<Vec<Rate>> {
        let rates = [("EUR", 100), ("USD", 117)];
        Ok(rates
            .into_iter()
            .take(usize::try_from(page.limit()).unwrap_or_default())
            .map(|(currency, cents)| Rate { currency: currency.to_owned(), cents })
            .collect())
    }
}

pub async fn first(db: &vivuko::db::Db) -> vivuko::Result<Vec<Rate>> {
    db.rates().all(Page::first(1)).await
}
"#;

    fn uncovered(app: &FixtureApp) -> vivuko::Result<Value> {
        let run = app.run(&["status", "--json"])?;
        let status: Value = serde_json::from_str(run.stdout()).unwrap();
        Ok(status["uncovered"].clone())
    }

    #[tokio::test]
    async fn raw_code_and_the_app_work_on_the_same_database() -> vivuko::Result<()> {
        let database = TestDb::new().await?;
        let pool = vivuko::raw::postgres(database.db()).unwrap();

        sqlx::raw_sql(
            "insert into posts (id, title, summary, likes) values
         ('0190163d-8694-739b-aea5-966000000001', 'Raw', '', 4)",
        )
        .execute(pool)
        .await
        .unwrap();

        let row = query!("select title, likes from posts limit 2")
            .fetch_one(database.db())
            .await?;
        assert_eq!((row.title.as_str(), row.likes), ("Raw", 4));
        Ok(())
    }

    #[test]
    fn a_repo_over_an_api_compiles_only_with_a_read_policy_and_a_page() -> vivuko::Result<()> {
        let complete = compile(RATES)?;
        assert!(complete.passes(), "{}", complete.message());

        let without_policy = compile(&RATES.replace(r#", read = "public""#, ""))?;
        assert!(!without_policy.passes());
        assert_eq!(without_policy.code(), Some("S0614"));
        assert_eq!(without_policy.line(), Some(8));

        let without_page = compile(
            &RATES
                .replace("&self, page: Page", "&self")
                .replace("page.limit()", "2_i64")
                .replace("all(Page::first(1))", "all()"),
        )?;
        assert!(!without_page.passes());
        assert_eq!(without_page.code(), Some("S0615"));
        assert_eq!(without_page.line(), Some(10));
        Ok(())
    }

    #[test]
    fn status_names_what_an_app_loses_with_a_repo_over_an_api() -> vivuko::Result<()> {
        let blog = FixtureApp::copy("blog")?;
        assert_eq!(uncovered(&blog)?, json!([]));

        blog.write("src/db/rates.rs", RATES)?;
        let modules = blog.read("src/db/mod.rs")?;
        blog.write("src/db/mod.rs", &format!("pub mod rates;\n{modules}"))?;

        assert_eq!(
            uncovered(&blog)?,
            json!([{
                "class": "unbounded-list-query",
                "cause": "#[repo(external)] in src/db/rates.rs",
                "lost": ["S0615"]
            }])
        );
        Ok(())
    }

    #[test]
    fn status_names_what_an_app_loses_when_it_turns_on_raw() -> vivuko::Result<()> {
        let blog = FixtureApp::copy("blog")?;
        let source = blog.read("src/main.rs")?;
        blog.write(
            "src/main.rs",
            &format!("{source}\npub use vivuko::raw::sqlx::PgPool;\n"),
        )?;
        let refused = blog.run(&["check", "--json"])?;
        assert_eq!(refused.exit_code(), 1);
        assert_eq!(refused.report()?.count_errors(), 1);

        let manifest = blog.read("Cargo.toml")?;
        blog.write(
            "Cargo.toml",
            &format!("{manifest}\n[features]\ndefault = [\"vivuko/raw-sqlx-0-9\"]\n"),
        )?;
        let accepted = blog.run(&["check", "--json"])?;
        assert_eq!(accepted.exit_code(), 0, "{}", accepted.stdout());

        assert_eq!(
            uncovered(&blog)?,
            json!([{
                "class": "sql-injection",
                "cause": "raw-sqlx-0-9 in Cargo.toml",
                "lost": ["query!"]
            }])
        );
        Ok(())
    }
}
