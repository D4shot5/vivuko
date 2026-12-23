#[cfg(test)]
mod tests {
    use vivuko::config::{Config, Source};
    use vivuko::types::Secret;
    use vivuko_testing::compile;

    #[derive(Config)]
    struct AppConfig {
        database_url: Secret<String>,
        page_size: u32,
    }

    const URL: &str = "postgres://blog:hunter2@localhost/blog";

    const COMPLETE: &str = r#"
database_url = "${DATABASE_URL}"
page_size = 20

[env.test]
page_size = 5
"#;

    const READER: &str = r#"use vivuko::types::Secret;

pub fn show(secret: &Secret<String>) -> String {
    format!("{}", secret == secret)
}

pub fn as_json<T: vivuko::serde::Serialize>(_value: &T) -> String {
    String::new()
}
"#;

    const COMPARED: &str = r#"format!("{}", secret == secret)"#;

    fn load(toml: &str, env: &[(&str, &str)]) -> vivuko::Result<AppConfig> {
        AppConfig::load(&Source::from_parts(toml, env)?)
    }

    fn refused(toml: &str, env: &[(&str, &str)]) -> vivuko::Error {
        load(toml, env).err().unwrap()
    }

    #[test]
    fn an_app_reads_its_file_and_the_environment_into_its_own_struct() -> vivuko::Result<()> {
        let config = load(COMPLETE, &[("PATH", "/bin"), ("DATABASE_URL", URL)])?;
        assert_eq!(config.page_size, 20);

        let same = load(&format!("database_url = \"{URL}\"\npage_size = 1\n"), &[])?;
        assert!(config.database_url == same.database_url);
        let other = load(COMPLETE, &[("DATABASE_URL", "postgres://localhost/other")])?;
        assert!(config.database_url != other.database_url);
        Ok(())
    }

    #[test]
    fn the_environment_wins_over_the_file_and_the_test_table_over_the_rest_of_it()
    -> vivuko::Result<()> {
        let url = ("DATABASE_URL", URL);
        let test = ("VIVUKO_ENV", "test");
        let size = ("PAGE_SIZE", "50");
        assert_eq!(load(COMPLETE, &[url, test])?.page_size, 5);
        assert_eq!(load(COMPLETE, &[url, size])?.page_size, 50);
        assert_eq!(load(COMPLETE, &[url, test, size])?.page_size, 50);
        Ok(())
    }

    #[test]
    fn a_missing_key_names_itself_and_both_places_to_set_it() {
        for (toml, database, key, variable) in [
            ("page_size = 20\n", None, "`database_url`", "DATABASE_URL"),
            (COMPLETE, None, "`database_url`", "DATABASE_URL"),
            ("", Some(URL), "`page_size`", "PAGE_SIZE"),
        ] {
            let env: Vec<(&str, &str)> = database
                .map(|url| ("DATABASE_URL", url))
                .into_iter()
                .collect();
            let error = refused(toml, &env);
            assert_eq!(error.code(), "S0904", "{toml}");
            for part in [key, variable, "Vivuko.toml"] {
                assert!(error.message().contains(part), "{part}: {error}");
            }
        }
    }

    #[test]
    fn an_unknown_key_names_itself_and_the_key_that_was_meant_but_not_its_value() {
        let extra = format!("{COMPLETE}\n[env.dev]\npage_sizes = 5\n");
        let instead = format!("database_ulr = \"{URL}\"\npage_size = 20\n");
        for (toml, written, meant) in [
            (extra, "`page_sizes`", "`page_size`"),
            (instead, "`database_ulr`", "`database_url`"),
        ] {
            let error = refused(&toml, &[("DATABASE_URL", URL)]);
            assert_eq!(error.code(), "S0905", "{toml}");
            for part in [written, meant] {
                assert!(error.message().contains(part), "{part}: {error}");
            }
            let report = error.to_diagnostic().to_json().unwrap();
            assert!(!report.contains("hunter2"), "{report}");
        }
    }

    #[test]
    fn code_that_prints_a_secret_or_writes_it_as_json_does_not_compile() -> vivuko::Result<()> {
        let compared = compile(READER)?;
        assert!(compared.passes(), "{}", compared.message());

        for (leak, code) in [
            (r#"format!("{secret}")"#, "E0277"),
            (r#"format!("{secret:?}")"#, "E0277"),
            ("secret.to_string()", "E0599"),
            ("as_json(secret)", "E0277"),
        ] {
            let refused = compile(&READER.replace(COMPARED, leak))?;
            assert!(!refused.passes(), "{leak} compiled");
            assert_eq!(
                (refused.code(), refused.line()),
                (Some(code), Some(4)),
                "{leak}"
            );
        }
        Ok(())
    }
}
