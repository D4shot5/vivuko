use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use vivuko_diag::{Diagnostic, Report, Severity};

use crate::diag_registry;
use crate::guard::{Check, Format};
use crate::rules;

pub(crate) fn finish(root: &Path, title: &str, checks: &[Check], format: Format) -> ExitCode {
    let states = rules::states(root);
    let checks: Vec<Check> = checks
        .iter()
        .map(|check| Check {
            code: check.code,
            label: check.label,
            diagnostics: rules::apply(&states, check.diagnostics.clone()),
        })
        .collect();
    let checks = checks.as_slice();
    let mut report = Report::new();
    let found = checks
        .iter()
        .flat_map(|check| check.diagnostics.iter().cloned());
    report.extend(diag_registry::describe_all(root, found.collect()));
    let written = match format {
        Format::Human => human(title, checks, &report),
        Format::Json => json(&report),
    };
    match (written, report.has_errors()) {
        (Err(_), _) => ExitCode::from(3),
        (Ok(()), true) => ExitCode::FAILURE,
        (Ok(()), false) => ExitCode::SUCCESS,
    }
}

fn json(report: &Report) -> io::Result<()> {
    let text = report.to_json().map_err(io::Error::other)?;
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{text}")
}

fn human(title: &str, checks: &[Check], report: &Report) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{title}")?;
    for check in checks {
        let status = if check.diagnostics.iter().any(Diagnostic::is_error) {
            "FAIL"
        } else {
            "ok  "
        };
        writeln!(stdout, "  {status}  {:<18} {}", check.code, check.label)?;
    }
    for diagnostic in &report.diagnostics {
        write_diagnostic(&mut stdout, diagnostic)?;
    }
    let errors = report.count_errors();
    let warnings = report.diagnostics.len().saturating_sub(errors);
    writeln!(stdout, "guard: {errors} errors, {warnings} warnings")
}

fn write_diagnostic(out: &mut impl Write, diagnostic: &Diagnostic) -> io::Result<()> {
    let level = match diagnostic.severity {
        Severity::Error => "error",
        Severity::Warn => "warn",
    };
    let place = diagnostic
        .location
        .as_ref()
        .map_or_else(String::new, |at| match at.col {
            Some(col) => format!(" {}:{}:{col}", at.file, at.line),
            None => format!(" {}:{}", at.file, at.line),
        });
    writeln!(
        out,
        "\n{level}[{}]{place}: {}",
        diagnostic.code, diagnostic.message
    )?;
    if let Some(summary) = diagnostic.fix.as_ref().and_then(|fix| fix.summary.as_ref()) {
        writeln!(out, "  fix: {summary}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use vivuko_diag::{Diagnostic, Location};

    use super::write_diagnostic;

    #[test]
    fn writes_code_place_message_and_fix() {
        let diagnostic = Diagnostic::error("G3-COMMENT", "Comment in code.")
            .at(Location::new("src/lib.rs", 3, 5))
            .with_fix("delete it");
        let mut out = Vec::new();

        write_diagnostic(&mut out, &diagnostic).unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\nerror[G3-COMMENT] src/lib.rs:3:5: Comment in code.\n  fix: delete it\n"
        );
    }

    #[test]
    fn writes_warning_without_place_or_fix() {
        let mut out = Vec::new();

        write_diagnostic(&mut out, &Diagnostic::warn("G3-DUPLICATE", "similar")).unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\nwarn[G3-DUPLICATE]: similar\n"
        );
    }
}
