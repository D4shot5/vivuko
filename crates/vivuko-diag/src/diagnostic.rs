use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Kind, SCHEMA};

/// How much a diagnostic blocks: `Error` fails the run, `Warn` is reported only.
///
/// ```
/// use vivuko_diag::Severity;
///
/// assert_eq!(serde_json::to_string(&Severity::Warn).unwrap(), "\"warn\"");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Blocks the run.
    Error,
    /// Reported, never blocks.
    Warn,
}

/// A place in a file: a path relative to the workspace root, a 1-based line and, when known, a 1-based column.
///
/// ```
/// use vivuko_diag::Location;
///
/// let location = Location::new("src/routes/posts/{id}.rs", 9, 15);
/// assert_eq!((location.line, location.col), (9, Some(15)));
/// assert_eq!(Location::line("src/lib.rs", 12).col, None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    /// Path relative to the workspace root, with `/` separators.
    pub file: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column, counted in characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<usize>,
}

impl Location {
    /// A location with a line and a column.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::Location::new("a.rs", 1, 2).col, Some(2));
    /// ```
    #[must_use]
    pub fn new(file: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            file: file.into(),
            line,
            col: Some(col),
        }
    }

    /// A location with a line only.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::Location::line("a.rs", 4).line, 4);
    /// ```
    #[must_use]
    pub fn line(file: impl Into<String>, line: usize) -> Self {
        Self {
            file: file.into(),
            line,
            col: None,
        }
    }
}

/// What applying a [`Fix`] means.
///
/// ```
/// use vivuko_diag::FixKind;
///
/// assert_eq!(serde_json::to_string(&FixKind::Command).unwrap(), "\"command\"");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FixKind {
    /// Apply the listed edits.
    Edit,
    /// Run the command in `summary`.
    Command,
    /// Make the change `summary` describes.
    Manual,
}

/// How sure the tool is that the fix removes the cause.
///
/// ```
/// use vivuko_diag::Confidence;
///
/// assert_eq!(serde_json::to_string(&Confidence::High).unwrap(), "\"high\"");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// Safe to apply without review.
    High,
    /// Likely right; review the result.
    Medium,
    /// A starting point.
    Low,
}

/// One text replacement at a line and column, in the diagnostic's file unless it names another.
///
/// ```
/// use vivuko_diag::Edit;
///
/// let edit = Edit::new(9, 19, "String", "Uuid");
/// assert_eq!(serde_json::to_string(&edit).unwrap(), r#"{"line":9,"col":19,"replace":"String","with":"Uuid"}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// The file to edit; `None` means the file of the diagnostic's location.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// 1-based line.
    pub line: usize,
    /// 1-based column where `replace` starts, counted in characters.
    pub col: usize,
    /// The text to replace; empty inserts `with`.
    pub replace: String,
    /// The replacement.
    pub with: String,
}

impl Edit {
    /// An edit that replaces `replace` with `with` at `line`, `col`.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::Edit::new(1, 1, "a", "b").with, "b");
    /// ```
    #[must_use]
    pub fn new(
        line: usize,
        col: usize,
        replace: impl Into<String>,
        with: impl Into<String>,
    ) -> Self {
        Self {
            file: None,
            line,
            col,
            replace: replace.into(),
            with: with.into(),
        }
    }

    /// The same edit in another file than the diagnostic's.
    ///
    /// ```
    /// let edit = vivuko_diag::Edit::new(8, 1, "", "logo = 1\n").in_file("Vivuko.toml");
    /// assert_eq!(edit.file.as_deref(), Some("Vivuko.toml"));
    /// ```
    #[must_use]
    pub fn in_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }
}

