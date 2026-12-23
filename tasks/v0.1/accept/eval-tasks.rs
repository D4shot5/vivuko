#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use serde_json::{Value, json};
    use tempfile::{NamedTempFile, TempDir};
    use vivuko_diag::Report;

    const AGENTS: [&str; 2] = ["claude-code", "codex"];

    fn evals() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../evals")
    }

    fn task_ids() -> BTreeSet<String> {
        fs::read_dir(evals().join("tasks"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "toml")
            })
            .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
            .collect()
    }

    fn eval(args: &[&Path]) -> (Option<i32>, Report) {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("eval")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let report = serde_json::from_slice(&output.stdout).unwrap();
        (output.status.code(), report)
    }

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        let folder = path.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        let mut file = tempfile::Builder::new().tempfile_in(folder).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.persist(path).unwrap();
    }

    fn run(task: usize, passed: bool, silent_bug: bool, fight_turns: u32) -> Value {
        json!({
            "task": format!("task-{task}"), "agent": "claude-code", "passed": passed,
            "guard_green": passed || silent_bug, "silent_bug": silent_bug, "turns": 100,
            "fight_turns": fight_turns, "fight_rate": f64::from(fight_turns) / 100.0
        })
    }

    fn gate(passed: usize, silent_bugs: usize, fight_turns: u32) -> Option<i32> {
        let saved = |runs: Vec<Value>| {
            let mut file = NamedTempFile::new().unwrap();
            file.write_all(json!(runs).to_string().as_bytes()).unwrap();
            file
        };
        let baseline = saved(
            (0..20)
                .map(|task| run(task, task < 18, false, 10))
                .collect(),
        );
        let now = saved(
            (0..20)
                .map(|task| {
                    let silent = (passed..passed + silent_bugs).contains(&task);
                    run(task, task < passed, silent, fight_turns)
                })
                .collect(),
        );
        eval(&[Path::new("gate"), baseline.path(), now.path()]).0
    }

    #[test]
    fn ten_tasks_have_hidden_tests_that_fail_before_the_work_and_pass_after_it() {
        let tasks = task_ids();
        assert_eq!(tasks.len(), 10, "{tasks:?}");
        assert!(tasks.contains("add-a-tool-and-call-it"), "{tasks:?}");

        let (code, report) = eval(&[Path::new("check"), &evals().join("tasks")]);
        assert_eq!(report.diagnostics, []);
        assert_eq!(code, Some(0));
    }

    #[test]
    fn a_task_whose_hidden_tests_prove_nothing_is_refused() {
        let command = |script: &str| {
            json!(["git", "-c", format!("alias.work=!{script}"), "work"]).to_string()
        };
        let patch = "diff --git a/answer.txt b/answer.txt\nnew file mode 100644\n--- /dev/null\n+++ b/answer.txt\n@@ -0,0 +1 @@\n+hello\n";
        for (verify, problem) in [
            ("test -e answer.txt", None),
            ("true", Some("pass before the work")),
            ("false", Some("fail after the solution")),
        ] {
            let root = TempDir::new().unwrap();
            put(
                root.path(),
                "say-hello.toml",
                &format!(
                    "id = \"say-hello\"\nprompt = \"Write hello to answer.txt.\"\nguard = {}\nverify = {}\n",
                    command("true"),
                    command(verify)
                ),
            );
            put(root.path(), "say-hello/hidden/note.txt", "hidden\n");
            put(root.path(), "say-hello/solution.patch", patch);

            let (code, report) = eval(&[Path::new("check"), root.path()]);
            assert_eq!(code, Some(i32::from(problem.is_some())), "{verify}");
            let messages: Vec<&str> = report
                .diagnostics
                .iter()
                .map(|finding| finding.message.as_str())
                .collect();
            match problem {
                None => assert_eq!(messages, Vec::<&str>::new()),
                Some(problem) => {
                    assert_eq!(messages.len(), 1, "{messages:?}");
                    assert!(messages[0].contains("say-hello"), "{messages:?}");
                    assert!(messages[0].contains(problem), "{messages:?}");
                }
            }
        }
    }

    #[test]
    fn the_baseline_has_a_run_of_every_task_by_both_agents() {
        let text = fs::read_to_string(evals().join("baseline.json")).unwrap();
        let runs: Vec<Value> = serde_json::from_str(&text).unwrap();
        let ran: BTreeSet<(String, String)> = runs
            .iter()
            .map(|run| {
                assert!(run["turns"].as_u64().unwrap() > 0, "{run}");
                assert!(run["silent_bug"].is_boolean(), "{run}");
                (
                    run["task"].as_str().unwrap().to_owned(),
                    run["agent"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let expected: BTreeSet<(String, String)> = task_ids()
            .into_iter()
            .flat_map(|task| AGENTS.map(|agent| (task.clone(), agent.to_owned())))
            .collect();
        assert_eq!(ran, expected);
    }

    #[test]
    fn results_more_than_five_points_worse_than_the_baseline_are_refused() {
        assert_eq!(gate(18, 0, 10), Some(0));
        assert_eq!(gate(17, 1, 15), Some(0));
        assert_eq!(gate(16, 0, 10), Some(1));
        assert_eq!(gate(18, 0, 16), Some(1));
        assert_eq!(gate(18, 2, 10), Some(1));
    }
}
