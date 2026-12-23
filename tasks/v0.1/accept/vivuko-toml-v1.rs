#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use serde_json::Value;
    use vivuko::config::check;

    const COMPLETE: &str = r#"page_size = 20

[env.test]
page_size = 5

[agent]
enabled = true

[agent.tokens.editor]
token = "${EDITOR_TOKEN}"
scopes = ["posts:read", "posts:write"]

[use]
cache = "crate::adapters::Shelf"

[ext.motion]
reduced = "static"

[ext.motion.springs]
stiffness = 120
"#;

    fn read(path: &str) -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join(path)).unwrap()
    }

    fn findings(text: &str) -> Vec<(String, usize)> {
        check(text)
            .diagnostics
            .into_iter()
            .map(|found| (found.code, found.location.unwrap().line))
            .collect()
    }

    fn fixtures(folder: &str) -> Vec<(String, String)> {
        let folder = format!("schemas/fixtures/vivuko-toml.v1/{folder}");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_dir(root.join(&folder))
            .unwrap()
            .map(|entry| {
                let name = entry.unwrap().file_name().into_string().unwrap();
                let text = read(&format!("{folder}/{name}"));
                (name, text)
            })
            .collect()
    }

    #[test]
    fn extensions_adapters_and_agent_tokens_already_have_their_place() {
        assert_eq!(findings(COMPLETE), []);
    }

    #[test]
    fn an_unknown_key_is_reported_on_its_line_with_the_key_that_was_meant() {
        for (right, wrong, line, meant) in [
            ("[agent]", "[agnet]", 6, "agent"),
            ("enabled = true", "enable = true", 7, "enabled"),
            ("scopes = ", "scope = ", 11, "scopes"),
            ("cache = ", "cash = ", 14, "cache"),
            ("[ext.motion]", "[extension.motion]", 16, "ext"),
        ] {
            let text = COMPLETE.replacen(right, wrong, 1);
            let report = check(&text);
            let found = report.diagnostics.first().unwrap();
            assert_eq!(found.code, "S0905", "{wrong}");
            let location = found.location.as_ref().unwrap();
            assert_eq!(
                (location.file.as_str(), location.line),
                ("Vivuko.toml", line),
                "{wrong}"
            );
            let fix = found.fix.as_ref().unwrap().summary.as_deref().unwrap();
            assert!(fix.contains(&format!("`{meant}`")), "{wrong}: {fix}");
        }
    }

    #[test]
    fn every_unknown_key_is_reported_in_one_run() {
        let text = COMPLETE
            .replace("enabled", "enable")
            .replace("cache", "cash");
        let expected = [("S0905".to_owned(), 7), ("S0905".to_owned(), 14)];
        assert_eq!(findings(&text), expected);
    }

    #[test]
    fn the_example_file_is_correct_and_shows_every_table_of_the_schema() {
        let example = read("Vivuko.toml.example");
        assert_eq!(findings(&example), []);

        let schema: Value = serde_json::from_str(&read("schemas/vivuko-toml.v1.json")).unwrap();
        let known: BTreeSet<&String> = schema["properties"].as_object().unwrap().keys().collect();
        let example: toml::Table = example.parse().unwrap();
        let shown: BTreeSet<&String> = example.keys().collect();
        let missing: Vec<&&String> = known.difference(&shown).collect();
        assert_eq!(missing, Vec::<&&String>::new());
        for table in ["agent", "env", "ext", "guard", "use"] {
            assert!(known.contains(&table.to_owned()), "{table} is not reserved");
        }
    }

    #[test]
    fn the_reader_accepts_and_refuses_the_same_files_as_the_frozen_schema() {
        let frozen = read("schemas/frozen.sha256");
        assert!(
            frozen
                .lines()
                .any(|line| line.ends_with("  vivuko-toml.v1.json"))
        );

        let (valid, invalid) = (fixtures("valid"), fixtures("invalid"));
        assert!(valid.len() >= 2 && invalid.len() >= 4);
        for (name, text) in valid {
            assert_eq!(findings(&text), [], "{name}");
        }
        for (name, text) in invalid {
            assert!(check(&text).has_errors(), "{name} was accepted");
        }
    }
}
