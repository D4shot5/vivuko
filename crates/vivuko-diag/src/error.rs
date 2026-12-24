use std::error::Error as StdError;
use std::fmt;

use crate::{Diagnostic, Link, codes};

/// Any error that can be the `source` of an [`Error`].
pub type BoxError = Box<dyn StdError + Send + Sync + 'static>;

/// `Result` with [`Error`] as the default error type.
///
/// ```
/// fn find(id: u32) -> vivuko_diag::Result<u32> {
///     if id == 0 { Err(vivuko_diag::not_found()) } else { Ok(id) }
/// }
/// assert_eq!(find(7).ok(), Some(7));
/// assert!(find(0).is_err());
/// ```
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An HTTP status code, always in `100..=599`.
///
/// ```
/// use vivuko_diag::Status;
///
/// assert_eq!(Status::NOT_FOUND.as_u16(), 404);
/// assert_eq!(Status::new(418).map(Status::as_u16), Some(418));
/// assert_eq!(Status::new(42), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Status(u16);

impl Status {
    /// `303 See Other`: the redirect after a form or action.
    pub const SEE_OTHER: Self = Self(303);
    /// `403 Forbidden`.
    pub const FORBIDDEN: Self = Self(403);
    /// `404 Not Found`.
    pub const NOT_FOUND: Self = Self(404);
    /// `500 Internal Server Error`: the status of an [`Error`] that sets none.
    pub const INTERNAL_SERVER_ERROR: Self = Self(500);

    /// The status for `code`, or `None` outside `100..=599`.
    ///
    /// ```
    /// use vivuko_diag::Status;
    ///
    /// assert_eq!(Status::new(303), Some(Status::SEE_OTHER));
    /// assert_eq!(Status::new(600), None);
    /// ```
    #[must_use]
    pub const fn new(code: u16) -> Option<Self> {
        if code >= 100 && code <= 599 {
            Some(Self(code))
        } else {
            None
        }
    }

    /// The numeric code.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::Status::FORBIDDEN.as_u16(), 403);
    /// ```
    #[must_use]
    pub const fn as_u16(self) -> u16 {
        self.0
    }
}

