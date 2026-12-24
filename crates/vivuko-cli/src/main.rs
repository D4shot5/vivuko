//! The `vivuko` program: hands its arguments to [`vivuko_cli::Cli`] and ends with the exit code it gives back.

use std::io;
use std::process::ExitCode;

use serde_json as _;
use vivuko_cli::Cli;
use vivuko_diag as _;

#[cfg(test)]
use vivuko as _;
#[cfg(test)]
use vivuko_testing as _;

const TOOL_FAILED: u8 = 3;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = Cli::new().run(&args, &mut io::stdout(), &mut io::stderr());
    ExitCode::from(u8::try_from(code).unwrap_or(TOOL_FAILED))
}
