use std::path::Path;
use std::process::ExitCode;

use vivuko_diag::Diagnostic;

use crate::tool::{self, Step};
use crate::{
    adr, ast_grep, bugs, config_comment, diag_registry, output, rules, skills, tasks, tools,
    unsafety,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Fast,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Human,
    Json,
}

pub(crate) struct Check {
    pub(crate) code: &'static str,
    pub(crate) label: &'static str,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

const FMT: Step = Step {
    code: "G1-FMT",
    label: "rustfmt",
    program: "cargo",
    args: &["fmt", "--all", "--check"],
    env: &[],
    fix: "run cargo fmt --all",
    install: "rustup component add rustfmt",
};

const TYPOS: Step = Step {
    code: "G1-TYPOS",
    label: "typos",
    program: "typos",
    args: &["--format", "brief"],
    env: &[],
    fix: "fix the spelling, or run typos --write-changes",
    install: "cargo install --locked typos-cli",
};

const CLIPPY: Step = Step {
    code: "G2-CLIPPY",
    label: "compile + clippy strict",
    program: "cargo",
    args: &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ],
    env: &[],
    fix: "fix the code the lint points at; never add #[allow]",
    install: "rustup component add clippy",
};

const DOC: Step = Step {
    code: "G1-DOC",
    label: "rustdoc, warnings denied",
    program: "cargo",
    args: &["doc", "--workspace", "--no-deps", "--locked"],
    env: &[("RUSTDOCFLAGS", "-D warnings")],
    fix: "fix the doc comment or the broken intra-doc link",
    install: "rustup component add rust-docs",
};

const DENY: Step = Step {
    code: "G7-DENY",
    label: "cargo deny: advisories, bans, build scripts, licenses, sources",
    program: "cargo",
    args: &["deny", "--locked", "check"],
    env: &[],
    fix: "drop or replace the dependency; skips need a line in docs/development/dependencies.md",
    install: "cargo install --locked cargo-deny",
};

const SHEAR: Step = Step {
    code: "G7-SHEAR",
    label: "cargo shear: unused dependencies",
    program: "cargo",
    args: &["shear"],
    env: &[],
    fix: "remove the unused dependency from Cargo.toml",
    install: "cargo install --locked cargo-shear",
};

const NEXTEST: Step = Step {
    code: "G8-TEST",
    label: "tests (nextest)",
    program: "cargo",
    args: &[
        "nextest",
        "run",
        "--workspace",
        "--locked",
        "--no-tests",
        "pass",
    ],
    env: &[],
    fix: "make the failing test pass by fixing the code, not the test",
    install: "cargo install --locked cargo-nextest",
};

const DOCTEST: Step = Step {
    code: "G8-DOCTEST",
    label: "doctests",
    program: "cargo",
    args: &["test", "--doc", "--workspace", "--locked"],
    env: &[],
    fix: "make the doc example compile and pass",
    install: "rustup component add rust-std",
};

const VET: Step = Step {
    code: "G7-VET",
    label: "cargo vet: every dependency audited, imported or exempted",
    program: "cargo",
    args: &["vet", "--locked"],
    env: &[],
    fix: "audit the new version (cargo vet certify) or import an audit; a new exemption is the owner's decision, for one crate at one version",
    install: "cargo install --locked cargo-vet",
};

pub(crate) fn run(root: &Path, mode: Mode, format: Format) -> ExitCode {
    let title = match mode {
        Mode::Fast => "cargo xtask guard --fast",
        Mode::Full => "cargo xtask guard --full",
    };
    output::finish(root, title, &collect(root, mode), format)
}

