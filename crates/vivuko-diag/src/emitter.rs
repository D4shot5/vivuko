use std::sync::LazyLock;

use crate::{Confidence, Diagnostic, Entry, Error, Fix, Result, codes};

const EMBEDDED: &str = include_str!("../registry.json");

static REGISTRY: LazyLock<Parsed> = LazyLock::new(|| parse(EMBEDDED));

type Parsed = std::result::Result<Vec<Entry>, String>;

fn parse(json: &str) -> Parsed {
    serde_json::from_str(json).map_err(|error| error.to_string())
}

/// Every registry entry, sorted by code: the entries of `codes/*.toml` as built into this crate from `registry.json`.
///
/// Empty only when the built-in file does not parse; [`emit`] then refuses every code and names the parse error.
///
/// ```
/// let codes: Vec<&str> = vivuko_diag::registry().iter().map(|entry| entry.code.as_str()).collect();
/// assert!(codes.contains(&"R1401"));
/// assert!(codes.is_sorted());
/// ```
#[must_use]
pub fn registry() -> &'static [Entry] {
    REGISTRY.as_deref().unwrap_or_default()
}

/// The registry entry of `code`, or `None` when the registry has no such code.
///
/// ```
/// use vivuko_diag::{Kind, entry};
///
/// assert_eq!(entry("R1401").map(|found| found.kind), Some(Kind::Symptom));
/// assert!(entry("R1410").is_none());
/// ```
#[must_use]
pub fn entry(code: &str) -> Option<&'static Entry> {
    registry().iter().find(|entry| entry.code == code)
}

/// Completes a diagnostic from the registry entry of its code, so it can be printed or sent.
///
/// `kind` and `title` are the entry's. `fix`, `forbidden_fixes`, `verify` and `skill` are filled only where the
/// diagnostic has none of its own. An entry that lists causes instead of one fix gives a low-confidence fix that
/// names the cause ids and points at `vivuko explain <code>`.
///
/// # Errors
///
/// `G1-DIAG-ENTRY` when the code has no registry entry; `G1-DIAG-MESSAGE` when the message is blank or the
/// diagnostic has no evidence.
///
/// ```
/// use vivuko_diag::{Diagnostic, emit};
///
/// let finding = Diagnostic::error("G1-FMT", "src/lib.rs differs from rustfmt output");
/// let found = emit(finding.clone().with_evidence("file", "src/lib.rs")).unwrap();
/// assert_eq!(found.title.as_deref(), Some("Rust code is not rustfmt-formatted"));
/// assert_eq!(found.verify.as_deref(), Some("cargo fmt --all --check"));
/// assert_eq!(found.forbidden_fixes, ["#[rustfmt::skip] on the item"]);
///
/// assert_eq!(emit(finding).unwrap_err().code(), "G1-DIAG-MESSAGE");
/// ```
pub fn emit(diagnostic: Diagnostic) -> Result<Diagnostic> {
    let Some(entry) = entry(&diagnostic.code) else {
        return Err(no_entry(&diagnostic.code, &REGISTRY));
    };
    if diagnostic.message.trim().is_empty() {
        return Err(Error::new(
            codes::DIAG_MESSAGE,
            format!(
                "{} diagnostic has a blank message; expected what was found and where",
                diagnostic.code
            ),
        ));
    }
    if diagnostic.evidence.is_empty() {
        return Err(Error::new(
            codes::DIAG_MESSAGE,
            format!(
                "{} diagnostic has no evidence for its message: {}",
                diagnostic.code, diagnostic.message
            ),
        ));
    }
    let mut complete = entry.describe(diagnostic);
    if complete.fix.is_none() {
        complete.fix = fix_by_cause(entry);
    }
    Ok(complete)
}

fn no_entry(code: &str, registry: &Parsed) -> Error {
    let message = match registry {
        Ok(_) => format!("`{code}` has no entry in the diag registry"),
        Err(reason) => format!(
            "`{code}` has no entry: the registry.json built into vivuko-diag does not parse ({reason})"
        ),
    };
    Error::new(codes::DIAG_ENTRY, message)
}

