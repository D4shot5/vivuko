//! `vivuko`: the agent-first, full-stack Rust web framework. Agents build the app
//! and call it, through MCP, tools and skills.
//!
//! This is the facade crate. In v0.0 it re-exports the diagnostics format and
//! the error values handlers return; the server core lands in v0.1.
//!
//! ```
//! fn find(id: u32) -> vivuko::Result<u32> {
//!     (id != 0).then_some(id).ok_or_else(vivuko::not_found)
//! }
//! let error = find(0).unwrap_err();
//! assert_eq!(error.code(), "R1401");
//! assert_eq!(error.status(), vivuko::Status::NOT_FOUND);
//! assert_eq!(vivuko::diag::Report::new().schema, vivuko::diag::SCHEMA);
//! ```

mod redirect;

pub use redirect::{Redirect, redirect};
pub use vivuko_diag as diag;
pub use vivuko_diag::{Error, Result, Status, forbidden, not_found};
