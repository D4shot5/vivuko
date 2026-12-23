#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::Path;
    use std::process::Command;

    use tempfile::TempDir;
    use vivuko_diag::Report;

    const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    const PLAN: &str = "## 26. Roadmap\n\n### v0.2: App Basics (weeks 11-18)\n- [ ] flash messages\n- [ ] prefetch on intent\n- **Exit:** both work\n\n### v0.3: Later\n- [ ] signals\n";
    const TASK: &str = r#"id = "flash"
title = "Flash messages"
kind = "build"
week = 11
lane = "dev"
days = 1.0
goal = "A message shows once after a redirect."
crates = ["vivuko-server"]
api = """
pub fn flash(text: &str)
"""
plan = ["§26"]
reads = ["task.v1"]
agent_surface = "none: a library API"
roadmap = ["flash messages", "prefetch on intent"]
"#;
    const ACCEPT: &str =
        "#[test]\nfn a_message_shows_only_once() {\n    assert_eq!(shown(), 1);\n}\n";

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        let folder = path.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        let mut file = tempfile::Builder::new().tempfile_in(folder).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.persist(path).unwrap();
    }

    fn plan_check(root: &Path) -> (Option<i32>, Vec<(String, String)>) {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["plan-check", "--milestone", "v0.2", "--json", "--root"])
            .arg(root)
            .output()
            .unwrap();
        let report: Report = serde_json::from_slice(&output.stdout).unwrap();
        let findings = report
            .diagnostics
            .into_iter()
            .map(|finding| (finding.code, finding.message))
            .collect();
        (output.status.code(), findings)
    }

    fn with_task(task: &str) -> (Option<i32>, Vec<(String, String)>) {
        let root = TempDir::new().unwrap();
        let frozen =
            fs::read_to_string(Path::new(REPOSITORY).join("schemas/frozen.sha256")).unwrap();
        put(root.path(), "schemas/frozen.sha256", &frozen);
        put(root.path(), "docs/plan/13-roadmap.md", PLAN);
        put(root.path(), "docs/decisions/README.md", "# Decisions\n");
        put(root.path(), "tasks/v0.2/flash.toml", task);
        put(root.path(), "tasks/v0.2/accept/flash.rs", ACCEPT);
        plan_check(root.path())
    }

    #[test]
    fn every_line_of_the_v0_2_roadmap_has_a_task_that_is_ready() {
        assert_eq!(plan_check(Path::new(REPOSITORY)), (Some(0), Vec::new()));
    }

    #[test]
    fn a_roadmap_line_without_a_task_is_named() {
        assert_eq!(with_task(TASK), (Some(0), Vec::new()));

        let (code, findings) = with_task(&TASK.replace(", \"prefetch on intent\"", ""));
        assert_eq!(code, Some(1));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].0, "G1-PLAN-READY");
        assert!(findings[0].1.contains("prefetch on intent"), "{findings:?}");
    }

    #[test]
    fn a_task_that_names_a_line_the_roadmap_does_not_have_is_refused() {
        let (code, findings) = with_task(&TASK.replace(
            "\"prefetch on intent\"]",
            "\"prefetch on intent\", \"signals\"]",
        ));
        assert_eq!(code, Some(1));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].0, "G1-TASK-ENTRY");
        assert!(findings[0].1.contains("signals"), "{findings:?}");
    }

    #[test]
    fn a_task_can_read_the_task_format_because_it_is_frozen() {
        assert_eq!(with_task(TASK), (Some(0), Vec::new()));

        let (code, findings) = with_task(&TASK.replace("task.v1", "nav.v1"));
        assert_eq!(code, Some(1));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].0, "G1-TASK-ENTRY");
        assert!(findings[0].1.contains("nav.v1"), "{findings:?}");
    }
}