fn fix_by_cause(entry: &Entry) -> Option<Fix> {
    let ids: Vec<&str> = entry.causes.iter().map(|cause| cause.id.as_str()).collect();
    if ids.is_empty() {
        return None;
    }
    let mut fix = Fix::manual(format!(
        "confirm one cause, then apply its fix: {}",
        ids.join(", ")
    ));
    fix.confidence = Confidence::Low;
    fix.example = Some(format!("vivuko explain {}", entry.code));
    Some(fix)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{EMBEDDED, emit, no_entry, parse, registry};
    use crate::{Confidence, Diagnostic, Family, Fix, FixKind, Kind, codes, not_found};

    const SCHEMA: &str = include_str!("../../../schemas/diag.v1.json");

    fn blanks(at: &str, value: &Value) -> Vec<String> {
        let inside = match value {
            Value::String(text) if text.trim().is_empty() => return vec![format!("{at} is blank")],
            Value::Array(items) if items.is_empty() => return vec![format!("{at} is empty")],
            Value::Object(fields) if fields.is_empty() => return vec![format!("{at} is empty")],
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), item))
                .collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(name, field)| (name.clone(), field))
                .collect(),
            _ => Vec::new(),
        };
        inside
            .into_iter()
            .flat_map(|(name, item)| blanks(&format!("{at}/{name}"), item))
            .collect()
    }

    fn against_shape(at: &str, value: &Value, shape: &Value) -> Vec<String> {
        let required = shape["required"].as_array().unwrap();
        let allowed = shape["properties"].as_object().unwrap();
        let fields = value.as_object().unwrap();
        let missing = required
            .iter()
            .map(|name| name.as_str().unwrap())
            .filter(|name| !fields.contains_key(*name))
            .map(|name| format!("{at}/{name} is missing"));
        let unknown = fields
            .keys()
            .filter(|name| !allowed.contains_key(*name))
            .map(|name| format!("{at}/{name} is not in the schema"));
        missing.chain(unknown).collect()
    }

    fn schema_problems(mut diagnostic: Value) -> Vec<String> {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let shapes = &schema["$defs"];
        let mut problems = blanks("", &diagnostic);
        let id = diagnostic.as_object_mut().unwrap().remove("schema");
        if id.as_ref() != Some(&shapes["standalone"]["properties"]["schema"]["const"]) {
            problems.push("/schema is not the id of the format".to_owned());
        }
        problems.extend(against_shape("", &diagnostic, &shapes["diagnostic"]));
        if let Some(fix) = diagnostic.get("fix") {
            problems.extend(against_shape("/fix", fix, &shapes["fix"]));
            if fix.get("summary").is_none() && fix.get("edits").is_none() {
                problems.push("/fix has neither summary nor edits".to_owned());
            }
        }
        if diagnostic["code"].as_str().and_then(Family::of).is_none() {
            problems.push("/code fits no family".to_owned());
        }
        problems
    }

    #[test]
    fn every_code_is_emitted_in_the_shape_the_schema_requires() {
        for entry in registry() {
            let finding = Diagnostic::error(entry.code.as_str(), "src/lib.rs:4 holds `page`")
                .with_evidence("item", "page");

            let json = emit(finding).unwrap().to_json().unwrap();

            let problems = schema_problems(serde_json::from_str(&json).unwrap());
            assert_eq!(problems, Vec::<String>::new(), "{}", entry.code);
            assert_eq!(entry.lint(&known()), Vec::new(), "{}", entry.code);
        }
    }

    fn known() -> std::collections::BTreeSet<String> {
        registry().iter().map(|entry| entry.code.clone()).collect()
    }

    #[test]
    fn the_schema_check_names_each_broken_field() {
        let broken = json!({
            "schema": "vivuko.diag/2",
            "code": "E0308",
            "kind": "cause",
            "message": " ",
            "evidence": {},
            "fix": { "kind": "manual", "hint": "x" },
            "forbidden_fixes": ["retry", ""]
        });

        let mut problems = schema_problems(broken);
        problems.sort();

        assert_eq!(
            problems,
            [
                "/code fits no family",
                "/evidence is empty",
                "/fix has neither summary nor edits",
                "/fix/confidence is missing",
                "/fix/hint is not in the schema",
                "/forbidden_fixes/1 is blank",
                "/message is blank",
                "/schema is not the id of the format",
                "/title is missing",
            ]
        );
    }

    #[test]
    fn a_blank_message_is_refused() {
        for blank in ["", " \n\t"] {
            let refused =
                emit(Diagnostic::error("G1-FMT", blank).with_evidence("file", "a.rs")).unwrap_err();

            assert_eq!(
                refused.to_string(),
                "G1-DIAG-MESSAGE: G1-FMT diagnostic has a blank message; expected what was found and where"
            );
        }
    }

    #[test]
    fn the_registry_built_into_the_crate_parses_sorted_by_code() {
        let entries = parse(EMBEDDED).unwrap();

        assert_ne!(entries, Vec::new());
        assert!(entries.is_sorted_by(|left, right| left.code < right.code));
        assert_eq!(registry(), entries);
    }

    #[test]
    fn a_registry_that_does_not_parse_is_named_when_a_code_is_refused() {
        let broken = parse(r#"[{"code":"R1401"}]"#);

        let refused = no_entry("R1401", &broken);

        assert_eq!(broken.as_deref().unwrap_or_default(), []);
        assert_eq!(refused.code(), codes::DIAG_ENTRY);
        assert!(
            refused.message().starts_with(
                "`R1401` has no entry: the registry.json built into vivuko-diag does not parse (missing field `title`"
            ),
            "{refused}"
        );
    }

    #[test]
    fn an_unknown_code_is_refused_by_name_when_the_registry_parses() {
        let refused = no_entry("S9999", &parse(EMBEDDED));

        assert_eq!(
            refused.to_string(),
            "G1-DIAG-ENTRY: `S9999` has no entry in the diag registry"
        );
    }

    #[test]
    fn a_diagnostic_without_evidence_is_refused_with_its_message() {
        let refused = emit(Diagnostic::error(
            "G1-FMT",
            "src/lib.rs differs from rustfmt output",
        ))
        .unwrap_err();

        assert_eq!(
            refused.to_string(),
            "G1-DIAG-MESSAGE: G1-FMT diagnostic has no evidence for its message: src/lib.rs differs from rustfmt output"
        );
    }

    #[test]
    fn a_code_with_causes_and_no_single_fix_points_at_its_causes() {
        let found = emit(not_found().to_diagnostic()).unwrap();

        let fix = found.fix.unwrap();

        assert_eq!(
            (fix.kind, fix.confidence),
            (FixKind::Manual, Confidence::Low)
        );
        assert_eq!(
            fix.summary.as_deref(),
            Some("confirm one cause, then apply its fix: row-gone, id-from-wrong-source")
        );
        assert_eq!(fix.example.as_deref(), Some("vivuko explain R1401"));
    }

    #[test]
    fn what_the_caller_set_is_kept_except_kind_and_title() {
        let mut own = Diagnostic::error("G1-FMT", "src/lib.rs differs from rustfmt output")
            .with_evidence("file", "src/lib.rs")
            .with_fix(Fix::command("cargo fmt -p vivuko-diag"));
        own.forbidden_fixes = vec!["#![rustfmt::skip] at the top of src/lib.rs".to_owned()];
        own.verify = Some("cargo fmt -p vivuko-diag --check".to_owned());
        own.skill = Some("fw-fix-bug".to_owned());
        own.kind = Some(Kind::Symptom);
        own.title = Some("Formatting".to_owned());

        let found = emit(own.clone()).unwrap();

        assert_eq!(
            (&found.fix, &found.forbidden_fixes),
            (&own.fix, &own.forbidden_fixes)
        );
        assert_eq!((&found.verify, &found.skill), (&own.verify, &own.skill));
        assert_eq!(found.evidence, own.evidence);
        assert_eq!(found.kind, Some(Kind::Cause));
        assert_eq!(
            found.title.as_deref(),
            Some("Rust code is not rustfmt-formatted")
        );
    }

    #[test]
    fn an_emitted_runtime_error_serializes_in_the_section_15_shape() {
        let found = emit(not_found().to_diagnostic()).unwrap();

        let json: Value = serde_json::from_str(&found.to_json().unwrap()).unwrap();

        assert_eq!(
            json,
            json!({
                "schema": "vivuko.diag/1",
                "code": "R1401",
                "kind": "symptom",
                "severity": "error",
                "title": "Resource not found",
                "message": "the requested resource does not exist",
                "evidence": { "status": 404 },
                "fix": {
                    "kind": "manual",
                    "confidence": "low",
                    "summary": "confirm one cause, then apply its fix: row-gone, id-from-wrong-source",
                    "example": "vivuko explain R1401"
                },
                "forbidden_fixes": [
                    "return 200 with an empty or default value instead of not_found()",
                    "redirect every 404 to the home page"
                ],
                "verify": "repeat the request: it answers 200 with the expected resource"
            })
        );
    }
}
