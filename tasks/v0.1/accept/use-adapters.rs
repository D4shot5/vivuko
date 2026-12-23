#[cfg(test)]
mod tests {
    use vivuko_testing::{FixtureApp, Run};

    const SHELF: &str = r#"use std::sync::Arc;
use std::time::Duration;

use vivuko::adapter::Adapter;
use vivuko::cache::{CachePort, MemoryCache};
use vivuko::config::Source;
use vivuko::time::Clock;

pub struct Shelf(MemoryCache);

impl Adapter for Shelf {
    fn open(_source: &Source, clock: Arc<dyn Clock>) -> vivuko::Result<Self> {
        Ok(Self(MemoryCache::new(clock)))
    }
}

impl CachePort for Shelf {
    async fn get(&self, key: &str) -> vivuko::Result<Option<Vec<u8>>> {
        self.0.get(&format!("shelf:{key}")).await
    }

    async fn put(&self, key: &str, _value: Vec<u8>, ttl: Duration) -> vivuko::Result<()> {
        self.0.put(&format!("shelf:{key}"), b"from the shelf".to_vec(), ttl).await
    }

    async fn remove(&self, key: &str) -> vivuko::Result<()> {
        self.0.remove(&format!("shelf:{key}")).await
    }
}

pub struct Chair;
"#;

    const READS_BACK: &str = r#"use std::time::Duration;

use vivuko::test::TestApp;

#[vivuko::test]
async fn the_app_reads_what_its_cache_kept(app: TestApp) -> vivuko::Result<()> {
    app.cache().put("greeting", b"hello".to_vec(), Duration::from_secs(60)).await?;
    assert_eq!(app.cache().get("greeting").await?, Some(b"KEPT".to_vec()));
    Ok(())
}
"#;

    fn app(chosen: &str) -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("blog")?;
        app.write("src/adapters.rs", SHELF)?;
        let main = app.read("src/main.rs")?;
        app.write("src/main.rs", &format!("mod adapters;\n{main}"))?;
        let config = app.read("Vivuko.toml")?;
        app.write("Vivuko.toml", &format!("{config}\n[use]\n{chosen}\n"))?;
        Ok(app)
    }

    fn refused(chosen: &str) -> vivuko::Result<Run> {
        let run = app(chosen)?.run(&["check", "--json"])?;
        assert_eq!(run.exit_code(), 1, "{chosen}");
        Ok(run)
    }

    #[test]
    fn an_app_runs_on_the_adapter_it_names() -> vivuko::Result<()> {
        let own = app(r#"cache = "crate::adapters::Shelf""#)?;
        own.write(
            "tests/cache.rs",
            &READS_BACK.replace("KEPT", "from the shelf"),
        )?;
        let run = own.run(&["test", "--json"])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stdout());

        let ours = FixtureApp::copy("blog")?;
        ours.write("tests/cache.rs", &READS_BACK.replace("KEPT", "hello"))?;
        let run = ours.run(&["test", "--json"])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stdout());
        Ok(())
    }

    #[test]
    fn an_adapter_that_does_not_fit_the_port_is_an_error_with_a_fix() -> vivuko::Result<()> {
        for (chosen, port) in [
            (r#"cache = "crate::adapters::Chair""#, "CachePort"),
            (r#"db = "crate::adapters::Shelf""#, "DbPort"),
        ] {
            let config = app(chosen)?.read("Vivuko.toml")?;
            let line = config.lines().position(|line| line == chosen).unwrap() + 1;

            let report = refused(chosen)?.report()?;
            assert_eq!(report.diagnostics.len(), 1, "{chosen}");
            let finding = &report.diagnostics[0];
            assert_eq!(finding.code, "S0906");
            let location = finding.location.as_ref().unwrap();
            assert_eq!(
                (location.file.as_str(), location.line),
                ("Vivuko.toml", line)
            );
            let fix = finding.fix.as_ref().unwrap().summary.as_deref().unwrap();
            assert!(fix.contains(port), "{fix}");
        }
        Ok(())
    }

    #[test]
    fn an_adapter_that_does_not_exist_is_named_in_the_error() -> vivuko::Result<()> {
        let report = refused(r#"cache = "crate::adapters::Missing""#)?.report()?;
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.diagnostics[0].code, "S0906");
        assert!(
            report.diagnostics[0]
                .message
                .contains("crate::adapters::Missing"),
            "{}",
            report.diagnostics[0].message
        );
        Ok(())
    }
}
