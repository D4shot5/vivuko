//! The `vivuko` command line.
//!
//! Every command prints text for people, or one JSON document with `--json`, and ends with the same exit code either
//! way: 0 no errors, 1 errors found, 2 wrong usage, 3 the tool itself failed.
//!
//! ```
//! use serde_json::json;
//! use vivuko_cli::{Answer, Cli};
//!
//! let cli = Cli::new().command("count", |_| Ok(Answer::data(json!({ "posts": 3 }), "3 posts")));
//! let (mut out, mut err) = (Vec::new(), Vec::new());
//!
//! assert_eq!(cli.run(&["count", "--json"], &mut out, &mut err), 0);
//! assert_eq!(out, b"{\"posts\":3}\n");
//! ```

#[cfg(test)]
use vivuko as _;
#[cfg(test)]
use vivuko_testing as _;

mod answer;
mod text;

use std::io::{self, Write};

pub use answer::Answer;
use serde_json::{Value, json};
use vivuko_diag::Result;

const OK: i32 = 0;
const ERRORS_FOUND: i32 = 1;
const WRONG_USAGE: i32 = 2;
const TOOL_FAILED: i32 = 3;

const EXIT_CODES: [(i32, &str); 4] = [
    (OK, "no errors"),
    (ERRORS_FOUND, "errors found"),
    (WRONG_USAGE, "wrong usage"),
    (TOOL_FAILED, "the tool itself failed"),
];

const JSON: &str = "--json";
const END_OF_FLAGS: &str = "--";
const HELP: [&str; 2] = ["--help", "-h"];

const USAGE: &str = "vivuko <command> [--json]";
const FLAGS: &str = "--json  print one JSON document instead of text
--help  print this text";

type Action = fn(&[String]) -> Result<Answer>;

/// The commands of a program, with one output format and one set of exit codes for all of them.
///
/// ```
/// use vivuko_cli::Cli;
/// use vivuko_diag::Report;
///
/// let cli = Cli::new().command("check", |_| Ok(Report::new().into()));
/// assert_eq!(cli.run(&["check"], &mut Vec::new(), &mut Vec::new()), 0);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Cli {
    commands: Vec<(&'static str, Action)>,
}

impl Cli {
    /// A command line without commands.
    ///
    /// ```
    /// let cli = vivuko_cli::Cli::new();
    /// assert_eq!(cli.run(&["check"], &mut Vec::new(), &mut Vec::new()), 2);
    /// ```
    #[must_use]
    pub fn new() -> Cli {
        Self::default()
    }

    /// Adds a command. `run` gets the arguments after the name, without `--json` and without the first `--`.
    ///
    /// A command with the same name is replaced. A name that starts with `-` could never run, because it reads as a
    /// flag, so it is ignored: the command is not added.
    ///
    /// ```
    /// use serde_json::json;
    /// use vivuko_cli::{Answer, Cli};
    ///
    /// let cli = Cli::new().command("echo", |args| Ok(Answer::data(json!(args), &args.join(" "))));
    /// let mut out = Vec::new();
    /// cli.run(&["echo", "a", "b"], &mut out, &mut Vec::new());
    /// assert_eq!(out, b"a b\n");
    /// ```
    #[must_use]
    pub fn command(mut self, name: &'static str, run: fn(&[String]) -> Result<Answer>) -> Cli {
        if name.starts_with('-') {
            return self;
        }
        match self.commands.iter_mut().find(|(known, _)| *known == name) {
            Some((_, action)) => *action = run,
            None => self.commands.push((name, run)),
        }
        self
    }

    /// Runs the command that `args` names, writes its answer and gives back the exit code.
    ///
    /// Answers go to `out`. Wrong usage goes to `err`, and so does a failure of the tool itself unless `--json` asks
    /// for it as a report on `out`. An answer that can't be written is a failure of the tool, told in one line on `err`.
    ///
    /// After `--` nothing is a flag: `echo -- --json` gives `echo` the argument `--json` and prints text.
    /// `--help --json` prints the usage, the names of the commands and the exit codes as one JSON document.
    ///
    /// ```
    /// use vivuko_cli::Cli;
    /// use vivuko_diag::Error;
    ///
    /// let cli = Cli::new().command("ping", |_| Err(Error::new("R2101", "no answer from 127.0.0.1:5432")));
    /// let (mut out, mut err) = (Vec::new(), Vec::new());
    /// assert_eq!(cli.run(&["ping"], &mut out, &mut err), 3);
    /// assert!(out.is_empty());
    /// assert_eq!(err, b"error[R2101]: no answer from 127.0.0.1:5432\n");
    /// ```
    pub fn run(&self, args: &[&str], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
        self.answer(args, out, err).unwrap_or_else(|error| {
            drop(print(err, &format!("cannot write the answer: {error}")));
            TOOL_FAILED
        })
    }