impl fmt::Display for Status {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// The framework error: a registry code, an HTTP status, a message and the error that caused it.
///
/// Every boundary keeps the `source`, so a timeout arrives with what caused it ([`Error::chain`]).
///
/// ```
/// use vivuko_diag::{Error, Status};
///
/// let error = Error::new("R2101", "waited 9.8s for a db connection (pool 10/10 busy)")
///     .with_source("acquire_timeout = 10s elapsed");
/// assert_eq!(error.code(), "R2101");
/// assert_eq!(error.status(), Status::INTERNAL_SERVER_ERROR);
/// assert_eq!(error.chain().count(), 2);
/// assert_eq!(error.to_string(), "R2101: waited 9.8s for a db connection (pool 10/10 busy)");
/// ```
#[derive(Debug)]
pub struct Error {
    code: &'static str,
    status: Status,
    message: String,
    source: Option<BoxError>,
}

impl Error {
    /// An error with a registry code and a message; the status is `500` until [`Error::with_status`].
    ///
    /// ```
    /// let error = vivuko_diag::Error::new("R1001", "GET /posts/42 exceeded 10s");
    /// assert_eq!(error.message(), "GET /posts/42 exceeded 10s");
    /// ```
    #[must_use]
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            status: Status::INTERNAL_SERVER_ERROR,
            message: message.into(),
            source: None,
        }
    }

    /// Sets the HTTP status the error answers with.
    ///
    /// ```
    /// use vivuko_diag::{Error, Status};
    ///
    /// let error = Error::new("R3001", "user 7 lacks posts:write").with_status(Status::FORBIDDEN);
    /// assert_eq!(error.status().as_u16(), 403);
    /// ```
    #[must_use]
    pub fn with_status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    /// Records the error that caused this one.
    ///
    /// ```
    /// use std::error::Error as _;
    ///
    /// let io = std::io::Error::other("disk quota exceeded on /var/lib/pg");
    /// let error = vivuko_diag::Error::new("R2101", "no db connection").with_source(io);
    /// assert_eq!(error.source().map(ToString::to_string).as_deref(), Some("disk quota exceeded on /var/lib/pg"));
    /// ```
    #[must_use]
    pub fn with_source(mut self, source: impl Into<BoxError>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// The registry code, such as `R1401`.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::not_found().code(), "R1401");
    /// ```
    #[must_use]
    pub fn code(&self) -> &'static str {
        self.code
    }

    /// The HTTP status the error answers with.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::forbidden().status(), vivuko_diag::Status::FORBIDDEN);
    /// ```
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// The message, without the code.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::Error::new("R1001", "GET / exceeded 10s").message(), "GET / exceeded 10s");
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// This error, then each `source` in turn down to the root.
    ///
    /// ```
    /// let error = vivuko_diag::Error::new("R1001", "GET / exceeded 10s")
    ///     .with_source(vivuko_diag::Error::new("R2101", "pool 10/10 busy"));
    /// let chain: Vec<String> = error.chain().map(ToString::to_string).collect();
    /// assert_eq!(chain, ["R1001: GET / exceeded 10s", "R2101: pool 10/10 busy"]);
    /// ```
    pub fn chain(&self) -> impl Iterator<Item = &(dyn StdError + 'static)> {
        let first: &(dyn StdError + 'static) = self;
        std::iter::successors(Some(first), |&error| error.source())
    }

    /// The error as a `vivuko.diag/1` diagnostic: its code and message, its status as the evidence `status`, and
    /// the `chain` down to the root when it has a source. The rest comes from the registry ([`emit`](crate::emit)).
    ///
    /// ```
    /// let diagnostic = vivuko_diag::not_found().with_source("no row in posts with id = 42").to_diagnostic();
    /// assert_eq!(diagnostic.code, "R1401");
    /// assert_eq!(diagnostic.message, "the requested resource does not exist");
    /// assert_eq!(diagnostic.evidence["status"], 404);
    /// let chain: Vec<_> = diagnostic.chain.iter().map(|link| (link.code.as_deref(), link.message.as_str())).collect();
    /// assert_eq!(chain, [
    ///     (Some("R1401"), "the requested resource does not exist"),
    ///     (None, "no row in posts with id = 42"),
    /// ]);
    /// ```
    #[must_use]
    pub fn to_diagnostic(&self) -> Diagnostic {
        let mut diagnostic = Diagnostic::error(self.code, self.message.clone())
            .with_evidence("status", self.status.as_u16());
        if self.source.is_some() {
            diagnostic.chain = self.chain().map(link).collect();
        }
        diagnostic
    }
}

