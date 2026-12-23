#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use vivuko_db::bar::{Status, judge};

    const PUBLISHED: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/batteries/db.json"
    ));

    fn comparison() -> Value {
        json!({
            "battery": "db",
            "alternatives": ["sqlx", "Prisma"],
            "features": [
                { "task": "query checked at compile time", "battery": true, "sqlx": true, "Prisma": true },
                { "task": "schema generated from models", "battery": false, "sqlx": false, "Prisma": true }
            ],
            "not_offered": ["schema generated from models"],
            "speed": [{ "case": "read one row", "battery_ns": 105_000, "direct_ns": 100_000 }],
            "agents": [{
                "task": "add-a-repo",
                "battery": { "runs": 10, "passed": 9, "hand_written_lines": 20 },
                "direct": { "runs": 10, "passed": 9, "hand_written_lines": 21 }
            }],
            "adapters": [
                { "name": "postgres", "examples_pass": true },
                { "name": "sqlite", "examples_pass": true }
            ],
            "status": "default"
        })
    }

    fn with(path: &str, value: Value) -> Value {
        let mut changed = comparison();
        *changed.pointer_mut(path).unwrap() = value;
        changed
    }

    fn misses(comparison: &Value) -> Vec<String> {
        let verdict = judge(&comparison.to_string()).unwrap();
        let expected = if verdict.misses().is_empty() {
            Status::Default
        } else {
            Status::Preview
        };
        assert_eq!(verdict.status(), expected);
        verdict.misses().to_vec()
    }

    #[test]
    fn a_battery_more_than_five_percent_slower_than_the_crate_below_it_is_a_preview() {
        assert_eq!(misses(&comparison()), Vec::<String>::new());
        assert_eq!(
            misses(&with("/speed/0/battery_ns", json!(105_001))),
            ["speed: read one row"]
        );
    }

    #[test]
    fn a_battery_that_agents_use_less_well_is_a_preview() {
        assert_eq!(
            misses(&with("/agents/0/battery/passed", json!(8))),
            ["agents: add-a-repo passes less often"]
        );
        assert_eq!(
            misses(&with("/agents/0/battery/hand_written_lines", json!(21))),
            ["agents: add-a-repo needs no fewer lines"]
        );
    }

    #[test]
    fn a_battery_with_an_adapter_that_breaks_the_examples_is_a_preview() {
        assert_eq!(
            misses(&with("/adapters/1/examples_pass", json!(false))),
            ["swapping: sqlite"]
        );
    }

    #[test]
    fn a_comparison_that_leaves_something_out_is_refused() {
        for (path, value) in [
            ("/alternatives", json!([])),
            ("/features", json!([])),
            ("/not_offered", json!([])),
            ("/speed", json!([])),
            ("/speed/0/direct_ns", json!(0)),
            ("/agents", json!([])),
            ("/agents/0/direct/runs", json!(0)),
            ("/adapters", json!([])),
        ] {
            let refused = judge(&with(path, value).to_string()).unwrap_err();
            let field = path.split('/').nth(1).unwrap();
            assert!(refused.message().contains(field), "{path}: {refused}");
        }
    }

    #[test]
    fn the_published_comparison_says_what_its_own_numbers_say() {
        let published: Value = serde_json::from_str(PUBLISHED).unwrap();
        assert_eq!(published["battery"], "db");
        let adapters: Vec<&str> = published["adapters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|adapter| adapter["name"].as_str().unwrap())
            .collect();
        assert_eq!(adapters, ["postgres", "sqlite"]);

        let status = match judge(PUBLISHED).unwrap().status() {
            Status::Default => "default",
            Status::Preview => "preview",
            other => panic!("unknown status {other:?}"),
        };
        assert_eq!(published["status"], status);
    }
}