    fn answer(&self, args: &[&str], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<i32> {
        let mut parts = args.splitn(2, |word| *word == END_OF_FLAGS);
        let before = parts.next().unwrap_or_default();
        let after = parts.next().unwrap_or_default();
        let as_json = before.contains(&JSON);
        let wants_help = before.iter().any(|word| HELP.contains(word));
        let starts_with_help = before
            .iter()
            .find(|word| **word != JSON)
            .is_some_and(|word| HELP.contains(word));
        if starts_with_help {
            return self.print_help(as_json, out);
        }
        let words: Vec<String> = before
            .iter()
            .filter(|word| **word != JSON)
            .chain(after)
            .map(|word| (*word).to_owned())
            .collect();
        let Some((name, rest)) = words.split_first() else {
            return Ok(self.refuse("no command given", err));
        };
        match self.commands.iter().find(|(known, _)| known == name) {
            None => Ok(self.refuse(&format!("unknown command {name:?}"), err)),
            Some(_) if wants_help => self.print_help(as_json, out),
            Some((_, action)) => match action(rest) {
                Ok(answer) => {
                    print(out, &answer.render(as_json)?)?;
                    Ok(if answer.has_errors() {
                        ERRORS_FOUND
                    } else {
                        OK
                    })
                }
                Err(error) => {
                    let diagnostic = error.to_diagnostic();
                    if as_json {
                        print(out, &answer::failure(diagnostic).render(as_json)?)?;
                    } else {
                        print(err, &text::diagnostic(&diagnostic))?;
                    }
                    Ok(TOOL_FAILED)
                }
            },
        }
    }

    fn refuse(&self, reason: &str, err: &mut dyn Write) -> i32 {
        drop(print(err, &format!("{reason}\n\n{}", self.help())));
        WRONG_USAGE
    }

    fn print_help(&self, as_json: bool, out: &mut dyn Write) -> io::Result<i32> {
        let help = if as_json {
            self.help_as_json().to_string()
        } else {
            self.help()
        };
        print(out, &help).map(|()| OK)
    }

    fn help_as_json(&self) -> Value {
        let commands: Vec<&str> = self.commands.iter().map(|(name, _)| *name).collect();
        let exit_codes: Value = EXIT_CODES
            .iter()
            .map(|(code, meaning)| (code.to_string(), Value::from(*meaning)))
            .collect();
        json!({ "usage": USAGE, "commands": commands, "exit_codes": exit_codes })
    }

    fn help(&self) -> String {
        let exit_codes = EXIT_CODES
            .map(|(code, meaning)| format!("{code} {meaning}"))
            .join(", ");
        let mut help =
            format!("usage: {USAGE}\n\n{FLAGS}\n\nexit codes: {exit_codes}\n\ncommands:");
        if self.commands.is_empty() {
            help.push_str(" none in this version");
        }
        for (name, _) in &self.commands {
            help.push_str("\n  ");
            help.push_str(name);
        }
        help
    }
}

fn print(to: &mut dyn Write, text: &str) -> io::Result<()> {
    writeln!(to, "{}", text.trim_end_matches('\n'))?;
    to.flush()
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};

    use serde_json::{Value, json};

    use super::{Answer, Cli};

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn cli() -> Cli {
        Cli::new()
            .command("echo", |args| {
                Ok(Answer::data(json!(args), &args.join(" ")))
            })
            .command("status", |_| {
                Ok(Answer::data(json!({ "broken": ["check"] }), "check is broken").with_errors())
            })
    }

