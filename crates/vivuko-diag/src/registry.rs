use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Diagnostic, Fix, Severity, codes};

/// Phrases that name no item and no observed value; `G1-DIAG-MESSAGE` rejects them.
///
/// ```
/// assert!(vivuko_diag::VAGUE_PHRASES.contains(&"something went wrong"));
/// ```
pub const VAGUE_PHRASES: [&str; 6] = [
    "something went wrong",
    "unexpected error",
    "an error occurred",
    "an error has occurred",
    "unknown error",
    "oops",
];

const AUXILIARIES: [&str; 7] = ["has", "have", "had", "was", "were", "is", "been"];
const VAGUE_SUBJECTS: [&str; 10] = [
    "it",
    "this",
    "that",
    "something",
    "operation",
    "action",
    "request",
    "call",
    "process",
    "task",
];

/// Which family a code belongs to: the first part of every code, fixed for the life of the code.
///
/// ```
/// use vivuko_diag::Family;
///
/// assert_eq!(Family::of("S0107"), Some(Family::Static));
/// assert_eq!(Family::of("R2101"), Some(Family::Runtime));
/// assert_eq!(Family::of("D0104"), Some(Family::Dev));
/// assert_eq!(Family::of("G4-TOOL-NO-SCOPE"), Some(Family::Guard));
/// assert_eq!(Family::of("APP-PAY-001"), Some(Family::App));
/// assert_eq!(Family::of("EXT-3D-0101"), Some(Family::Ext));
/// assert_eq!(Family::of("E0308"), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    /// `S0101`–`S0999`: macro and `vivuko check` errors.
    Static,
    /// `R1000`–`R9999`: errors at request or job time.
    Runtime,
    /// `D0100`–`D0999`: dev server, build and agent setup.
    Dev,
    /// `G0-NAME`–`G9-NAME`: guard findings.
    Guard,
    /// `APP-NAME`: an app's own codes.
    App,
    /// `EXT-NAME-NNN`: an extension's own codes.
    Ext,
}

impl Family {
    /// The family of `code`, or `None` when the code fits no family.
    ///
    /// ```
    /// use vivuko_diag::Family;
    ///
    /// assert_eq!(Family::of("G1-DIAG-MESSAGE"), Some(Family::Guard));
    /// assert_eq!(Family::of("S0007"), None);
    /// assert_eq!(Family::of("G3"), None);
    /// ```
    #[must_use]
    pub fn of(code: &str) -> Option<Self> {
        if let Some(rest) = code.strip_prefix("APP-") {
            return is_name(rest).then_some(Self::App);
        }
        if let Some(rest) = code.strip_prefix("EXT-") {
            let (name, number) = rest.rsplit_once('-')?;
            let numbered = number.len() >= 3 && is_digits(number);
            return (is_name(name) && numbered).then_some(Self::Ext);
        }
        let mut chars = code.chars();
        let first = chars.next()?;
        let rest = chars.as_str();
        let family = match first {
            'S' if is_area_number(rest) => Self::Static,
            'D' if is_area_number(rest) => Self::Dev,
            'R' if rest.len() == 4 && is_digits(rest) && !rest.starts_with('0') => Self::Runtime,
            'G' if is_guard_rest(rest) => Self::Guard,
            _ => return None,
        };
        Some(family)
    }
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

fn is_area_number(rest: &str) -> bool {
    rest.len() == 4 && is_digits(rest) && rest.starts_with('0') && !rest.starts_with("00")
}

fn is_guard_rest(rest: &str) -> bool {
    let mut chars = rest.chars();
    let layer = chars.next().is_some_and(|c| c.is_ascii_digit());
    let dash = chars.next() == Some('-');
    layer && dash && is_name(chars.as_str())
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

/// Where to fix a problem: at this code (`Cause`), or at one of its candidate causes (`Symptom`).
///
/// ```
/// use vivuko_diag::Kind;
///
/// assert_eq!(serde_json::to_string(&Kind::Symptom).unwrap(), "\"symptom\"");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Fix it here.
    Cause,
    /// Never fix it here; follow the candidate causes.
    Symptom,
}

/// One candidate cause of a code, with the command that proves it and the real fix.
///
/// ```
/// use vivuko_diag::Cause;
///
/// let cause: Cause = serde_json::from_str(
///     r#"{"id":"n-plus-one","title":"N+1 queries in a loader","confirm":"vivuko diagnose <id>","fix":"load the rows in one query"}"#,
/// ).unwrap();
/// assert_eq!(cause.id, "n-plus-one");
/// assert!(cause.example.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cause {
    /// Kebab-case id, unique within the code; referenced as `CODE/id`.
    pub id: String,
    /// The cause in a few words.
    pub title: String,
    /// The command or check that proves this is the cause.
    pub confirm: String,
    /// The real fix.
    pub fix: String,
    /// Path to a bad → good example, relative to the workspace root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

/// A change that makes the code go away without fixing its cause.
///
/// ```
/// use vivuko_diag::ForbiddenFix;
///
/// let forbidden: ForbiddenFix =
///     serde_json::from_str(r#"{"pattern":"retry the query","reason":"hides the cause"}"#).unwrap();
/// assert_eq!(forbidden.pattern, "retry the query");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForbiddenFix {
    /// What the workaround looks like in a diff.
    pub pattern: String,
    /// Why it is rejected.
    pub reason: String,
}

