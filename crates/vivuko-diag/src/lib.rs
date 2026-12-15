//! Diagnostics in the `vivuko.diag/1` format.
//!
//! Every vivuko tool (guard, checker, CLI) reports problems as a [`Report`]
//! of [`Diagnostic`] values, so agents and humans read one shape everywhere.
//!
//! ```
//! use vivuko_diag::{Diagnostic, Report, Span};
//!
//! let mut report = Report::new();
//! report.push(
//!     Diagnostic::error("G3-COMMENT", "Comment in code.")
//!         .at(Span::new("src/lib.rs", 3, 5))
//!         .with_fix("delete it; encode the meaning in a name, a type or a test"),
//! );
//! assert!(report.has_errors());
//! assert_eq!(report.count_errors(), 1);
//! ```
//!
//! It also holds the code registry format ([`Entry`], one TOML file per code under
//! `crates/vivuko-diag/codes/`) and the framework [`Error`] that carries a registry code.

mod error;
mod registry;

pub use error::{BoxError, Error, Result, Status, forbidden, not_found};
pub use registry::{Cause, Entry, Family, ForbiddenFix, Kind, VAGUE_PHRASES, vague_wording};

use serde::{Deserialize, Serialize};

/// Codes the framework emits from this crate; each one has a registry entry.
pub mod codes {
    /// `R1401`: the resource the request names does not exist.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::codes::NOT_FOUND, "R1401");
    /// ```
    pub const NOT_FOUND: &str = "R1401";

    /// `R3001`: the actor lacks the permission the action requires.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::codes::FORBIDDEN, "R3001");
    /// ```
    pub const FORBIDDEN: &str = "R3001";

    /// `G1-DIAG-ENTRY`: a registry entry is malformed.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::codes::DIAG_ENTRY, "G1-DIAG-ENTRY");
    /// ```
    pub const DIAG_ENTRY: &str = "G1-DIAG-ENTRY";

    /// `G1-DIAG-MESSAGE`: registry wording names no item and no observed value.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::codes::DIAG_MESSAGE, "G1-DIAG-MESSAGE");
    /// ```
    pub const DIAG_MESSAGE: &str = "G1-DIAG-MESSAGE";
}

/// The schema id written into every serialized [`Report`].
///
/// ```
/// assert_eq!(vivuko_diag::SCHEMA, "vivuko.diag/1");
/// ```
pub const SCHEMA: &str = "vivuko.diag/1";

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

/// A place in a file: a path relative to the workspace root, a 1-based line and a 1-based column.
///
/// ```
/// use vivuko_diag::Span;
///
/// let span = Span::new("Cargo.toml", 4, 1);
/// assert_eq!(span.line, 4);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// Path relative to the workspace root, with `/` separators.
    pub path: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column, counted in characters.
    pub column: usize,
}

impl Span {
    /// Builds a span from a path, a 1-based line and a 1-based column.
    ///
    /// ```
    /// use vivuko_diag::Span;
    ///
    /// assert_eq!(Span::new("a.rs", 1, 2).column, 2);
    /// ```
    #[must_use]
    pub fn new(path: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            path: path.into(),
            line,
            column,
        }
    }
}

/// One problem: a stable code, a severity, a message, an optional place and an optional fix.
///
/// ```
/// use vivuko_diag::{Diagnostic, Severity};
///
/// let diag = Diagnostic::warn("G3-TEST-NAME", "Test name says nothing.");
/// assert_eq!(diag.severity, Severity::Warn);
/// assert!(diag.span.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable code such as `G3-COMMENT` or `S0230`.
    pub code: String,
    /// Whether it blocks.
    pub severity: Severity,
    /// What is wrong, in one sentence.
    pub message: String,
    /// Where it is, when it has a place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// What to do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

impl Diagnostic {
    /// Builds a blocking diagnostic.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Severity};
    ///
    /// assert_eq!(Diagnostic::error("G0-COMPILE", "does not build").severity, Severity::Error);
    /// ```
    #[must_use]
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::with_severity(code, Severity::Error, message)
    }

    /// Builds a non-blocking diagnostic.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Severity};
    ///
    /// assert_eq!(Diagnostic::warn("G3-DUPLICATE", "similar code").severity, Severity::Warn);
    /// ```
    #[must_use]
    pub fn warn(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::with_severity(code, Severity::Warn, message)
    }

    fn with_severity(
        code: impl Into<String>,
        severity: Severity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            severity,
            message: message.into(),
            span: None,
            fix: None,
        }
    }

    /// Attaches the place the problem is at.
    ///
    /// ```
    /// use vivuko_diag::{Diagnostic, Span};
    ///
    /// let diag = Diagnostic::error("G3-COMMENT", "Comment in code.").at(Span::new("a.rs", 2, 1));
    /// assert_eq!(diag.span.map(|span| span.line), Some(2));
    /// ```
    #[must_use]
    pub fn at(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Attaches the fix to apply.
    ///
    /// ```
    /// use vivuko_diag::Diagnostic;
    ///
    /// let diag = Diagnostic::error("G1-FMT", "not formatted").with_fix("run cargo fmt --all");
    /// assert_eq!(diag.fix.as_deref(), Some("run cargo fmt --all"));
    /// ```
    #[must_use]
    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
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
}

/// A list of diagnostics tagged with the [`SCHEMA`] id.
///
/// ```
/// use vivuko_diag::{Diagnostic, Report};
///
/// let mut report = Report::new();
/// report.push(Diagnostic::warn("G3-DUPLICATE", "similar code"));
/// assert!(!report.has_errors());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// report.push(Diagnostic::error("G1-TYPOS", "typo"));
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
    /// report.push(Diagnostic::error("G0-COMPILE", "does not build"));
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
    use super::{Diagnostic, Report, SCHEMA, Severity, Span};

    #[test]
    fn report_round_trips_through_json() {
        let mut report = Report::new();
        report.push(
            Diagnostic::error("G3-COMMENT", "Comment in code.")
                .at(Span::new("src/lib.rs", 3, 5))
                .with_fix("delete it"),
        );
        report.push(Diagnostic::warn("G3-DUPLICATE", "similar code"));

        let json = report.to_json().unwrap();
        let back: Report = serde_json::from_str(&json).unwrap();

        assert_eq!(back, report);
        assert_eq!(back.schema, SCHEMA);
    }

    #[test]
    fn omits_empty_span_and_fix_from_json() {
        let json = serde_json::to_string(&Diagnostic::warn("G3-DUPLICATE", "similar")).unwrap();

        assert_eq!(
            json,
            r#"{"code":"G3-DUPLICATE","severity":"warn","message":"similar"}"#
        );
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