/// The fix for a diagnostic: what kind of change, how sure, and the change itself.
///
/// ```
/// use vivuko_diag::{Confidence, Fix, FixKind};
///
/// let fix = Fix::command("cargo fmt --all");
/// assert_eq!((fix.kind, fix.confidence), (FixKind::Command, Confidence::High));
/// assert_eq!(Fix::from("delete the comment").kind, FixKind::Manual);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fix {
    /// What applying it means.
    pub kind: FixKind,
    /// How sure the tool is.
    pub confidence: Confidence,
    /// The change in words, or the command to run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The edits, for `kind = edit`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
    /// Where to see the fix applied, such as `vivuko explain R2101 --cause n-plus-one`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

impl Fix {
    /// A command to run, with high confidence.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::Fix::command("typos --write-changes").summary.as_deref(), Some("typos --write-changes"));
    /// ```
    #[must_use]
    pub fn command(command: impl Into<String>) -> Self {
        Self::with_summary(FixKind::Command, Confidence::High, command.into())
    }

    /// A change described in words, with medium confidence.
    ///
    /// ```
    /// use vivuko_diag::{Confidence, Fix};
    ///
    /// assert_eq!(Fix::manual("load comments in one query").confidence, Confidence::Medium);
    /// ```
    #[must_use]
    pub fn manual(summary: impl Into<String>) -> Self {
        Self::with_summary(FixKind::Manual, Confidence::Medium, summary.into())
    }

    /// Edits to apply, with the given confidence.
    ///
    /// ```
    /// use vivuko_diag::{Confidence, Edit, Fix, FixKind};
    ///
    /// let fix = Fix::edits(Confidence::High, vec![Edit::new(9, 19, "String", "Uuid")]);
    /// assert_eq!((fix.kind, fix.edits.len()), (FixKind::Edit, 1));
    /// ```
    #[must_use]
    pub fn edits(confidence: Confidence, edits: Vec<Edit>) -> Self {
        Self {
            kind: FixKind::Edit,
            confidence,
            summary: None,
            edits,
            example: None,
        }
    }

    fn with_summary(kind: FixKind, confidence: Confidence, summary: String) -> Self {
        Self {
            kind,
            confidence,
            summary: Some(summary),
            edits: Vec::new(),
            example: None,
        }
    }
}

impl From<&str> for Fix {
    fn from(summary: &str) -> Self {
        Self::manual(summary)
    }
}

impl From<String> for Fix {
    fn from(summary: String) -> Self {
        Self::manual(summary)
    }
}

/// An error from another tool that this diagnostic wraps, such as a rustc error remapped from expanded macro code.
///
/// ```
/// use vivuko_diag::ToolCause;
///
/// let cause = ToolCause::new("E0308", "rustc", "mismatched types");
/// assert_eq!(cause.source, "rustc");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolCause {
    /// The tool's own code, such as `E0308`.
    pub code: String,
    /// The tool, such as `rustc`.
    pub source: String,
    /// The tool's message.
    pub message: String,
    /// Where the original span pointed, such as `expanded #[loader]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remapped_from: Option<String>,
}

impl ToolCause {
    /// A cause from `source` with its own code and message.
    ///
    /// ```
    /// assert!(vivuko_diag::ToolCause::new("E0308", "rustc", "mismatched types").remapped_from.is_none());
    /// ```
    #[must_use]
    pub fn new(
        code: impl Into<String>,
        source: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            source: source.into(),
            message: message.into(),
            remapped_from: None,
        }
    }
}

/// One link of a runtime error chain, from the symptom down to its cause.
///
/// ```
/// use vivuko_diag::{Kind, Link};
///
/// let link = Link::new("waited 9.8s for a db connection").with_code("R2101", Kind::Symptom);
/// assert_eq!(link.code.as_deref(), Some("R2101"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// The registry code, or `CODE/cause-id` for a confirmed cause; absent for an error from outside vivuko.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Whether this link is a cause or a symptom, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// What happened at this link.
    pub message: String,
    /// Where, when the link has a place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}

