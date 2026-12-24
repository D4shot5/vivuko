//! `cargo xtask`: repository tasks that run before the `vivuko` CLI exists.

mod adr;
mod ast_grep;
mod bugs;
mod config_comment;
mod diag_registry;
mod guard;
mod output;
mod rules;
mod skills;
mod tasks;
mod tool;
mod tools;
mod unsafety;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use guard::{Format, Mode};

const USAGE: &str = "usage: cargo xtask guard [--fast | --full] [--json]
       cargo xtask unsafe [--update] [--json]
       cargo xtask tools [--json | --install-spec [TOOL...] | --nightly]
       cargo xtask plan-check [--json | --tests]
       cargo xtask diag-registry
       cargo xtask bug new \"<title>\" --found-by <dogfood|user|audit|eval> --class <kebab-case>
                           --layer <types|lint|unit|property|scenario|e2e|review> [--found-in X.Y.Z]";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Guard(Mode, Format),
    Unsafe(unsafety::Action, Format),
    Tools(tools::Action),
    PlanCheck(tasks::Action),
    DiagRegistry,
    BugNew(bugs::NewBug),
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
        Command::Tools(action) => tools::run(&root, action),
        Command::PlanCheck(action) => tasks::run(&root, action),
        Command::DiagRegistry => {
            diag_registry::print(&root, &mut io::stdout().lock(), &mut io::stderr().lock())
        }
        Command::BugNew(request) => bugs::new(&root, &request),
    }
}

fn parse(args: &[String]) -> Option<Command> {
    let (command, flags) = args.split_first()?;
    match command.as_str() {
        "guard" => parse_guard(flags),
        "unsafe" => parse_unsafe(flags),
        "tools" => parse_tools(flags).map(Command::Tools),
        "plan-check" => parse_plan_check(flags).map(Command::PlanCheck),
        "diag-registry" => flags.is_empty().then_some(Command::DiagRegistry),
        "bug" => parse_bug(flags).map(Command::BugNew),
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

fn parse_tools(flags: &[String]) -> Option<tools::Action> {
    match flags.split_first() {
        None => Some(tools::Action::Check(Format::Human)),
        Some((flag, rest)) => match (flag.as_str(), rest.is_empty()) {
            ("--json", true) => Some(tools::Action::Check(Format::Json)),
            ("--nightly", true) => Some(tools::Action::Nightly),
            ("--install-spec", _) if rest.iter().all(|name| !name.starts_with('-')) => {
                Some(tools::Action::InstallSpec(rest.to_vec()))
            }
            _ => None,
        },
    }
}

fn parse_plan_check(flags: &[String]) -> Option<tasks::Action> {
    match flags {
        [] => Some(tasks::Action::Check(Format::Human)),
        [flag] if flag == "--json" => Some(tasks::Action::Check(Format::Json)),
        [flag] if flag == "--tests" => Some(tasks::Action::Tests),
        _ => None,
    }
}

fn parse_bug(args: &[String]) -> Option<bugs::NewBug> {
    let (action, rest) = args.split_first()?;
    let (title, mut flags) = rest.split_first()?;
    if action != "new" || title.starts_with('-') {
        return None;
    }
    let mut found_by = None;
    let mut class = None;
    let mut layer = None;
    let mut found_in = None;
    while let Some((flag, tail)) = flags.split_first() {
        let (value, tail) = tail.split_first()?;
        let slot = match flag.as_str() {
            "--found-by" => &mut found_by,
            "--class" => &mut class,
            "--layer" => &mut layer,
            "--found-in" => &mut found_in,
            _ => return None,
        };
        if slot.replace(value.clone()).is_some() {
            return None;
        }
        flags = tail;
    }
    Some(bugs::NewBug {
        title: title.clone(),
        found_by: found_by?,
        class: class?,
        layer: layer?,
        found_in,
    })
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map_or_else(|| manifest_dir.to_path_buf(), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::{Command, Format, Mode, bugs::NewBug, parse, tasks, tools, unsafety::Action};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn bug_new_takes_a_title_and_flags_in_any_order() {
        assert_eq!(
            parse(&args(&[
                "bug",
                "new",
                "double submit",
                "--layer",
                "scenario",
                "--class",
                "idempotency",
                "--found-by",
                "dogfood",
            ])),
            Some(Command::BugNew(NewBug {
                title: "double submit".to_owned(),
                found_by: "dogfood".to_owned(),
                class: "idempotency".to_owned(),
                layer: "scenario".to_owned(),
                found_in: None,
            }))
        );
    }

    #[test]
    fn bug_new_rejects_missing_repeated_or_unknown_flags() {
        let base = [
            "bug",
            "new",
            "t",
            "--found-by",
            "user",
            "--class",
            "routing",
        ];
        let with = |extra: &[&str]| parse(&args(&[&base[..], extra].concat()));

        assert_eq!(with(&[]), None);
        assert_eq!(with(&["--layer", "unit", "--layer", "lint"]), None);
        assert_eq!(with(&["--layer", "unit", "--severity", "high"]), None);
        assert_eq!(with(&["--layer"]), None);
        assert!(with(&["--layer", "unit", "--found-in", "0.1.0"]).is_some());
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
    fn tools_parses_check_install_spec_and_nightly() {
        assert_eq!(
            parse(&args(&["tools"])),
            Some(Command::Tools(tools::Action::Check(Format::Human)))
        );
        assert_eq!(
            parse(&args(&["tools", "--install-spec", "cargo-nextest"])),
            Some(Command::Tools(tools::Action::InstallSpec(vec![
                "cargo-nextest".to_owned()
            ])))
        );
        assert_eq!(
            parse(&args(&["tools", "--nightly"])),
            Some(Command::Tools(tools::Action::Nightly))
        );
        assert_eq!(parse(&args(&["tools", "--nightly", "x"])), None);
        assert_eq!(parse(&args(&["tools", "--install-spec", "--json"])), None);
    }

    #[test]
    fn plan_check_takes_json_or_tests_but_not_both() {
        assert_eq!(
            parse(&args(&["plan-check"])),
            Some(Command::PlanCheck(tasks::Action::Check(Format::Human)))
        );
        assert_eq!(
            parse(&args(&["plan-check", "--json"])),
            Some(Command::PlanCheck(tasks::Action::Check(Format::Json)))
        );
        assert_eq!(
            parse(&args(&["plan-check", "--tests"])),
            Some(Command::PlanCheck(tasks::Action::Tests))
        );
        assert_eq!(parse(&args(&["plan-check", "--tests", "--json"])), None);
        assert_eq!(parse(&args(&["plan-check", "--fast"])), None);
    }

    #[test]
    fn diag_registry_takes_no_flags() {
        assert_eq!(
            parse(&args(&["diag-registry"])),
            Some(Command::DiagRegistry)
        );
        assert_eq!(parse(&args(&["diag-registry", "--json"])), None);
        assert_eq!(parse(&args(&["diag-registry", "--write"])), None);
    }

    #[test]
    fn rejects_unknown_commands_and_flags() {
        assert_eq!(parse(&args(&[])), None);
        assert_eq!(parse(&args(&["build"])), None);
        assert_eq!(parse(&args(&["guard", "--quick"])), None);
        assert_eq!(parse(&args(&["unsafe", "--full"])), None);
    }
}
