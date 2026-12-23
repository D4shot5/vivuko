#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use vivuko_diag::{Diagnostic, Fix, Kind, emit, entry, not_found, registry};

    #[test]
    fn every_code_says_how_to_fix_it_what_not_to_do_and_how_to_verify() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("codes");
        let on_disk: BTreeSet<String> = fs::read_dir(folder)
            .unwrap()
            .map(|file| file.unwrap().path())
            .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
            .collect();
        let known: BTreeSet<String> = registry().iter().map(|entry| entry.code.clone()).collect();
        assert_eq!(known, on_disk);

        let incomplete: Vec<&str> = registry()
            .iter()
            .filter(|entry| {
                let fixable = entry.fix.is_some() || !entry.causes.is_empty();
                !fixable || entry.forbidden_fixes.is_empty() || entry.verify.is_none()
            })
            .map(|entry| entry.code.as_str())
            .collect();
        assert_eq!(incomplete, Vec::<&str>::new());
    }

    #[test]
    fn a_diagnostic_gets_the_words_of_the_registry() -> vivuko_diag::Result<()> {
        let found = emit(
            Diagnostic::error("G3-WORKAROUND", "#[rustfmt::skip] hides `page`")
                .with_evidence("attribute", "#[rustfmt::skip]"),
        )?;
        let rule = entry("G3-WORKAROUND").unwrap();
        assert_eq!(found.kind, Some(Kind::Cause));
        assert_eq!(
            found.title.as_deref(),
            Some("Attribute that hides code from tools")
        );
        assert_eq!(found.fix.unwrap().summary, rule.fix);
        assert_eq!(
            found.forbidden_fixes,
            ["gate the item behind a cfg feature that is never enabled"]
        );
        assert_eq!(found.verify, rule.verify);
        assert_eq!(found.evidence["attribute"], "#[rustfmt::skip]");
        Ok(())
    }

    #[test]
    fn an_exact_fix_is_kept_over_the_general_one() -> vivuko_diag::Result<()> {
        let found = emit(
            Diagnostic::error("G3-WORKAROUND", "#[rustfmt::skip] hides `page`")
                .with_evidence("attribute", "#[rustfmt::skip]")
                .with_fix(Fix::manual("delete line 4")),
        )?;
        assert_eq!(found.fix.unwrap().summary.as_deref(), Some("delete line 4"));
        Ok(())
    }

    #[test]
    fn a_code_that_is_not_in_the_registry_is_refused() {
        let refused =
            emit(Diagnostic::error("S9999", "`page` is wrong").with_evidence("item", "page"))
                .unwrap_err();
        assert_eq!(refused.code(), "G1-DIAG-ENTRY");
        assert!(refused.message().contains("S9999"));
    }

    #[test]
    fn a_diagnostic_without_evidence_is_refused() {
        let refused = emit(Diagnostic::error(
            "G3-WORKAROUND",
            "#[rustfmt::skip] hides `page`",
        ))
        .unwrap_err();
        assert_eq!(refused.code(), "G1-DIAG-MESSAGE");
        assert!(refused.message().contains("G3-WORKAROUND"));
    }

    #[test]
    fn an_error_of_the_running_app_is_as_complete_as_a_finding() -> vivuko_diag::Result<()> {
        let found = emit(not_found().to_diagnostic())?;
        assert_eq!(found.code, "R1401");
        assert_eq!(found.kind, Some(Kind::Symptom));
        assert_eq!(found.evidence["status"], 404);
        assert_eq!(
            found.forbidden_fixes,
            [
                "return 200 with an empty or default value instead of not_found()",
                "redirect every 404 to the home page",
            ]
        );
        assert_eq!(
            found.fix.unwrap().example.as_deref(),
            Some("vivuko explain R1401")
        );
        assert_eq!(
            found.verify.as_deref(),
            Some("repeat the request: it answers 200 with the expected resource")
        );
        Ok(())
    }
}
