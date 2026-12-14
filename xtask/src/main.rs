//! `cargo xtask`: repository tasks that run before the `vivuko` CLI exists.

mod ast_grep;
mod config_comment;
mod guard;
mod output;
mod tool;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use guard::{Format, Mode};

const USAGE: &str = "usage: cargo xtask guard [--fast | --full] [--json]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((mode, format)) = parse(&args) else {
        let mut stderr = io::stderr().lock();
        if writeln!(stderr, "{USAGE}").is_err() {
            return ExitCode::from(3);
        }
        return ExitCode::from(2);
    };
    guard::run(&workspace_root(), mode, format)
}

fn parse(args: &[String]) -> Option<(Mode, Format)> {
    let (command, flags) = args.split_first()?;
    if command != "guard" {
        return None;
    }
    let mut mode = Mode::Fast;
    let mut format = Format::Human;
    for flag in flags {
        match flag.as_str() {
            "--fast" => mode = Mode::Fast,
            "--full" => mode = Mode::Full,
            "--json" => format = Format::Json,
            _ => return None,
        }
    }
    Some((mode, format))
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map_or_else(|| manifest_dir.to_path_buf(), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::{Format, Mode, parse};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn guard_defaults_to_fast_human_output() {
        assert_eq!(parse(&args(&["guard"])), Some((Mode::Fast, Format::Human)));
    }

    #[test]
    fn guard_accepts_full_and_json_in_any_order() {
        assert_eq!(
            parse(&args(&["guard", "--json", "--full"])),
            Some((Mode::Full, Format::Json))
        );
    }

    #[test]
    fn rejects_unknown_commands_and_flags() {
        assert_eq!(parse(&args(&[])), None);
        assert_eq!(parse(&args(&["build"])), None);
        assert_eq!(parse(&args(&["guard", "--quick"])), None);
    }
}
