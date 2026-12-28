use std::io;
use std::path::Path;

use vivuko_diag::Error;

const TEST_TOOL: &str = "G8-TEST-TOOL";

pub(crate) fn failed(message: impl Into<String>) -> Error {
    Error::new(TEST_TOOL, message)
}

pub(crate) fn cannot(action: &str, path: &Path, error: &io::Error) -> Error {
    failed(format!("cannot {action} {}: {error}", path.display()))
}
