#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output};

    use tempfile::TempDir;
    use vivuko_diag::Report;

    const RUNS: &str = r#"[{"task":"say-hello","agent":"codex","passed":false,"guard_green":false,"silent_bug":false,"turns":4,"fight_turns":0,"fight_rate":0.0}]"#;

    const SILENT: (&str, &str) = (
        "\"guard_green\":false,\"silent_bug\":false",
        "\"guard_green\":true,\"silent_bug\":true",
    );

    const FILES: [(&str, &str); 10] = [
        (
            "Cargo.toml",
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.1.0\"\n",
        ),
        (
            "crates/vivuko/Cargo.toml",
            "[package]\nname = \"vivuko\"\nversion.workspace = true\nedition = \"2024\"\n",
        ),
        ("crates/vivuko/src/lib.rs", "pub fn hello() {}\n"),
        (
            "crates/vivuko-db/Cargo.toml",
            "[package]\nname = \"vivuko-db\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        ),
        ("crates/vivuko-db/src/lib.rs", "pub fn open() {}\n"),
        (
            "crates/vivuko/skills/vivuko-db/SKILL.md",
            "---\nname: vivuko-db\ndescription: Use when writing a query. Not for routes.\nmetadata:\n  vivuko-version: \"0.1\"\n  skill-version: \"1\"\n---\n\n# Database\n",
        ),
        (
            "CHANGELOG.md",
            "# Changelog\n\n## 0.1.0\n\n- Tools on `/mcp`.\n",
        ),
        ("evals/baseline.json", RUNS),
        ("api/vivuko.txt", "pub mod vivuko\npub fn vivuko::hello()\n"),
        (
            "api/vivuko-db.txt",
            "pub mod vivuko_db\npub fn vivuko_db::open()\n",
        ),
    ];

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        let folder = path.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        let mut file = tempfile::Builder::new().tempfile_in(folder).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.persist(path).unwrap();
    }

    fn workspace(changes: &[(&str, &str, &str)]) -> TempDir {
        let root = TempDir::new().unwrap();
        for (path, text) in FILES {
            let mut text = text.to_owned();
            for (_, from, to) in changes.iter().filter(|(changed, ..)| *changed == path) {
                assert!(text.contains(from), "{path} has no {from:?}");
                text = text.replace(from, to);
            }
            put(root.path(), path, &text);
        }
        root
    }

    fn release(root: &Path, published: &Path, format: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["release", "--check", "--root"])
            .arg(root)
            .arg("--published")
            .arg(published)
            .args(format)
            .output()
            .unwrap()
    }

    fn refused(changes: &[(&str, &str, &str)]) -> Vec<String> {
        let nothing = TempDir::new().unwrap();
        findings(workspace(changes).path(), nothing.path())
    }

    fn findings(root: &Path, published: &Path) -> Vec<String> {
        let output = release(root, published, &["--json"]);
        let report: Report = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(i32::from(report.has_errors())));
        report
            .diagnostics
            .into_iter()
            .map(|finding| finding.location.unwrap().file)
            .collect()
    }

    #[test]
    fn a_release_where_everything_agrees_is_allowed() {
        assert_eq!(refused(&[]), Vec::<String>::new());
    }

    #[test]
    fn a_crate_with_another_version_stops_the_release() {
        assert_eq!(
            refused(&[("crates/vivuko-db/Cargo.toml", "0.1.0", "0.1.1")]),
            ["crates/vivuko-db/Cargo.toml"]
        );
    }

    #[test]
    fn a_public_function_that_nobody_reviewed_stops_the_release() {
        assert_eq!(
            refused(&[(
                "crates/vivuko/src/lib.rs",
                "pub fn hello() {}",
                "pub fn hello() {}\npub fn extra() {}"
            )]),
            ["api/vivuko.txt"]
        );
        assert_eq!(
            refused(&[("crates/vivuko-db/src/lib.rs", "pub fn", "pub(crate) fn")]),
            ["api/vivuko-db.txt"]
        );
    }

    #[test]
    fn a_changelog_without_words_for_this_version_stops_the_release() {
        for (from, to) in [("## 0.1.0", "## 0.0.9"), ("\n- Tools on `/mcp`.\n", "")] {
            assert_eq!(refused(&[("CHANGELOG.md", from, to)]), ["CHANGELOG.md"]);
        }
    }

    #[test]
    fn a_skill_written_for_another_version_stops_the_release() {
        let skill = "crates/vivuko/skills/vivuko-db/SKILL.md";
        assert_eq!(refused(&[(skill, "\"0.1\"", "\"0.0\"")]), [skill]);
    }

    #[test]
    fn a_silent_bug_rate_that_is_missing_or_worse_than_the_last_stops_the_release() {
        let nothing = TempDir::new().unwrap();
        let file = "evals/baseline.json";
        assert_eq!(refused(&[(file, "\"silent_bug\":false,", "")]), [file]);
        assert_eq!(refused(&[(file, RUNS, "[]")]), [file]);

        let worse = workspace(&[(file, SILENT.0, SILENT.1)]);
        assert_eq!(findings(worse.path(), nothing.path()), Vec::<String>::new());
        put(worse.path(), "evals/released.json", RUNS);
        assert_eq!(findings(worse.path(), nothing.path()), [file]);

        let same = workspace(&[]);
        put(same.path(), "evals/released.json", RUNS);
        assert_eq!(findings(same.path(), nothing.path()), Vec::<String>::new());
    }

    #[test]
    fn a_breaking_change_needs_a_version_that_allows_it() {
        let skipped = "semver-checks: skipped, no version is published yet";
        let nothing = TempDir::new().unwrap();
        let first = release(workspace(&[]).path(), nothing.path(), &[]);
        assert_eq!(first.status.code(), Some(0));
        let text = String::from_utf8(first.stdout).unwrap();
        assert!(text.lines().any(|line| line == skipped), "{text}");

        let published = workspace(&[(
            "crates/vivuko/src/lib.rs",
            "pub fn hello() {}",
            "pub fn hello() {}\npub fn old() {}",
        )]);
        let skill = "crates/vivuko/skills/vivuko-db/SKILL.md";
        for (version, line, expected) in [
            ("0.1.1", "\"0.1\"", vec!["crates/vivuko/Cargo.toml"]),
            ("0.2.0", "\"0.2\"", vec![]),
        ] {
            let next = workspace(&[
                ("Cargo.toml", "0.1.0", version),
                ("crates/vivuko-db/Cargo.toml", "0.1.0", version),
                ("CHANGELOG.md", "0.1.0", version),
                (skill, "\"0.1\"", line),
            ]);
            let output = release(next.path(), published.path(), &[]);
            assert!(!String::from_utf8(output.stdout).unwrap().contains(skipped));
            assert_eq!(
                findings(next.path(), published.path()),
                expected,
                "{version}"
            );
        }
    }

    #[test]
    fn every_wrong_part_is_named_in_one_run() {
        let mut files = refused(&[
            ("crates/vivuko-db/Cargo.toml", "0.1.0", "0.2.0"),
            ("api/vivuko.txt", "hello", "goodbye"),
            ("CHANGELOG.md", "0.1.0", "0.0.9"),
            (
                "crates/vivuko/skills/vivuko-db/SKILL.md",
                "\"0.1\"",
                "\"0.0\"",
            ),
        ]);
        files.sort();
        assert_eq!(
            files,
            [
                "CHANGELOG.md",
                "api/vivuko.txt",
                "crates/vivuko-db/Cargo.toml",
                "crates/vivuko/skills/vivuko-db/SKILL.md",
            ]
        );
    }
}
