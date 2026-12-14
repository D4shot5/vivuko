use std::io::{self, Write};

use vivuko_diag::{Diagnostic, Report, Severity};

use crate::guard::{Check, Mode};

pub(crate) fn json(report: &Report) -> io::Result<()> {
    let text = report.to_json().map_err(io::Error::other)?;
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{text}")
}

pub(crate) fn human(mode: Mode, checks: &[Check], report: &Report) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    let title = match mode {
        Mode::Fast => "--fast",
        Mode::Full => "--full",
    };
    writeln!(stdout, "cargo xtask guard {title}")?;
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
    let place = diagnostic.span.as_ref().map_or_else(String::new, |span| {
        format!(" {}:{}:{}", span.path, span.line, span.column)
    });
    writeln!(
        out,
        "\n{level}[{}]{place}: {}",
        diagnostic.code, diagnostic.message
    )?;
    if let Some(fix) = &diagnostic.fix {
        writeln!(out, "  fix: {fix}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use vivuko_diag::{Diagnostic, Span};

    use super::write_diagnostic;

    #[test]
    fn writes_code_place_message_and_fix() {
        let diagnostic = Diagnostic::error("G3-COMMENT", "Comment in code.")
            .at(Span::new("src/lib.rs", 3, 5))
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
