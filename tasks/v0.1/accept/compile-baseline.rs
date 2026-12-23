#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output};

    use serde_json::{Value, json};
    use tempfile::NamedTempFile;
    use vivuko_diag::Report;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    fn build_times(args: &[&Path]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("build-times")
            .args(args)
            .output()
            .unwrap()
    }

    fn file(content: &Value) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(content.to_string().as_bytes()).unwrap();
        file
    }

    fn measured() -> Value {
        json!({
            "machine": "bench-1",
            "builds": [
                { "app": "minimal", "edit": "cold", "seconds": [52.0, 50.0, 90.0] },
                { "app": "minimal", "edit": "text", "seconds": [1.2, 1.0, 1.1] },
                { "app": "minimal", "edit": "logic", "seconds": [1.3, 1.5, 1.4] },
                { "app": "minimal", "edit": "struct", "seconds": [2.0, 2.2, 2.1] },
                { "app": "routes-50", "edit": "cold", "seconds": [80.0, 81.0, 79.0] },
                { "app": "routes-50", "edit": "text", "seconds": [2.8, 2.6, 2.7] },
                { "app": "routes-50", "edit": "logic", "seconds": [2.9, 2.7, 2.8] },
                { "app": "routes-50", "edit": "struct", "seconds": [3.7, 3.6, 3.8] }
            ]
        })
    }

    fn budgets() -> Value {
        json!({
            "machine": "bench-1",
            "seconds": {
                "minimal": { "cold": 52.0, "text": 1.1, "logic": 1.4, "struct": 2.1 },
                "routes-50": { "cold": 80.0, "text": 2.7, "logic": 2.8, "struct": 3.7 }
            }
        })
    }

    fn check(result: &Value) -> (Option<i32>, Report) {
        let output = build_times(&[
            Path::new("check"),
            file(result).path(),
            Path::new("--budgets"),
            file(&budgets()).path(),
            Path::new("--json"),
        ]);
        let report = serde_json::from_slice(&output.stdout).unwrap();
        (output.status.code(), report)
    }

    #[test]
    fn the_median_of_each_measured_build_becomes_its_budget() {
        let output = build_times(&[Path::new("record"), file(&measured()).path()]);
        assert_eq!(output.status.code(), Some(0));
        let recorded: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(recorded, budgets());
    }

    #[test]
    fn a_build_more_than_ten_percent_over_its_budget_fails() {
        let mut result = measured();
        result["builds"][4]["seconds"] = json!([88.0, 88.0, 88.0]);
        let (code, report) = check(&result);
        assert_eq!((code, report.diagnostics.len()), (Some(0), 0));

        result["builds"][4]["seconds"] = json!([88.5, 88.5, 10.0]);
        let (code, report) = check(&result);
        assert_eq!((code, report.diagnostics.len()), (Some(1), 1));
        let evidence = &report.diagnostics[0].evidence;
        assert_eq!(evidence["app"], "routes-50");
        assert_eq!(evidence["edit"], "cold");
        assert_eq!(evidence["budget_seconds"], 80.0);
        assert_eq!(evidence["measured_seconds"], 88.5);
    }

    #[test]
    fn times_from_another_machine_are_not_compared() {
        let mut result = measured();
        result["machine"] = json!("a laptop");
        let (code, report) = check(&result);
        assert_eq!((code, report.diagnostics.len()), (Some(1), 1));
        let evidence = &report.diagnostics[0].evidence;
        assert_eq!(evidence["budget_machine"], "bench-1");
        assert_eq!(evidence["measured_machine"], "a laptop");
    }

    #[test]
    fn a_measurement_with_a_missing_build_sets_no_budget() {
        let mut without_build = measured();
        without_build["builds"].as_array_mut().unwrap().remove(7);
        let mut without_samples = measured();
        without_samples["builds"][7]["seconds"] = json!([]);

        for result in [without_build, without_samples] {
            let output = build_times(&[Path::new("record"), file(&result).path()]);
            assert_eq!(output.status.code(), Some(1));
            assert_eq!(output.stdout, b"");
            let reason = String::from_utf8(output.stderr).unwrap();
            assert!(reason.contains("routes-50 struct"), "{reason}");
        }
    }

    #[test]
    fn the_budgets_in_the_repository_come_from_the_recorded_bench_machine_run() {
        let root = Path::new(ROOT);
        let run = root.join("docs/development/build-times.json");
        let output = build_times(&[Path::new("record"), &run]);
        assert_eq!(output.status.code(), Some(0));
        let recorded: Value = serde_json::from_slice(&output.stdout).unwrap();

        let committed = std::fs::read_to_string(root.join(".config/build-budgets.json")).unwrap();
        assert_eq!(recorded, serde_json::from_str::<Value>(&committed).unwrap());

        let machine = recorded["machine"].as_str().unwrap();
        let hardware = std::fs::read_to_string(root.join("docs/bench-machine.md")).unwrap();
        assert!(
            hardware.lines().any(|line| line == format!("## {machine}")),
            "docs/bench-machine.md has no heading for {machine}"
        );
    }
}
