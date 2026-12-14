//! `cargo xtask`: repository tasks that run before the `vivuko` CLI exists.

mod ast_grep;
mod config_comment;
mod guard;
mod output;
mod tool;
mod unsafety;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use guard::{Format, Mode};

const USAGE: &str = "usage: cargo xtask guard [--fast | --full] [--json]
       cargo xtask unsafe [--update] [--json]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Guard(Mode, Format),
    Unsafe(unsafety::Action, Format),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = parse(&args) else {
        let mut stderr = io::stderr().lock();
        if writeln!(stderr, "{USAGE}").is_err() {
            return ExitCode::from(3);
        }
        return ExitCode::from(2);
    };
    let root = workspace_root();
    match command {
        Command::Guard(mode, format) => guard::run(&root, mode, format),
        Command::Unsafe(action, format) => unsafety::run(&root, action, format),
    }
}

fn parse(args: &[String]) -> Option<Command> {
    let (command, flags) = args.split_first()?;
    match command.as_str() {
        "guard" => parse_guard(flags),
        "unsafe" => parse_unsafe(flags),
        _ => None,
    }
}

fn parse_guard(flags: &[String]) -> Option<Command> {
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
    Some(Command::Guard(mode, format))
}

fn parse_unsafe(flags: &[String]) -> Option<Command> {
    let mut action = unsafety::Action::Check;
    let mut format = Format::Human;
    for flag in flags {
        match flag.as_str() {
            "--update" => action = unsafety::Action::Update,
            "--json" => format = Format::Json,
            _ => return None,
        }
    }
    Some(Command::Unsafe(action, format))
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map_or_else(|| manifest_dir.to_path_buf(), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::{Command, Format, Mode, parse, unsafety::Action};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn guard_defaults_to_fast_human_output() {
        assert_eq!(
            parse(&args(&["guard"])),
            Some(Command::Guard(Mode::Fast, Format::Human))
        );
    }

    #[test]
    fn guard_accepts_full_and_json_in_any_order() {
        assert_eq!(
            parse(&args(&["guard", "--json", "--full"])),
            Some(Command::Guard(Mode::Full, Format::Json))
        );
    }

    #[test]
    fn unsafe_defaults_to_check_and_accepts_update() {
        assert_eq!(
            parse(&args(&["unsafe"])),
            Some(Command::Unsafe(Action::Check, Format::Human))
        );
        assert_eq!(
            parse(&args(&["unsafe", "--update", "--json"])),
            Some(Command::Unsafe(Action::Update, Format::Json))
        );
    }

    #[test]
    fn rejects_unknown_commands_and_flags() {
        assert_eq!(parse(&args(&[])), None);
        assert_eq!(parse(&args(&["build"])), None);
        assert_eq!(parse(&args(&["guard", "--quick"])), None);
        assert_eq!(parse(&args(&["unsafe", "--full"])), None);
    }
}