/// One registry entry: the single source for a code's messages, `vivuko explain`, docs, skills and MCP.
///
/// Stored as `crates/vivuko-diag/codes/<code>.toml`, one file per code, and built into the crate from
/// `registry.json` ([`registry`](crate::registry)).
///
/// ```
/// use vivuko_diag::{Entry, Kind};
///
/// let entry: Entry = serde_json::from_str(
///     r#"{"code":"G1-FMT","title":"Rust code is not formatted","kind":"cause","severity":"error",
///        "since":"0.0.0","summary":"cargo fmt --check reports files that differ from rustfmt output.",
///        "fix":"run cargo fmt --all"}"#,
/// ).unwrap();
/// assert_eq!(entry.kind, Kind::Cause);
/// assert!(entry.causes.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The code, such as `R2101`; equal to the file name.
    pub code: String,
    /// The problem in a few words.
    pub title: String,
    /// Fix here, or follow the causes.
    pub kind: Kind,
    /// Whether it blocks.
    pub severity: Severity,
    /// The first release that emits it, as `MAJOR.MINOR.PATCH`.
    pub since: String,
    /// What happened, in one or two sentences.
    pub summary: String,
    /// How it happens inside the framework.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mechanism: Option<String>,
    /// The fix, for a code with one obvious fix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    /// Candidate causes, each with `confirm` and `fix`.
    #[serde(default, rename = "cause", skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<Cause>,
    /// Changes that hide the problem instead of fixing it.
    #[serde(
        default,
        rename = "forbidden_fix",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub forbidden_fixes: Vec<ForbiddenFix>,
    /// The command that proves the fix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify: Option<String>,
    /// Codes that often come together with this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<String>,
    /// The skill section that teaches the fix, as `skill#section`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
}

impl Entry {
    /// Checks the entry: `G1-DIAG-ENTRY` for its shape, `G1-DIAG-MESSAGE` for its wording.
    ///
    /// `known` holds every code in the registry, so `related` can be checked.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    /// use vivuko_diag::Entry;
    ///
    /// let entry: Entry = serde_json::from_str(
    ///     r#"{"code":"G1-FMT","title":"Something went wrong","kind":"cause","severity":"error",
    ///        "since":"0.0.0","summary":"cargo fmt --check reports unformatted files."}"#,
    /// ).unwrap();
    /// let known = BTreeSet::from(["G1-FMT".to_owned()]);
    /// let codes: Vec<String> = entry.lint(&known).into_iter().map(|d| d.code).collect();
    /// assert_eq!(codes, ["G1-DIAG-ENTRY", "G1-DIAG-MESSAGE"]);
    /// ```
    #[must_use]
    pub fn lint(&self, known: &BTreeSet<String>) -> Vec<Diagnostic> {
        let mut found = self.lint_shape(known);
        found.extend(self.lint_wording());
        found
    }

