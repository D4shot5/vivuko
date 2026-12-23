#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_testing::{FixtureApp, Run};

    const ROUTE: &str = r#"use vivuko::prelude::*;

use crate::services::greeting;

#[loader]
async fn load(name: String) -> Result<String> {
    Ok(greeting::hello(&name))
}

/// Wave at someone.
#[server]
#[tool(scope = "people:write")]
async fn wave(times: u32, _user: Auth) -> Result<u32> {
    Ok(times)
}
"#;

    const SERVICE: &str = r#"pub fn hello(name: &str) -> String {
    format!("Hello {name}")
}
"#;

    fn blog() -> vivuko::Result<FixtureApp> {
        let app = FixtureApp::copy("blog")?;
        app.write("src/routes/people/{name}.rs", ROUTE)?;
        app.write("src/services/greeting.rs", SERVICE)?;
        app.write("src/services/mod.rs", "pub mod greeting;\n")?;
        Ok(app)
    }

    fn json_of(run: &Run) -> Value {
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());
        serde_json::from_str(run.stdout()).unwrap()
    }

    fn paths(context: &Value) -> Vec<&str> {
        context["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file["path"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn an_agent_gets_the_route_its_functions_and_the_files_it_uses() -> vivuko::Result<()> {
        let context = json_of(&blog()?.run(&["context", "people.name", "--json"])?);

        assert_eq!(context["route"]["path"], "/people/{name}");
        assert_eq!(context["fns"][0]["name"], "people::wave");
        assert_eq!(context["fns"].as_array().unwrap().len(), 1);
        assert_eq!(context["tools"][0]["scope"], "people:write");
        assert_eq!(
            context["files"],
            json!([
                { "path": "src/routes/people/{name}.rs", "text": ROUTE },
                { "path": "src/services/greeting.rs", "text": SERVICE },
            ])
        );
        assert_eq!(context["left_out"], json!([]));
        Ok(())
    }

    #[test]
    fn the_file_name_and_the_dotted_name_mean_the_same_route() -> vivuko::Result<()> {
        let app = blog()?;

        let dotted = app.run(&["context", "people.name", "--json"])?;
        let path = app.run(&["context", "people/{name}", "--json"])?;

        assert_eq!(json_of(&dotted), json_of(&path));
        Ok(())
    }

    #[test]
    fn the_answer_stays_inside_the_token_limit_and_names_what_is_left_out() -> vivuko::Result<()> {
        let app = blog()?;
        app.write(
            "src/services/greeting.rs",
            &format!(
                "{SERVICE}\npub const LONG: &str = \"{}\";\n",
                "a ".repeat(20_000)
            ),
        )?;

        let run = app.run(&["context", "people.name", "--max-tokens", "2000", "--json"])?;
        let context = json_of(&run);

        assert!(context["tokens"].as_u64().unwrap() <= 2000);
        assert!(run.stdout().len() <= 2000 * 4);
        assert_eq!(paths(&context), ["src/routes/people/{name}.rs"]);
        assert_eq!(context["left_out"], json!(["src/services/greeting.rs"]));
        Ok(())
    }

    #[test]
    fn a_limit_too_small_for_the_route_itself_is_refused() -> vivuko::Result<()> {
        let run = blog()?.run(&["context", "people.name", "--max-tokens", "5"])?;

        assert_eq!(run.exit_code(), 2);
        assert_eq!(run.stdout(), "");
        assert!(run.stderr().contains("--max-tokens"));
        Ok(())
    }

    #[test]
    fn an_unknown_route_is_refused_with_the_closest_one() -> vivuko::Result<()> {
        let run = blog()?.run(&["context", "people.nobody"])?;

        assert_eq!(run.exit_code(), 2);
        assert_eq!(run.stdout(), "");
        assert!(run.stderr().contains("people.nobody"));
        assert!(run.stderr().contains("people.name"));
        Ok(())
    }
}