impl Link {
    /// A link with a message only.
    ///
    /// ```
    /// assert!(vivuko_diag::Link::new("connection refused").code.is_none());
    /// ```
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            code: None,
            kind: None,
            message: message.into(),
            location: None,
        }
    }

    /// Sets the code and kind.
    ///
    /// ```
    /// use vivuko_diag::{Kind, Link};
    ///
    /// assert_eq!(Link::new("x").with_code("R1001", Kind::Symptom).kind, Some(Kind::Symptom));
    /// ```
    #[must_use]
    pub fn with_code(mut self, code: impl Into<String>, kind: Kind) -> Self {
        self.code = Some(code.into());
        self.kind = Some(kind);
        self
    }
}

/// One problem in the `vivuko.diag/1` shape: what failed, why, how to prove it, the fix and the fixes to avoid.
///
/// A tool builds it from a code and a message; `kind` and `title` come from the code's registry entry
/// ([`Entry::describe`](crate::Entry::describe)).
///
/// ```
/// use vivuko_diag::{Diagnostic, Location, Severity};
///
/// let diag = Diagnostic::warn("G3-TEST-NAME", "test name `it_works` names no behavior")
///     .at(Location::new("src/lib.rs", 3, 5));
/// assert_eq!(diag.severity, Severity::Warn);
/// assert_eq!(diag.location.map(|at| at.line), Some(3));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    /// Stable code such as `G3-COMMENT` or `S0107`.
    pub code: String,
    /// Fix it here (`cause`) or follow the chain (`symptom`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// Whether it blocks.
    pub severity: Severity,
    /// The code's title from the registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// What is wrong here, naming the item and the expected/found or observed value.
    pub message: String,
    /// Where it is, when it has a place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Observed values that prove the message, such as `expected` and `found`.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub evidence: Map<String, Value>,
    /// Errors from other tools this diagnostic wraps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<ToolCause>,
    /// What to do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
    /// Changes that hide the problem instead of fixing it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_fixes: Vec<String>,
    /// The command that proves the fix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify: Option<String>,
    /// The code's documentation page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs: Option<String>,
    /// The skill section that teaches the fix, as `skill#section`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// Runtime context, such as `request_id`, `trace_id`, `route` and `deploy_id`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub context: BTreeMap<String, String>,
    /// The error chain from this symptom down to its cause.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<Link>,
    /// The confirmed root cause, as `CODE/cause-id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_cause: Option<String>,
    /// Fingerprint shared by every error with the same root cause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// How many errors share the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrences: Option<u64>,
}