    /// Fills a tool's diagnostic for this code with the registry's words: `kind` and `title`, and
    /// `verify`, `skill`, `forbidden_fixes` and a manual `fix` where the diagnostic has none of its own.
    ///
    /// A diagnostic with another code comes back unchanged.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Entry, Kind};
    ///
    /// let entry: Entry = serde_json::from_str(
    ///     r#"{"code":"G1-FMT","title":"Rust code is not rustfmt-formatted","kind":"cause","severity":"error",
    ///        "since":"0.0.0","summary":"cargo fmt --check lists files.","fix":"run cargo fmt --all",
    ///        "verify":"cargo fmt --all --check"}"#,
    /// ).unwrap();
    /// let diag = entry.describe(Diagnostic::error("G1-FMT", "src/lib.rs differs from rustfmt output"));
    /// assert_eq!(diag.kind, Some(Kind::Cause));
    /// assert_eq!(diag.title.as_deref(), Some("Rust code is not rustfmt-formatted"));
    /// assert_eq!(diag.verify.as_deref(), Some("cargo fmt --all --check"));
    /// assert_eq!(diag.fix.and_then(|fix| fix.summary).as_deref(), Some("run cargo fmt --all"));
    /// ```
    #[must_use]
    pub fn describe(&self, mut diagnostic: Diagnostic) -> Diagnostic {
        if diagnostic.code != self.code {
            return diagnostic;
        }
        diagnostic.kind = Some(self.kind);
        diagnostic.title = Some(self.title.clone());
        if diagnostic.verify.is_none() {
            diagnostic.verify.clone_from(&self.verify);
        }
        if diagnostic.skill.is_none() {
            diagnostic.skill.clone_from(&self.skill);
        }
        if diagnostic.forbidden_fixes.is_empty() {
            diagnostic.forbidden_fixes = self
                .forbidden_fixes
                .iter()
                .map(|forbidden| forbidden.pattern.clone())
                .collect();
        }
        if diagnostic.fix.is_none() {
            diagnostic.fix = self.fix.as_deref().map(Fix::manual);
        }
        diagnostic
    }

    fn lint_shape(&self, known: &BTreeSet<String>) -> Vec<Diagnostic> {
        let code = &self.code;
        let mut found = Vec::new();
        let mut shape = |message: String, fix: &str| {
            found.push(Diagnostic::error(codes::DIAG_ENTRY, message).with_fix(fix));
        };
        if Family::of(code).is_none() {
            shape(
                format!("`{code}` fits no code family"),
                "use S0101, R1001, D0101, G1-NAME, APP-NAME or EXT-NAME-001 shapes",
            );
        }
        if !is_version(&self.since) {
            shape(
                format!(
                    "{code}: `since` is `{}`; expected MAJOR.MINOR.PATCH",
                    self.since
                ),
                "set since to the first release that emits the code, such as 0.1.0",
            );
        }
        for field in self.blank_fields() {
            shape(
                format!("{code}: {field} is empty"),
                "write it; an optional field with nothing to say is left out",
            );
        }
        if let Some(skill) = self.skill.as_deref().filter(|skill| !is_skill(skill)) {
            shape(
                format!("{code}: `skill` is `{skill}`; expected skill-name or skill-name#section"),
                "use lowercase words joined by `-`, such as vivuko-debug#queries",
            );
        }
        if self.fix.is_none() && self.causes.is_empty() {
            shape(
                format!("{code} has neither `fix` nor a `[[cause]]`"),
                "add a fix, or one [[cause]] per candidate cause",
            );
        }
        if self.kind == Kind::Symptom && self.causes.is_empty() {
            shape(
                format!("{code} is a symptom with no `[[cause]]` to follow"),
                "list the candidate causes, or mark it kind = \"cause\"",
            );
        }
        let mut ids = BTreeSet::new();
        for cause in &self.causes {
            if !is_kebab(&cause.id) {
                shape(
                    format!("{code}: cause id `{}` is not kebab-case", cause.id),
                    "use lowercase words joined by `-`, such as n-plus-one",
                );
            }
            if !ids.insert(cause.id.as_str()) {
                shape(
                    format!("{code}: cause id `{}` appears twice", cause.id),
                    "give every cause its own id",
                );
            }
        }
        for related in &self.related {
            if related == code || !known.contains(related) {
                shape(
                    format!("{code}: related code `{related}` has no other registry entry"),
                    "add its entry, or drop it from related",
                );
            }
        }
        found
    }

