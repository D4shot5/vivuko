//! Test helpers for the vivuko repository itself.
//!
//! They work only in a checkout of that repository, not in an app: they build the crates and the program from its
//! `crates/` folder, always in the dev profile, also when the tests themselves run in another one.
//!
//! [`compile`] says whether a piece of source compiles against the vivuko crates, [`run`] runs it as a program,
//! and [`FixtureApp`] is a copy of a small app on which a test runs the real `vivuko` program.
//!
//! ```
//! let compiled = vivuko_testing::compile("pub fn count() -> u32 { \"three\" }")?;
//! assert_eq!(compiled.code(), Some("E0308"));
//! # Ok::<(), vivuko_diag::Error>(())
//! ```

#[cfg(test)]
use vivuko as _;

mod app;
mod build;
mod failure;
mod folder;
mod probe;
mod process;

pub use app::{FixtureApp, Run};
pub use probe::{Compiled, compile, run};