fn collect(root: &Path, mode: Mode) -> Vec<Check> {
    let mut checks = vec![
        from_step(root, &FMT),
        from_step(root, &TYPOS),
        Check {
            code: "G1-CONFIG-COMMENT",
            label: "no comments in TOML / YAML / JSON",
            diagnostics: config_comment::scan(root),
        },
        Check {
            code: "G1-DIAG-ENTRY",
            label: "diag registry: entries and wording",
            diagnostics: diag_registry::check(root),
        },
        Check {
            code: "G1-RULE-ENTRY",
            label: "rules.toml vs registry and rule files",
            diagnostics: rules::check(root),
        },
        Check {
            code: "G1-SKILL-LINT",
            label: ".agents/skills: frontmatter, codes, paths; .claude/skills links",
            diagnostics: skills::check(root),
        },
        Check {
            code: "G1-BUG-ENTRY",
            label: "docs/bugs/*.toml (vivuko.bug/1)",
            diagnostics: bugs::check(root),
        },
        Check {
            code: "G1-ADR-ENTRY",
            label: "docs/decisions ADR format",
            diagnostics: adr::check(root),
        },
        Check {
            code: "G1-TASK-ENTRY",
            label: "tasks/ (vivuko.task/1) and accept files",
            diagnostics: tasks::check(root),
        },
        from_step(root, &CLIPPY),
        Check {
            code: "G3",
            label: "ast-grep anti-slop rules",
            diagnostics: ast_grep::scan(root),
        },
    ];
    if mode == Mode::Full {
        checks.insert(
            0,
            Check {
                code: "G0-TOOL-PIN",
                label: "installed tools match .vivuko/guard/tools.toml",
                diagnostics: tools::check(root),
            },
        );
        checks.push(Check {
            code: "G3-RULE-TEST",
            label: "ast-grep rule fixtures",
            diagnostics: ast_grep::rule_tests(root),
        });
        for step in [&DOC, &DENY, &VET, &SHEAR] {
            checks.push(from_step(root, step));
        }
        checks.push(Check {
            code: "G7-UNSAFE",
            label: "unsafe in dependencies vs supply-chain/unsafe.json (Q27)",
            diagnostics: unsafety::check(root),
        });
        for step in [&NEXTEST, &DOCTEST] {
            checks.push(from_step(root, step));
        }
    }
    checks
}

fn from_step(root: &Path, step: &Step) -> Check {
    Check {
        code: step.code,
        label: step.label,
        diagnostics: tool::check(root, step),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    fn clippy_conf_dir(cargo_config: &str) -> Option<String> {
        let config: toml::Table = toml::from_str(cargo_config).ok()?;
        let entry = config.get("env")?.get("CLIPPY_CONF_DIR")?;
        if entry.get("relative")?.as_bool()? {
            entry.get("value")?.as_str().map(str::to_owned)
        } else {
            None
        }
    }

    #[test]
    fn clippy_finds_its_config_through_a_relative_cargo_env_entry() {
        let cargo_config = std::fs::read_to_string(root().join(".cargo/config.toml")).unwrap();
        let dir = clippy_conf_dir(&cargo_config)
            .expect(".cargo/config.toml needs [env] CLIPPY_CONF_DIR = { value = \"<dir>\", relative = true }, or Clippy silently runs without its config");

        assert!(
            root().join(&dir).join("clippy.toml").is_file(),
            "CLIPPY_CONF_DIR = {dir:?} holds no clippy.toml"
        );
    }

    #[test]
    fn a_clippy_conf_dir_that_is_missing_or_not_marked_relative_is_rejected() {
        assert_eq!(
            clippy_conf_dir("[env]\nCLIPPY_CONF_DIR = { value = \".config\", relative = true }\n"),
            Some(".config".to_owned())
        );
        assert_eq!(
            clippy_conf_dir("[env]\nCLIPPY_CONF_DIR = \".config\"\n"),
            None
        );
        assert_eq!(
            clippy_conf_dir("[env]\nCLIPPY_CONF_DIR = { value = \".config\" }\n"),
            None
        );
        assert_eq!(
            clippy_conf_dir("[env]\nCLIPPY_CONF_DIR = { value = \".config\", relative = false }\n"),
            None
        );
        assert_eq!(clippy_conf_dir("[alias]\nxtask = \"run\"\n"), None);
    }
}