    fn blank_fields(&self) -> Vec<String> {
        let own = [
            ("title", Some(&self.title)),
            ("summary", Some(&self.summary)),
            ("mechanism", self.mechanism.as_ref()),
            ("fix", self.fix.as_ref()),
            ("verify", self.verify.as_ref()),
        ]
        .map(|(field, value)| (format!("`{field}`"), value));
        let causes = self.causes.iter().flat_map(|cause| {
            [
                ("title", Some(&cause.title)),
                ("confirm", Some(&cause.confirm)),
                ("fix", Some(&cause.fix)),
                ("example", cause.example.as_ref()),
            ]
            .map(|(field, value)| (format!("`{field}` of cause `{}`", cause.id), value))
        });
        let forbidden = self.forbidden_fixes.iter().zip(1_usize..);
        let forbidden = forbidden.flat_map(|(forbidden, position)| {
            [
                ("pattern", &forbidden.pattern),
                ("reason", &forbidden.reason),
            ]
            .map(|(field, value)| {
                (
                    format!("`{field}` of forbidden_fix {position}"),
                    Some(value),
                )
            })
        });
        own.into_iter()
            .chain(causes)
            .chain(forbidden)
            .filter(|(_, value)| value.is_some_and(|text| text.trim().is_empty()))
            .map(|(field, _)| field)
            .collect()
    }

    fn lint_wording(&self) -> Vec<Diagnostic> {
        let code = &self.code;
        let mut texts = vec![
            (String::from("title"), self.title.as_str()),
            (String::from("summary"), self.summary.as_str()),
        ];
        texts.extend(
            self.mechanism
                .as_deref()
                .map(|text| ("mechanism".into(), text)),
        );
        texts.extend(self.fix.as_deref().map(|text| ("fix".into(), text)));
        for cause in &self.causes {
            texts.push((format!("cause {} title", cause.id), &cause.title));
            texts.push((format!("cause {} fix", cause.id), &cause.fix));
        }
        for forbidden in &self.forbidden_fixes {
            texts.push((String::from("forbidden_fix reason"), &forbidden.reason));
        }
        texts
            .into_iter()
            .filter_map(|(field, text)| {
                let problem = vague_wording(text)?;
                Some(
                    Diagnostic::error(codes::DIAG_MESSAGE, format!("{code} {field} {problem}"))
                        .with_fix("name the item and the expected/found or observed value"),
                )
            })
            .collect()
    }
}

/// Why `text` is too vague for a diagnostic, or `None` when it passes `G1-DIAG-MESSAGE`.
///
/// A message must name the item and what was expected or observed: no stock phrases,
/// and no `failed` without saying what failed.
///
/// ```
/// use vivuko_diag::vague_wording;
///
/// assert!(vague_wording("Oops, something went wrong").is_some());
/// assert!(vague_wording("It failed.").is_some());
/// assert!(vague_wording("rustfmt failed on src/lib.rs").is_none());
/// ```
#[must_use]
pub fn vague_wording(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    if let Some(phrase) = VAGUE_PHRASES.iter().find(|phrase| lower.contains(*phrase)) {
        return Some(format!(
            "says `{phrase}`, which names no item and no observed value"
        ));
    }
    has_bare_failed(&lower).then(|| String::from("says `failed` without naming what failed"))
}

fn has_bare_failed(lower: &str) -> bool {
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().enumerate().any(|(index, word)| {
        *word == "failed"
            && words
                .get(..index)
                .unwrap_or_default()
                .iter()
                .rev()
                .find(|before| !AUXILIARIES.contains(before))
                .is_none_or(|subject| VAGUE_SUBJECTS.contains(subject))
    })
}

fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| is_digits(part))
}

