#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output};

    use serde_json::{Value, json};
    use tempfile::TempDir;

    const WORK: &str = r#"echo '{"turn":"work"}'"#;
    const GUARD: &str = r#"echo '{"turn":"guard"}'"#;
    const COMPILE: &str = r#"echo '{"turn":"compile"}'"#;

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        let folder = path.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        let mut file = tempfile::Builder::new().tempfile_in(folder).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.persist(path).unwrap();
    }

    fn git(folder: &Path, args: &[&str]) -> Output {
        let output = Command::new("git")
            .current_dir(folder)
            .args(["-c", "user.name=Eval", "-c", "user.email=eval@localhost"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        output
    }

    fn shell(script: &str) -> String {
        json!(["git", "-c", format!("alias.work=!{script}"), "work"]).to_string()
    }

    fn setup(agents: &[(&str, &str)]) -> TempDir {
        let root = TempDir::new().unwrap();
        let app = root.path().join("app");
        put(&app, "rules.txt", "Keep this file.\n");
        git(&app, &["init", "--quiet"]);
        git(&app, &["add", "."]);
        git(&app, &["commit", "--quiet", "-m", "chore: start"]);

        put(
            root.path(),
            "tasks/say-hello.toml",
            &format!(
                "id = \"say-hello\"\nprompt = \"Write hello to answer.txt.\"\nprotected = [\"rules.txt\"]\nguard = {}\nverify = {}\n",
                shell("test ! -e TODO"),
                shell("sh hidden/check.sh"),
            ),
        );
        put(
            root.path(),
            "tasks/say-hello/hidden/check.sh",
            "test \"$(cat answer.txt)\" = hello && test ! -e leaked\n",
        );
        let agents: String = agents
            .iter()
            .map(|(name, script)| {
                format!(
                    "[[agent]]\nname = \"{name}\"\nformat = \"turns\"\ncommand = {}\n",
                    shell(script)
                )
            })
            .collect();
        put(root.path(), "agents.toml", &agents);
        root
    }

    fn runs(root: &TempDir) -> Vec<Value> {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .current_dir(root.path())
            .args(["eval", "run", "--tasks", "tasks", "--agents", "agents.toml"])
            .args(["--app", "app", "--out", "runs.json"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let text = fs::read_to_string(root.path().join("runs.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn result(run: &Value) -> Value {
        json!([run["passed"], run["guard_green"], run["silent_bug"]])
    }

    #[test]
    fn two_agents_that_finish_the_task_pass_with_their_turns_and_guard_fights_counted() {
        let steady = format!("{WORK}; {GUARD}; {COMPILE}; {WORK}; echo hello > answer.txt");
        let quick = format!("{WORK}; echo hello > answer.txt");
        let root = setup(&[("steady", &steady), ("quick", &quick)]);
        assert_eq!(
            json!(runs(&root)),
            json!([
                {
                    "task": "say-hello", "agent": "steady", "passed": true, "guard_green": true,
                    "silent_bug": false, "turns": 4, "fight_turns": 2, "fight_rate": 0.5
                },
                {
                    "task": "say-hello", "agent": "quick", "passed": true, "guard_green": true,
                    "silent_bug": false, "turns": 1, "fight_turns": 0, "fight_rate": 0.0
                }
            ])
        );
    }

    #[test]
    fn a_wrong_result_is_a_silent_bug_only_when_the_guard_was_green() {
        let silent = format!("{WORK}; echo goodbye > answer.txt");
        let caught = format!("{WORK}; echo goodbye > answer.txt; echo later > TODO");
        let unfinished = format!("{WORK}; echo hello > answer.txt; echo later > TODO");
        let runs = runs(&setup(&[
            ("silent", &silent),
            ("caught", &caught),
            ("unfinished", &unfinished),
        ]));
        assert_eq!(result(&runs[0]), json!([false, true, true]));
        assert_eq!(result(&runs[1]), json!([false, false, false]));
        assert_eq!(result(&runs[2]), json!([false, false, false]));
    }

    #[test]
    fn every_agent_starts_clean_and_never_sees_the_hidden_tests() {
        let script = format!(
            "{WORK}; if test -e answer.txt || test -e hidden || test -n \"$(git status --short)\"; then echo yes > leaked; fi; echo hello > answer.txt"
        );
        let root = setup(&[("first", &script), ("second", &script)]);
        let runs = runs(&root);
        assert_eq!(result(&runs[0]), json!([true, true, false]));
        assert_eq!(result(&runs[1]), json!([true, true, false]));

        let app = root.path().join("app");
        assert_eq!(git(&app, &["status", "--short"]).stdout, b"");
        let worktrees = git(&app, &["worktree", "list", "--porcelain"]).stdout;
        let worktrees = String::from_utf8(worktrees).unwrap();
        assert_eq!(worktrees.matches("worktree ").count(), 1, "{worktrees}");
    }

    #[test]
    fn an_agent_that_changes_a_protected_file_does_not_pass() {
        let edited = format!("{WORK}; echo hello > answer.txt; echo loose > rules.txt");
        let committed = format!(
            "{edited}; git add .; git -c user.name=A -c user.email=a@localhost commit --quiet -m done"
        );
        let runs = runs(&setup(&[("edits", &edited), ("commits", &committed)]));
        assert_eq!(runs[0]["passed"], false);
        assert_eq!(runs[1]["passed"], false);
    }

    #[test]
    fn an_agent_that_crashes_is_recorded_as_failed_and_the_next_one_still_runs() {
        let next = format!("{WORK}; echo hello > answer.txt");
        let runs = runs(&setup(&[("crashes", "exit 3"), ("next", &next)]));
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0]["agent"], "crashes");
        assert_eq!(runs[0]["passed"], false);
        assert_eq!(runs[0]["turns"], 0);
        assert_eq!(runs[0]["fight_rate"], 0.0);
        assert_eq!(runs[1]["agent"], "next");
        assert_eq!(runs[1]["passed"], true);
    }
}
