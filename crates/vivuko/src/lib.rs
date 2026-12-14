//! `vivuko`: the full-stack Rust framework where agents are first-class users,
//! as builders and as callers.
//!
//! This is the facade crate. In v0.0 it only re-exports the diagnostics format;
//! the server core lands in v0.1.
//!
//! ```
//! let report = vivuko::diag::Report::new();
//! assert_eq!(report.schema, vivuko::diag::SCHEMA);
//! ```

pub use vivuko_diag as diag;
