#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output};

    use tempfile::NamedTempFile;

    const GOOD: &str = r#"name: ci

on:
  pull_request:
  push:
    branches: [main]

jobs:
  guard:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          fetch-depth: 0
      - run: vivuko guard --fast --json
      - run: vivuko guard policy --json
"#;

    fn check(workflow: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["ci", "--check"])
            .arg(workflow)
            .output()
            .unwrap()
    }

    fn check_text(text: &str) -> (Option<i32>, String) {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        let run = check(file.path());
        (run.status.code(), String::from_utf8(run.stderr).unwrap())
    }

    fn changed(from: &str, to: &str) -> String {
        let text = GOOD.replace(from, to);
        assert_ne!(text, GOOD);
        text
    }

    #[test]
    fn every_pull_request_to_this_repo_runs_both_checks() {
        let workflow = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/ci.yml");
        let run = check(&workflow);
        assert_eq!(String::from_utf8(run.stderr).unwrap(), "");
        assert_eq!(run.status.code(), Some(0));
        assert_eq!(check_text(GOOD), (Some(0), String::new()));
    }

    #[test]
    fn a_workflow_that_lost_a_check_is_refused_by_name() {
        for command in ["vivuko guard --fast", "vivuko guard policy"] {
            let step = format!("      - run: {command} --json\n");
            let only_printed = format!("      - run: echo \"{command} --json\"\n");
            for text in [changed(&step, ""), changed(&step, &only_printed)] {
                let (code, message) = check_text(&text);
                assert_eq!(code, Some(1), "{text}");
                assert!(message.contains(command), "{message}");
            }
        }
    }

    #[test]
    fn a_check_that_is_allowed_to_fail_is_refused() {
        let policy = "vivuko guard policy --json\n";
        for text in [
            changed(policy, "vivuko guard policy --json || true\n"),
            changed(
                policy,
                "vivuko guard policy --json\n        continue-on-error: true\n",
            ),
            changed("  guard:\n", "  guard:\n    continue-on-error: true\n"),
        ] {
            let (code, message) = check_text(&text);
            assert_eq!(code, Some(1), "{text}");
            assert!(message.contains("vivuko guard policy"), "{message}");
        }
    }

    #[test]
    fn a_workflow_that_skips_pull_requests_is_refused() {
        for text in [
            changed("  pull_request:\n", ""),
            changed(
                "  guard:\n",
                "  guard:\n    if: github.event_name == 'push'\n",
            ),
        ] {
            let (code, message) = check_text(&text);
            assert_eq!(code, Some(1), "{text}");
            assert!(message.contains("pull_request"), "{message}");
        }
    }
}
