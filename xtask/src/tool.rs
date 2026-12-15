use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use vivuko_diag::{Diagnostic, Fix};

const TAIL_LINES: usize = 30;

pub(crate) struct Step {
    pub(crate) code: &'static str,
    pub(crate) label: &'static str,
    pub(crate) program: &'static str,
    pub(crate) args: &'static [&'static str],
    pub(crate) env: &'static [(&'static str, &'static str)],
    pub(crate) fix: &'static str,
    pub(crate) install: &'static str,
}

pub(crate) struct Output {
    pub(crate) success: bool,
    pub(crate) stdout: String,
    pub(crate) text: String,
}

pub(crate) enum Run {
    Done(Output),
    Missing,
    Failed(String),
}

pub(crate) fn run(root: &Path, program: &str, args: &[&str], env: &[(&str, &str)]) -> Run {
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    for (key, value) in env {
        command.env(key, value);
    }
    match command.output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let mut text = stdout.clone();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            Run::Done(Output {
                success: output.status.success(),
                stdout,
                text,
            })
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Run::Missing,
        Err(error) => Run::Failed(error.to_string()),
    }
}

pub(crate) fn check(root: &Path, step: &Step) -> Vec<Diagnostic> {
    match run(root, step.program, step.args, step.env) {
        Run::Done(output) if output.success => Vec::new(),
        Run::Done(output) => vec![
            Diagnostic::error(
                step.code,
                format!("{} failed:\n{}", step.label, tail(&output.text)),
            )
            .with_fix(step.fix),
        ],
        Run::Missing => vec![missing(step.code, step.program, step.install)],
        Run::Failed(reason) => vec![Diagnostic::error(
            step.code,
            format!("could not start {}: {reason}", step.program),
        )],
    }
}

pub(crate) fn missing(code: &str, program: &str, install: &str) -> Diagnostic {
    Diagnostic::error(code, format!("{program} is not installed")).with_fix(Fix::command(install))
}

pub(crate) fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    let start = lines.len().saturating_sub(TAIL_LINES);
    lines.get(start..).unwrap_or_default().join("\n")
}

#[cfg(test)]
mod tests {
    use super::tail;

    #[test]
    fn tail_keeps_only_the_last_thirty_lines() {
        let text = (1..=40)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n");

        let kept = tail(&text);

        assert_eq!(kept.lines().count(), 30);
        assert_eq!(kept.lines().next(), Some("line 11"));
        assert_eq!(kept.lines().last(), Some("line 40"));
    }

    #[test]
    fn tail_keeps_short_output_whole() {
        assert_eq!(tail("one\ntwo\n"), "one\ntwo");
    }
}
