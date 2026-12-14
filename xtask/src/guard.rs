use std::path::Path;
use std::process::ExitCode;

use vivuko_diag::{Diagnostic, Report};

use crate::tool::{self, Step};
use crate::{ast_grep, config_comment, output};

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
    fix: "drop or replace the dependency; skips need a DEPENDENCIES.md entry",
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

pub(crate) fn run(root: &Path, mode: Mode, format: Format) -> ExitCode {
    let checks = collect(root, mode);
    let mut report = Report::new();
    for check in &checks {
        report.extend(check.diagnostics.iter().cloned());
    }
    let written = match format {
        Format::Human => output::human(mode, &checks, &report),
        Format::Json => output::json(&report),
    };
    match (written, report.has_errors()) {
        (Err(_), _) => ExitCode::from(3),
        (Ok(()), true) => ExitCode::FAILURE,
        (Ok(()), false) => ExitCode::SUCCESS,
    }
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
        from_step(root, &CLIPPY),
        Check {
            code: "G3",
            label: "ast-grep anti-slop rules",
            diagnostics: ast_grep::scan(root),
        },
    ];
    if mode == Mode::Full {
        checks.push(Check {
            code: "G3-RULE-TEST",
            label: "ast-grep rule fixtures",
            diagnostics: ast_grep::rule_tests(root),
        });
        for step in [&DOC, &DENY, &SHEAR, &NEXTEST, &DOCTEST] {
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
