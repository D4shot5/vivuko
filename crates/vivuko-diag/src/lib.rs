//! Diagnostics in the `vivuko.diag/1` format.
//!
//! Every vivuko tool (guard, checker, CLI) reports problems as a [`Report`]
//! of [`Diagnostic`] values, so agents and humans read one shape everywhere.
//!
//! ```
//! use vivuko_diag::{Diagnostic, Location, Report};
//!
//! let mut report = Report::new();
//! report.push(
//!     Diagnostic::error("G3-COMMENT", "Comment in code.")
//!         .at(Location::new("src/lib.rs", 3, 5))
//!         .with_fix("delete it; encode the meaning in a name, a type or a test"),
//! );
//! assert!(report.has_errors());
//! assert_eq!(report.count_errors(), 1);
//! ```
//!
//! It also holds the code registry: the format ([`Entry`], one TOML file per code under
//! `crates/vivuko-diag/codes/`), the entries themselves ([`registry`], [`entry`]) and [`emit`],
//! which completes a diagnostic from the entry of its code. The framework [`Error`] carries a registry code.

mod diagnostic;
mod emitter;
mod error;
mod registry;

pub use diagnostic::{
    Confidence, Diagnostic, Edit, Fix, FixKind, Link, Location, Report, Severity, ToolCause,
};
pub use emitter::{emit, entry, registry};
pub use error::{BoxError, Error, Result, Status, forbidden, not_found};
pub use registry::{Cause, Entry, Family, ForbiddenFix, Kind, VAGUE_PHRASES, vague_wording};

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

    /// `G1-DIAG-ENTRY`: a registry entry is malformed, or a code has none.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::codes::DIAG_ENTRY, "G1-DIAG-ENTRY");
    /// ```
    pub const DIAG_ENTRY: &str = "G1-DIAG-ENTRY";

    /// `G1-DIAG-MESSAGE`: registry wording names no item and no observed value, or a diagnostic has a blank message or no evidence.
    ///
    /// ```
    /// assert_eq!(vivuko_diag::codes::DIAG_MESSAGE, "G1-DIAG-MESSAGE");
    /// ```
    pub const DIAG_MESSAGE: &str = "G1-DIAG-MESSAGE";
}

/// The schema id written into every serialized [`Report`] and standalone [`Diagnostic`].
///
/// ```
/// assert_eq!(vivuko_diag::SCHEMA, "vivuko.diag/1");
/// ```
pub const SCHEMA: &str = "vivuko.diag/1";
