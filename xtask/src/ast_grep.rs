use std::path::Path;

use serde::Deserialize;
use vivuko_diag::{Diagnostic, Location, Severity};

use crate::tool::{self, Run};

const PROGRAM: &str = "ast-grep";
const INSTALL: &str = "cargo install --locked ast-grep";

#[derive(Deserialize)]
struct Match {
    file: String,
    range: Range,
    #[serde(rename = "ruleId")]
    rule_id: String,
    severity: String,
    message: String,
}

#[derive(Deserialize)]
struct Range {
    start: Position,
}

#[derive(Deserialize)]
struct Position {
    line: usize,
    column: usize,
}

pub(crate) fn scan(root: &Path) -> Vec<Diagnostic> {
    match tool::run(root, PROGRAM, &["scan", "--json=stream"], &[]) {
        Run::Done(output) => parse_stream(&output.text),
        Run::Missing => vec![tool::missing("G3-AST-GREP", PROGRAM, INSTALL)],
        Run::Failed(reason) => vec![Diagnostic::error(
            "G3-AST-GREP",
            format!("could not start {PROGRAM}: {reason}"),
        )],
    }
}

pub(crate) fn rule_tests(root: &Path) -> Vec<Diagnostic> {
    tool::check(
        root,
        &tool::Step {
            code: "G3-RULE-TEST",
            label: "ast-grep rule tests",
            program: PROGRAM,
            args: &["test", "--skip-snapshot-tests"],
            env: &[],
            fix: "make every rule flag its invalid cases and pass its valid cases",
            install: INSTALL,
        },
    )
}

fn parse_stream(text: &str) -> Vec<Diagnostic> {
    text.lines()
        .filter(|line| line.trim_start().starts_with('{'))
        .map(|line| match serde_json::from_str::<Match>(line) {
            Ok(found) => to_diagnostic(found),
            Err(error) => Diagnostic::error(
                "G3-AST-GREP",
                format!("unreadable ast-grep output ({error}): {line}"),
            ),
        })
        .collect()
}

fn to_diagnostic(found: Match) -> Diagnostic {
    let severity = if found.severity == "error" {
        Severity::Error
    } else {
        Severity::Warn
    };
    let location = Location::new(
        found.file.replace('\\', "/"),
        found.range.start.line.saturating_add(1),
        found.range.start.column.saturating_add(1),
    );
    let diagnostic = match severity {
        Severity::Error => Diagnostic::error(found.rule_id, found.message),
        Severity::Warn => Diagnostic::warn(found.rule_id, found.message),
    };
    diagnostic.at(location)
}

#[cfg(test)]
mod tests {
    use vivuko_diag::Severity;

    use super::parse_stream;

    #[test]
    fn maps_stream_lines_to_one_based_spans() {
        let line = r#"{"text":"// x","range":{"byteOffset":{"start":0,"end":4},"start":{"line":2,"column":4},"end":{"line":2,"column":8}},"file":"src\\lib.rs","ruleId":"G3-COMMENT","severity":"error","message":"Comment in code."}"#;

        let diagnostics = parse_stream(line);

        assert_eq!(diagnostics.len(), 1);
        let found = &diagnostics[0];
        assert_eq!(found.code, "G3-COMMENT");
        assert_eq!(found.severity, Severity::Error);
        let location = found.location.clone().unwrap();
        assert_eq!(
            (location.file.as_str(), location.line, location.col),
            ("src/lib.rs", 3, Some(5))
        );
    }

    #[test]
    fn reports_hint_and_warning_matches_as_warnings() {
        let line = r#"{"range":{"start":{"line":0,"column":0}},"file":"a.rs","ruleId":"G3-TEST-NAME","severity":"warning","message":"vague"}"#;

        assert_eq!(parse_stream(line)[0].severity, Severity::Warn);
    }

    #[test]
    fn clean_scan_gives_no_diagnostics() {
        assert_eq!(parse_stream(""), Vec::new());
    }
}
