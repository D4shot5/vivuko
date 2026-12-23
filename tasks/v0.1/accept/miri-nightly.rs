#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output};

    use tempfile::NamedTempFile;

    const TEST_LINE: &str = "cargo \"+$NIGHTLY\" miri test -p vivuko-diag -p vivuko-router -p vivuko-render -p vivuko-policy --locked";

    fn workflow(test_line: &str) -> String {
        format!(
            r#"name: nightly

on:
  schedule:
    - cron: "41 3 * * *"

jobs:
  miri:
    runs-on: ubuntu-24.04
    steps:
      - run: {test_line}
  other:
    runs-on: ubuntu-24.04
    steps:
      - run: cargo test -p vivuko-router -p vivuko-render -p vivuko-policy
"#
        )
    }

    fn check(path: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["miri", "--check"])
            .arg(path)
            .output()
            .unwrap()
    }

    fn check_text(text: &str) -> (Option<i32>, String) {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        let run = check(file.path());
        (run.status.code(), String::from_utf8(run.stderr).unwrap())
    }

    #[test]
    fn the_nightly_job_of_this_repo_runs_every_crate_of_the_list() {
        let nightly =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/nightly.yml");
        let run = check(&nightly);
        assert_eq!(String::from_utf8(run.stderr).unwrap(), "");
        assert_eq!(run.status.code(), Some(0));
        assert_eq!(check_text(&workflow(TEST_LINE)), (Some(0), String::new()));
    }

    #[test]
    fn a_job_that_leaves_out_a_crate_is_refused_with_its_name() {
        for name in [
            "vivuko-diag",
            "vivuko-router",
            "vivuko-render",
            "vivuko-policy",
        ] {
            let line = TEST_LINE.replace(&format!(" -p {name}"), "");
            assert_ne!(line, TEST_LINE);
            let (code, message) = check_text(&workflow(&line));
            assert_eq!(code, Some(1), "{name}");
            assert!(message.contains(name), "{message}");
        }
    }

    #[test]
    fn a_job_that_builds_the_tests_without_running_them_is_refused() {
        for line in [
            TEST_LINE.replace("--locked", "--locked --no-run"),
            TEST_LINE.replace("miri test", "miri setup"),
            format!("{TEST_LINE} || true"),
        ] {
            let (code, message) = check_text(&workflow(&line));
            assert_eq!(code, Some(1), "{line}");
            assert!(message.contains("miri test"), "{message}");
        }
    }
}