fn is_kebab(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn is_skill(text: &str) -> bool {
    match text.split_once('#') {
        Some((name, section)) => is_kebab(name) && is_kebab(section),
        None => is_kebab(text),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Cause, Entry, Family, ForbiddenFix, Kind, vague_wording};
    use crate::{Severity, codes};

    fn entry(code: &str) -> Entry {
        Entry {
            code: code.to_owned(),
            title: "Rust code is not formatted".to_owned(),
            kind: Kind::Cause,
            severity: Severity::Error,
            since: "0.0.0".to_owned(),
            summary: "cargo fmt --check lists files that differ from rustfmt output.".to_owned(),
            mechanism: None,
            fix: Some("run cargo fmt --all".to_owned()),
            causes: Vec::new(),
            forbidden_fixes: Vec::new(),
            verify: None,
            related: Vec::new(),
            skill: None,
        }
    }

    fn cause(id: &str) -> Cause {
        Cause {
            id: id.to_owned(),
            title: "Row was deleted".to_owned(),
            confirm: "select the row by id".to_owned(),
            fix: "remove the link to the deleted row".to_owned(),
            example: None,
        }
    }

    fn known(codes: &[&str]) -> BTreeSet<String> {
        codes.iter().map(|code| (*code).to_owned()).collect()
    }

    fn messages(entry: &Entry, registry: &[&str]) -> Vec<String> {
        entry
            .lint(&known(registry))
            .into_iter()
            .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.message))
            .collect()
    }

    #[test]
    fn accepts_every_family_shape() {
        for (code, family) in [
            ("S0101", Family::Static),
            ("S0999", Family::Static),
            ("R1001", Family::Runtime),
            ("R9999", Family::Runtime),
            ("D0301", Family::Dev),
            ("G0-TOOL-PIN", Family::Guard),
            ("G9-CODE-UNTESTED", Family::Guard),
            ("APP-PAY-001", Family::App),
            ("EXT-3D-0101", Family::Ext),
            ("EXT-BILLING-001", Family::Ext),
        ] {
            assert_eq!(Family::of(code), Some(family), "{code}");
        }
    }

    #[test]
    fn rejects_codes_outside_the_families() {
        for code in [
            "",
            "S",
            "S0007",
            "S107",
            "S01071",
            "R0101",
            "R12",
            "D0001",
            "G3",
            "G-NAME",
            "GX-NAME",
            "G3-",
            "G3-lower",
            "G3--NAME",
            "APP-",
            "APP-pay",
            "EXT-3D-01",
            "EXT--001",
            "EXT-001",
            "E0308",
            "X1234",
        ] {
            assert_eq!(Family::of(code), None, "{code}");
        }
    }

    #[test]
    fn clean_entry_has_no_findings() {
        assert_eq!(
            messages(&entry("G1-FMT"), &["G1-FMT"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn flags_unknown_family_bad_version_and_missing_fix() {
        let mut bad = entry("E0308");
        bad.since = "0.1".to_owned();
        bad.fix = None;

        assert_eq!(
            messages(&bad, &["E0308"]),
            [
                "G1-DIAG-ENTRY: `E0308` fits no code family",
                "G1-DIAG-ENTRY: E0308: `since` is `0.1`; expected MAJOR.MINOR.PATCH",
                "G1-DIAG-ENTRY: E0308 has neither `fix` nor a `[[cause]]`",
            ]
        );
    }

    #[test]
    fn symptom_needs_causes_with_unique_kebab_ids() {
        let mut symptom = entry("R1401");
        symptom.kind = Kind::Symptom;
        assert!(messages(&symptom, &["R1401"]).contains(
            &"G1-DIAG-ENTRY: R1401 is a symptom with no `[[cause]]` to follow".to_owned()
        ));

        symptom.causes = vec![cause("Row_Gone"), cause("Row_Gone")];
        assert_eq!(
            messages(&symptom, &["R1401"]),
            [
                "G1-DIAG-ENTRY: R1401: cause id `Row_Gone` is not kebab-case",
                "G1-DIAG-ENTRY: R1401: cause id `Row_Gone` is not kebab-case",
                "G1-DIAG-ENTRY: R1401: cause id `Row_Gone` appears twice",
            ]
        );
    }

    #[test]
    fn a_blank_field_is_named() {
        let mut blank = entry("R1401");
        blank.title = String::new();
        blank.summary = " ".to_owned();
        blank.mechanism = Some("\t".to_owned());
        blank.fix = Some(String::new());
        blank.verify = Some("\n".to_owned());
        blank.causes = vec![
            cause("row-gone"),
            Cause {
                title: String::new(),
                confirm: " ".to_owned(),
                fix: String::new(),
                example: Some(String::new()),
                ..cause("wrong-id")
            },
        ];
        blank.forbidden_fixes = vec![
            ForbiddenFix {
                pattern: "return 200".to_owned(),
                reason: " ".to_owned(),
            },
            ForbiddenFix {
                pattern: String::new(),
                reason: "hides the missing row".to_owned(),
            },
        ];

        assert_eq!(
            messages(&blank, &["R1401"]),
            [
                "G1-DIAG-ENTRY: R1401: `title` is empty",
                "G1-DIAG-ENTRY: R1401: `summary` is empty",
                "G1-DIAG-ENTRY: R1401: `mechanism` is empty",
                "G1-DIAG-ENTRY: R1401: `fix` is empty",
                "G1-DIAG-ENTRY: R1401: `verify` is empty",
                "G1-DIAG-ENTRY: R1401: `title` of cause `wrong-id` is empty",
                "G1-DIAG-ENTRY: R1401: `confirm` of cause `wrong-id` is empty",
                "G1-DIAG-ENTRY: R1401: `fix` of cause `wrong-id` is empty",
                "G1-DIAG-ENTRY: R1401: `example` of cause `wrong-id` is empty",
                "G1-DIAG-ENTRY: R1401: `reason` of forbidden_fix 1 is empty",
                "G1-DIAG-ENTRY: R1401: `pattern` of forbidden_fix 2 is empty",
            ]
        );
    }

    #[test]
    fn skill_is_a_kebab_case_name_with_an_optional_section() {
        let mut taught = entry("R1401");
        for skill in ["vivuko-debug", "vivuko-debug#row-gone"] {
            taught.skill = Some(skill.to_owned());
            assert_eq!(messages(&taught, &["R1401"]), Vec::<String>::new());
        }
        for skill in ["", " ", "Vivuko-Debug", "vivuko debug", "a#", "#b", "a#b#c"] {
            taught.skill = Some(skill.to_owned());
            assert_eq!(
                messages(&taught, &["R1401"]),
                [format!(
                    "G1-DIAG-ENTRY: R1401: `skill` is `{skill}`; expected skill-name or skill-name#section"
                )]
            );
        }
    }

    #[test]
    fn related_codes_must_exist_and_differ() {
        let mut linked = entry("R1401");
        linked.related = vec!["R1401".to_owned(), "R3001".to_owned(), "R9001".to_owned()];

        assert_eq!(
            messages(&linked, &["R1401", "R3001"]),
            [
                "G1-DIAG-ENTRY: R1401: related code `R1401` has no other registry entry",
                "G1-DIAG-ENTRY: R1401: related code `R9001` has no other registry entry",
            ]
        );
    }

    #[test]
    fn vague_wording_in_any_field_is_a_message_finding() {
        let mut vague = entry("G1-FMT");
        vague.summary = "An unexpected error.".to_owned();
        vague.causes = vec![Cause {
            fix: "retry; it failed".to_owned(),
            ..cause("flaky")
        }];

        let found = vague.lint(&known(&["G1-FMT"]));

        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|d| d.code == codes::DIAG_MESSAGE));
        assert_eq!(
            found.first().map(|d| d.message.as_str()),
            Some(
                "G1-FMT summary says `unexpected error`, which names no item and no observed value"
            )
        );
        assert_eq!(
            found.get(1).map(|d| d.message.as_str()),
            Some("G1-FMT cause flaky fix says `failed` without naming what failed")
        );
    }

    #[test]
    fn failed_needs_a_named_subject() {
        for text in [
            "Failed.",
            "It failed",
            "the operation has failed",
            "Request failed: 500",
        ] {
            assert!(vague_wording(text).is_some(), "{text}");
        }
        for text in [
            "rustfmt failed",
            "cargo geiger failed:\nerror",
            "the migration 0004_users has failed",
            "no failures",
        ] {
            assert_eq!(vague_wording(text), None, "{text}");
        }
    }

    #[test]
    fn describe_keeps_the_tools_own_fix_and_skips_other_codes() {
        let mut fmt = entry("G1-FMT");
        fmt.forbidden_fixes = vec![ForbiddenFix {
            pattern: "#[rustfmt::skip] on the item".to_owned(),
            reason: "hides the item from the formatter".to_owned(),
        }];
        let own = crate::Diagnostic::error("G1-FMT", "src/lib.rs differs")
            .with_fix(crate::Fix::command("cargo fmt --all"));

        let described = fmt.describe(own);
        let other = fmt.describe(crate::Diagnostic::error(
            "G1-TYPOS",
            "README.md:4 holds a known misspelling",
        ));

        assert_eq!(described.fix, Some(crate::Fix::command("cargo fmt --all")));
        assert_eq!(described.forbidden_fixes, ["#[rustfmt::skip] on the item"]);
        assert_eq!(described.kind, Some(Kind::Cause));
        assert_eq!((other.kind, other.title), (None, None));
    }
}
