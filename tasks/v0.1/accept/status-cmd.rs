#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_testing::{FixtureApp, Run};

    fn answer(run: &Run) -> Value {
        serde_json::from_str(run.stdout()).unwrap()
    }

    #[test]
    fn a_healthy_app_has_empty_lists_and_not_missing_ones() -> vivuko::Result<()> {
        for name in ["minimal", "blog"] {
            let run = FixtureApp::copy(name)?.run(&["status", "--json"])?;
            assert_eq!(run.exit_code(), 0, "{name}");
            assert_eq!(
                answer(&run),
                json!({ "broken": [], "next": [], "uncovered": [] }),
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_broken_check_is_listed_and_its_repair_is_next() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/news.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#,
        )?;
        let run = app.run(&["status", "--json"])?;
        assert_eq!(run.exit_code(), 1);
        let status = answer(&run);
        assert_eq!(status["broken"].as_array().unwrap().len(), 1);
        assert_eq!(status["broken"][0]["code"], "G3-SWALLOWED-ERROR");
        assert_eq!(status["broken"][0]["location"]["line"], 5);
        assert_eq!(status["next"].as_array().unwrap().len(), 1);
        assert_eq!(status["next"][0]["code"], "G3-SWALLOWED-ERROR");
        assert_eq!(
            status["next"][0]["do"],
            status["broken"][0]["fix"]["summary"]
        );
        Ok(())
    }

    #[test]
    fn a_file_that_stops_the_build_comes_before_every_other_repair() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        app.write(
            "src/routes/archive.rs",
            r#"use vivuko::prelude::*;

#[loader]
async fn load() -> Result<u32> {
    std::fs::read_to_string("news.txt").ok();
    Ok(1)
}
"#,
        )?;
        app.write("src/routes/news.rs", "fn page( -> {\n")?;
        let status = answer(&app.run(&["status", "--json"])?);
        assert_eq!(status["next"][0]["file"], "src/routes/news.rs");
        Ok(())
    }

    #[test]
    fn a_client_of_your_own_lists_every_protection_that_is_off() -> vivuko::Result<()> {
        let run = FixtureApp::copy("own-db-client")?.run(&["status", "--json"])?;
        assert_eq!(run.exit_code(), 0);
        let status = answer(&run);
        assert_eq!(status["broken"], json!([]));
        let uncovered = status["uncovered"].as_array().unwrap();
        let lost: Vec<(&str, &Value)> = uncovered
            .iter()
            .map(|row| (row["class"].as_str().unwrap(), &row["lost"]))
            .collect();
        assert_eq!(
            lost,
            [
                ("missing-authorization", &json!(["S0612"])),
                ("sql-injection", &json!(["query!"])),
                ("unauthorized-read", &json!(["S0614"])),
                ("unbounded-list", &json!(["S0615"])),
            ]
        );
        for row in uncovered {
            assert!(row["cause"].as_str().unwrap().contains("Cargo.toml"));
        }
        Ok(())
    }

    #[test]
    fn a_person_reads_the_same_lost_protections() -> vivuko::Result<()> {
        let run = FixtureApp::copy("own-db-client")?.run(&["status"])?;
        assert_eq!(run.exit_code(), 0);
        let unnamed: Vec<&str> = ["S0612", "query!", "S0614", "S0615", "Cargo.toml"]
            .into_iter()
            .filter(|lost| !run.stdout().contains(lost))
            .collect();
        assert_eq!(unnamed, Vec::<&str>::new());
        Ok(())
    }
}