impl Diagnostic {
    /// Builds a blocking diagnostic.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Severity};
    ///
    /// assert_eq!(Diagnostic::error("G2-CLIPPY", "clippy::unwrap_used in src/lib.rs").severity, Severity::Error);
    /// ```
    #[must_use]
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::with_severity(code.into(), Severity::Error, message.into())
    }

    /// Builds a non-blocking diagnostic.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Severity};
    ///
    /// assert_eq!(Diagnostic::warn("G3-DUPLICATE", "parse_a and parse_b match").severity, Severity::Warn);
    /// ```
    #[must_use]
    pub fn warn(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::with_severity(code.into(), Severity::Warn, message.into())
    }

    fn with_severity(code: String, severity: Severity, message: String) -> Self {
        Self {
            code,
            kind: None,
            severity,
            title: None,
            message,
            location: None,
            evidence: Map::new(),
            causes: Vec::new(),
            fix: None,
            forbidden_fixes: Vec::new(),
            verify: None,
            docs: None,
            skill: None,
            context: BTreeMap::new(),
            chain: Vec::new(),
            root_cause: None,
            group: None,
            occurrences: None,
        }
    }

    /// Attaches the place the problem is at.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Location};
    ///
    /// let diag = Diagnostic::error("G3-COMMENT", "`// x` in src/a.rs").at(Location::new("src/a.rs", 2, 1));
    /// assert_eq!(diag.location.map(|at| at.file), Some("src/a.rs".to_owned()));
    /// ```
    #[must_use]
    pub fn at(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }

    /// Attaches the fix; a plain string is a [`FixKind::Manual`] fix.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Fix};
    ///
    /// let diag = Diagnostic::error("G1-FMT", "src/lib.rs is not formatted").with_fix(Fix::command("cargo fmt --all"));
    /// assert_eq!(diag.fix.and_then(|fix| fix.summary).as_deref(), Some("cargo fmt --all"));
    /// ```
    #[must_use]
    pub fn with_fix(mut self, fix: impl Into<Fix>) -> Self {
        self.fix = Some(fix.into());
        self
    }

    /// Records one observed value.
    ///
    /// ```
    /// let diag = vivuko_diag::Diagnostic::error("S0107", "`{id}` is `Uuid` in the layout but `String` here")
    ///     .with_evidence("expected", "Uuid")
    ///     .with_evidence("found", "String");
    /// assert_eq!(diag.evidence.len(), 2);
    /// ```
    #[must_use]
    pub fn with_evidence(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.evidence.insert(key.into(), value.into());
        self
    }

    /// Whether this diagnostic blocks the run.
    ///
    /// ```
    /// use vivuko_diag::Diagnostic;
    ///
    /// assert!(Diagnostic::error("G2-CLIPPY", "lint").is_error());
    /// assert!(!Diagnostic::warn("G2-CLIPPY", "lint").is_error());
    /// ```
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// Serializes this diagnostic alone, tagged with [`SCHEMA`], as the dev overlay, logs and MCP carry it.
    ///
    /// # Errors
    ///
    /// Fails only if serde cannot serialize a field, which the types here rule out in practice.
    ///
    /// ```
    /// let json = vivuko_diag::Diagnostic::error("R1001", "GET / exceeded 10s").to_json().unwrap();
    /// assert_eq!(json, r#"{"schema":"vivuko.diag/1","code":"R1001","severity":"error","message":"GET / exceeded 10s"}"#);
    /// ```
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&Tagged {
            schema: SCHEMA,
            diagnostic: self,
        })
    }
}

#[derive(Serialize)]
struct Tagged<'a> {
    schema: &'static str,
    #[serde(flatten)]
    diagnostic: &'a Diagnostic,
}

/// A list of diagnostics tagged with the [`SCHEMA`] id.
///
/// ```
/// use vivuko_diag::{Diagnostic, Report};
///
/// let mut report = Report::new();
/// report.push(Diagnostic::warn("G3-DUPLICATE", "parse_a and parse_b match"));
/// assert!(!report.has_errors());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// Always [`SCHEMA`].
    pub schema: String,
    /// Diagnostics in the order they were found.
    pub diagnostics: Vec<Diagnostic>,
}

impl Default for Report {
    fn default() -> Self {
        Self::new()
    }
}

impl Report {
    /// An empty report.
    ///
    /// ```
    /// assert!(vivuko_diag::Report::new().diagnostics.is_empty());
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self {
            schema: SCHEMA.to_owned(),
            diagnostics: Vec::new(),
        }
    }

    /// Adds one diagnostic.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Report};
    ///
    /// let mut report = Report::new();
    /// report.push(Diagnostic::error("G1-TYPOS", "README.md:4 holds a known misspelling"));
    /// assert_eq!(report.diagnostics.len(), 1);
    /// ```
    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    /// Adds every diagnostic from an iterator.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Report};
    ///
    /// let mut report = Report::new();
    /// report.extend([Diagnostic::warn("A", "a"), Diagnostic::warn("B", "b")]);
    /// assert_eq!(report.diagnostics.len(), 2);
    /// ```
    pub fn extend(&mut self, diagnostics: impl IntoIterator<Item = Diagnostic>) {
        self.diagnostics.extend(diagnostics);
    }

    /// Whether any diagnostic blocks.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Report};
    ///
    /// let mut report = Report::new();
    /// report.push(Diagnostic::error("G0-TOOL-PIN", "typos is 1.52.0, pinned 1.53.0"));
    /// assert!(report.has_errors());
    /// ```
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }

    /// How many diagnostics block.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Report};
    ///
    /// let mut report = Report::new();
    /// report.extend([Diagnostic::error("A", "a"), Diagnostic::warn("B", "b")]);
    /// assert_eq!(report.count_errors(), 1);
    /// ```
    #[must_use]
    pub fn count_errors(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|diag| diag.is_error())
            .count()
    }

    /// Serializes the report as one line of JSON.
    ///
    /// # Errors
    ///
    /// Fails only if serde cannot serialize a field, which the types here rule out in practice.
    ///
    /// ```
    /// let json = vivuko_diag::Report::new().to_json().unwrap();
    /// assert_eq!(json, r#"{"schema":"vivuko.diag/1","diagnostics":[]}"#);
    /// ```
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

