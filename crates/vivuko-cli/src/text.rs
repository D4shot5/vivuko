use vivuko_diag::{Diagnostic, Edit, Report, Severity};

pub(crate) fn report(report: &Report) -> String {
    let errors = report.count_errors();
    let warnings = report.diagnostics.len().saturating_sub(errors);
    let mut parts: Vec<String> = report.diagnostics.iter().map(diagnostic).collect();
    parts.push(format!("{errors} errors, {warnings} warnings"));
    parts.join("\n\n")
}

pub(crate) fn diagnostic(diagnostic: &Diagnostic) -> String {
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
    let mut lines = vec![format!(
        "{level}[{}]{place}: {}",
        diagnostic.code, diagnostic.message
    )];
    lines.extend(
        diagnostic
            .chain
            .iter()
            .skip(1)
            .map(|link| match &link.code {
                Some(code) => format!("  caused by: {code}: {}", link.message),
                None => format!("  caused by: {}", link.message),
            }),
    );
    if let Some(fix) = &diagnostic.fix {
        lines.extend(
            fix.summary
                .iter()
                .map(|summary| format!("  fix: {summary}")),
        );
        lines.extend(fix.edits.iter().map(edit));
    }
    lines.join("\n")
}

fn edit(edit: &Edit) -> String {
    let file = edit
        .file
        .as_ref()
        .map_or_else(String::new, |file| format!("{file}:"));
    format!(
        "  fix: {file}{}:{}: replace `{}` with `{}`",
        edit.line, edit.col, edit.replace, edit.with
    )
}

#[cfg(test)]
mod tests {
    use vivuko_diag::{Confidence, Diagnostic, Edit, Error, Fix, Location, Report};

    use super::{diagnostic, report};

    #[test]
    fn a_finding_shows_its_place_its_message_and_every_way_to_fix_it() {
        let edits = Fix::edits(Confidence::High, vec![Edit::new(9, 19, "String", "Uuid")]);
        let mut found = Report::new();
        found.push(
            Diagnostic::error("S0107", "`id` is `String` here")
                .at(Location::new("src/a.rs", 9, 15))
                .with_fix(edits),
        );
        found.push(
            Diagnostic::warn("S0510", "bun is not installed")
                .at(Location::line("src/b.rs", 2))
                .with_fix("install bun"),
        );

        assert_eq!(
            report(&found),
            "error[S0107] src/a.rs:9:15: `id` is `String` here\n  fix: 9:19: replace `String` with `Uuid`\n\nwarn[S0510] src/b.rs:2: bun is not installed\n  fix: install bun\n\n1 errors, 1 warnings"
        );
    }

    #[test]
    fn a_failure_shows_what_caused_it() {
        let error = Error::new("R1001", "GET /posts/42 exceeded 10s")
            .with_source(Error::new("R2101", "pool 10/10 busy").with_source("refused by 10.0.0.5"));

        assert_eq!(
            diagnostic(&error.to_diagnostic()),
            "error[R1001]: GET /posts/42 exceeded 10s\n  caused by: R2101: pool 10/10 busy\n  caused by: refused by 10.0.0.5"
        );
    }
}