    fn run(args: &[&str]) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = cli().run(args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn a_command_gets_its_arguments_without_the_json_flag_wherever_it_stands() {
        for args in [
            ["echo", "--json", "a"],
            ["echo", "a", "--json"],
            ["--json", "echo", "a"],
        ] {
            assert_eq!(run(&args), (0, "[\"a\"]\n".to_owned(), String::new()));
        }
    }

    #[test]
    fn data_that_tells_of_errors_ends_with_exit_code_1() {
        assert_eq!(run(&["status"]).0, 1);
        assert_eq!(
            run(&["status", "--json"]),
            (1, "{\"broken\":[\"check\"]}\n".to_owned(), String::new())
        );
    }

    #[test]
    fn asking_for_help_never_runs_the_command() {
        for args in [
            &["--help"][..],
            &["-h"],
            &["status", "--help"],
            &["echo", "a", "-h"],
        ] {
            let (code, out, err) = run(args);
            assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
            assert!(
                out.contains("--json") && out.contains("\n  status"),
                "{out}"
            );
        }
        assert_eq!(run(&["no-such-command", "--help"]).0, 2);
    }

    #[test]
    fn an_answer_that_cannot_be_written_is_a_failure_of_the_tool() {
        assert_eq!(cli().run(&["echo"], &mut Closed, &mut Vec::new()), 3);
    }

    #[test]
    fn an_answer_that_cannot_be_written_is_told_in_one_line_on_stderr() {
        let mut err = Vec::new();
        assert_eq!(cli().run(&["echo", "a"], &mut Closed, &mut err), 3);

        let err = String::from_utf8(err).unwrap();
        assert!(err.starts_with("cannot write the answer: "), "{err}");
        assert_eq!(err.lines().count(), 1, "{err}");
    }

    #[test]
    fn wrong_usage_ends_with_exit_code_2_also_when_nobody_can_read_why() {
        for args in [&["no-such-command"][..], &[]] {
            assert_eq!(cli().run(args, &mut Vec::new(), &mut Closed), 2, "{args:?}");
        }
    }

    #[test]
    fn a_command_added_again_replaces_the_one_with_the_same_name() {
        let cli = cli().command("echo", |_| Ok(Answer::data(json!(2), "the second")));
        let mut out = Vec::new();
        assert_eq!(cli.run(&["echo"], &mut out, &mut Vec::new()), 0);
        assert_eq!(out, b"the second\n");

        let mut help = Vec::new();
        cli.run(&["--help"], &mut help, &mut Vec::new());
        let help = String::from_utf8(help).unwrap();
        assert_eq!(help.matches("\n  echo").count(), 1, "{help}");
    }

    #[test]
    fn a_name_that_starts_like_a_flag_is_not_added() {
        let cli = cli().command("--fast", |_| Ok(Answer::data(json!(1), "ran")));
        for args in [&["--fast"][..], &["--", "--fast"]] {
            assert_eq!(cli.run(args, &mut Vec::new(), &mut Vec::new()), 2);
        }
        let mut help = Vec::new();
        cli.run(&["--help"], &mut help, &mut Vec::new());
        assert!(!String::from_utf8(help).unwrap().contains("--fast"));
    }

    #[test]
    fn nothing_after_two_dashes_is_a_flag() {
        for (args, printed) in [
            (&["echo", "--", "--json"][..], "--json\n"),
            (&["echo", "--", "--help", "-h"], "--help -h\n"),
            (&["echo", "a", "--", "b", "--", "c"], "a b -- c\n"),
            (&["--", "echo", "--json"], "--json\n"),
            (&["echo", "--json", "--", "--json"], "[\"--json\"]\n"),
        ] {
            assert_eq!(
                run(args),
                (0, printed.to_owned(), String::new()),
                "{args:?}"
            );
        }
        assert_eq!(run(&["--", "--help"]).0, 2);
    }

    #[test]
    fn help_with_the_json_flag_is_one_json_document() {
        for args in [["--help", "--json"], ["--json", "-h"], ["status", "-h"]] {
            let (code, out, err) = run(&[&args[..], &["--json"]].concat());
            assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
            assert_eq!(
                serde_json::from_str::<Value>(&out).unwrap(),
                json!({
                    "usage": "vivuko <command> [--json]",
                    "commands": ["echo", "status"],
                    "exit_codes": {
                        "0": "no errors",
                        "1": "errors found",
                        "2": "wrong usage",
                        "3": "the tool itself failed",
                    },
                })
            );
        }
    }

    #[test]
    fn help_for_people_is_plain_text_with_every_exit_code_and_command() {
        assert_eq!(
            run(&["--help"]).1,
            "usage: vivuko <command> [--json]

--json  print one JSON document instead of text
--help  print this text

exit codes: 0 no errors, 1 errors found, 2 wrong usage, 3 the tool itself failed

commands:
  echo
  status
"
        );
    }
}