#[cfg(test)]
mod tests {
    use super::{Confidence, Diagnostic, Edit, Fix, Link, Location, Report, Severity, ToolCause};
    use crate::{Kind, SCHEMA};

    #[test]
    fn report_round_trips_through_json() {
        let mut report = Report::new();
        report.push(
            Diagnostic::error("S0107", "`{id}` is `Uuid` in the layout but `String` here")
                .at(Location::new("src/routes/posts/{id}.rs", 9, 15))
                .with_evidence("expected", "Uuid")
                .with_fix(Fix::edits(
                    Confidence::High,
                    vec![Edit::new(9, 19, "String", "Uuid")],
                )),
        );
        report.push(Diagnostic::warn(
            "G3-DUPLICATE",
            "parse_a and parse_b match",
        ));

        let json = report.to_json().unwrap();
        let back: Report = serde_json::from_str(&json).unwrap();

        assert_eq!(back, report);
        assert_eq!(back.schema, SCHEMA);
    }

    #[test]
    fn omits_empty_fields_from_json() {
        let json = serde_json::to_string(&Diagnostic::warn("G3-DUPLICATE", "similar")).unwrap();

        assert_eq!(
            json,
            r#"{"code":"G3-DUPLICATE","severity":"warn","message":"similar"}"#
        );
    }

    #[test]
    fn serializes_section_15_field_names() {
        let mut diag = Diagnostic::error("R1001", "GET /posts/42 exceeded 10s")
            .at(Location::line("src/routes/posts/{id}.rs", 12))
            .with_fix(Fix::manual("load comments with one query"));
        diag.kind = Some(Kind::Symptom);
        diag.title = Some("Request timeout".to_owned());
        diag.causes = vec![ToolCause::new("E0308", "rustc", "mismatched types")];
        diag.chain = vec![Link::new("pool 10/10 busy").with_code("R2101", Kind::Symptom)];
        diag.context
            .insert("request_id".to_owned(), "01JF".to_owned());
        diag.occurrences = Some(143);

        let value = serde_json::to_value(&diag).unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "code": "R1001",
                "kind": "symptom",
                "severity": "error",
                "title": "Request timeout",
                "message": "GET /posts/42 exceeded 10s",
                "location": { "file": "src/routes/posts/{id}.rs", "line": 12 },
                "causes": [{ "code": "E0308", "source": "rustc", "message": "mismatched types" }],
                "fix": { "kind": "manual", "confidence": "medium", "summary": "load comments with one query" },
                "context": { "request_id": "01JF" },
                "chain": [{ "code": "R2101", "kind": "symptom", "message": "pool 10/10 busy" }],
                "occurrences": 143
            })
        );
    }

    #[test]
    fn rejects_the_pre_section_15_span_field() {
        let old = r#"{"code":"G1-FMT","severity":"error","message":"m","span":{"path":"a.rs","line":1,"column":1}}"#;

        assert!(serde_json::from_str::<Diagnostic>(old).is_err());
    }

    #[test]
    fn warnings_alone_do_not_block() {
        let mut report = Report::new();
        report.extend([Diagnostic::warn("A", "a"), Diagnostic::warn("B", "b")]);

        assert!(!report.has_errors());
        assert_eq!(report.count_errors(), 0);
        assert_eq!(
            report.diagnostics.first().map(|d| d.severity),
            Some(Severity::Warn)
        );
    }
}