fn link(error: &(dyn StdError + 'static)) -> Link {
    match error.downcast_ref::<Error>() {
        Some(framework) => Link {
            code: Some(framework.code.to_owned()),
            kind: None,
            message: framework.message.clone(),
            location: None,
        },
        None => Link::new(error.to_string()),
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source.as_deref().map(|source| {
            let source: &(dyn StdError + 'static) = source;
            source
        })
    }
}

/// The resource the request names does not exist: `R1401`, `404`.
///
/// A value, not a panic: return it with `?` or `ok_or_else`.
///
/// ```
/// fn load(found: Option<&str>) -> vivuko_diag::Result<&str> {
///     found.ok_or_else(vivuko_diag::not_found)
/// }
/// assert_eq!(load(None).map_err(|error| error.status().as_u16()), Err(404));
/// ```
#[must_use]
pub fn not_found() -> Error {
    Error::new(codes::NOT_FOUND, "the requested resource does not exist")
        .with_status(Status::NOT_FOUND)
}

/// The actor lacks the permission the action requires: `R3001`, `403`.
///
/// ```
/// let error = vivuko_diag::forbidden();
/// assert_eq!((error.code(), error.status().as_u16()), ("R3001", 403));
/// ```
#[must_use]
pub fn forbidden() -> Error {
    Error::new(
        codes::FORBIDDEN,
        "the actor lacks the permission this action requires",
    )
    .with_status(Status::FORBIDDEN)
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::{Error, Status, forbidden, not_found};
    use crate::{Family, Severity, codes, vague_wording};

    #[test]
    fn helpers_carry_runtime_codes_and_statuses() {
        let missing = not_found();
        let denied = forbidden();

        assert_eq!(
            (missing.code(), missing.status()),
            (codes::NOT_FOUND, Status::NOT_FOUND)
        );
        assert_eq!(
            (denied.code(), denied.status()),
            (codes::FORBIDDEN, Status::FORBIDDEN)
        );
        assert_eq!(Family::of(missing.code()), Some(Family::Runtime));
        assert_eq!(Family::of(denied.code()), Some(Family::Runtime));
    }

    #[test]
    fn helper_messages_pass_the_message_lint() {
        for error in [not_found(), forbidden()] {
            assert_eq!(vague_wording(error.message()), None, "{error}");
        }
    }

    #[test]
    fn chain_walks_nested_sources_to_the_root() {
        let root = std::io::Error::other("connection refused by 10.0.0.5:5432");
        let error = Error::new("R1001", "GET /posts/42 exceeded 10s")
            .with_source(Error::new("R2101", "pool 10/10 busy").with_source(root));

        let chain: Vec<String> = error.chain().map(ToString::to_string).collect();

        assert_eq!(
            chain,
            [
                "R1001: GET /posts/42 exceeded 10s",
                "R2101: pool 10/10 busy",
                "connection refused by 10.0.0.5:5432",
            ]
        );
        assert!(error.source().is_some());
    }

    #[test]
    fn diagnostic_chain_names_framework_codes_and_foreign_errors() {
        let diagnostic = Error::new("R1001", "GET /posts/42 exceeded 10s")
            .with_source(
                Error::new("R2101", "pool 10/10 busy")
                    .with_source("connection refused by 10.0.0.5:5432"),
            )
            .to_diagnostic();

        let chain: Vec<(Option<&str>, &str)> = diagnostic
            .chain
            .iter()
            .map(|link| (link.code.as_deref(), link.message.as_str()))
            .collect();

        assert_eq!(diagnostic.code, "R1001");
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.message, "GET /posts/42 exceeded 10s");
        assert_eq!(
            chain,
            [
                (Some("R1001"), "GET /posts/42 exceeded 10s"),
                (Some("R2101"), "pool 10/10 busy"),
                (None, "connection refused by 10.0.0.5:5432"),
            ]
        );
    }

    #[test]
    fn error_without_source_has_no_chain() {
        let error = Error::new("R1001", "GET / exceeded 10s");

        assert_eq!(error.chain().count(), 1);
        assert!(error.source().is_none());
        assert_eq!(error.to_diagnostic().chain, Vec::new());
    }

    #[test]
    fn diagnostic_records_the_status_as_evidence() {
        let unset = Error::new("R1001", "GET / exceeded 10s").to_diagnostic();
        let denied = forbidden().to_diagnostic();

        assert_eq!(
            serde_json::Value::Object(unset.evidence),
            serde_json::json!({ "status": 500 })
        );
        assert_eq!(
            serde_json::Value::Object(denied.evidence),
            serde_json::json!({ "status": 403 })
        );
    }

    #[test]
    fn status_accepts_only_http_range() {
        assert_eq!(Status::new(99), None);
        assert_eq!(Status::new(100).map(Status::as_u16), Some(100));
        assert_eq!(Status::new(599).map(Status::as_u16), Some(599));
        assert_eq!(Status::new(600), None);
        assert_eq!(Status::SEE_OTHER.to_string(), "303");
    }
}
