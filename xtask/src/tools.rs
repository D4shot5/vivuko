use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;
use vivuko_diag::{Diagnostic, Fix};

use crate::guard::{Check, Format};
use crate::output;
use crate::tool::{self, Run};

pub(crate) const TOOLS: &str = ".vivuko/guard/tools.toml";
const CODE: &str = "G0-TOOL-PIN";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    Check(Format),
    InstallSpec(Vec<String>),
    Nightly,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ToolsFile {
    tools: BTreeMap<String, Tool>,
    toolchains: Toolchains,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    source: Source,
    version: Option<String>,
    #[serde(rename = "crate")]
    crate_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Source {
    Toolchain,
    CratesIo,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Toolchains {
    ci_nightly: String,
}

struct Pin<'a> {
    name: &'a str,
    version: &'a str,
    crate_name: &'a str,
}

impl ToolsFile {
    fn pins(&self) -> impl Iterator<Item = Pin<'_>> {
        self.tools.iter().filter_map(|(name, tool)| {
            let version = tool.version.as_deref()?;
            (tool.source == Source::CratesIo).then_some(Pin {
                name,
                version,
                crate_name: tool.crate_name.as_deref().unwrap_or(name),
            })
        })
    }
}

pub(crate) fn run(root: &Path, action: Action) -> ExitCode {
    match action {
        Action::Check(format) => {
            let checks = [Check {
                code: CODE,
                label: "installed tools match .vivuko/guard/tools.toml",
                diagnostics: check(root),
            }];
            output::finish(root, "cargo xtask tools", &checks, format)
        }
        Action::InstallSpec(names) => print_value(root, |file| install_spec(file, &names)),
        Action::Nightly => print_value(root, |file| Ok(file.toolchains.ci_nightly.clone())),
    }
}

fn print_value(
    root: &Path,
    value: impl Fn(&ToolsFile) -> Result<String, Box<Diagnostic>>,
) -> ExitCode {
    let result = load(root).and_then(|file| value(&file));
    match result {
        Ok(text) => match writeln!(io::stdout().lock(), "{text}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(3),
        },
        Err(diagnostic) => output::finish(
            root,
            "cargo xtask tools",
            &[Check {
                code: CODE,
                label: "read .vivuko/guard/tools.toml",
                diagnostics: vec![*diagnostic],
            }],
            Format::Human,
        ),
    }
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let file = match load(root) {
        Ok(file) => file,
        Err(diagnostic) => return vec![*diagnostic],
    };
    let mut diagnostics: Vec<Diagnostic> = file
        .pins()
        .filter_map(|pin| check_pin(root, &pin))
        .collect();
    if !is_dated_nightly(&file.toolchains.ci_nightly) {
        diagnostics.push(
            Diagnostic::error(
                CODE,
                format!(
                    "ci-nightly is `{}`, not a dated nightly",
                    file.toolchains.ci_nightly
                ),
            )
            .with_fix("pin it as nightly-YYYY-MM-DD"),
        );
    }
    diagnostics
}

fn load(root: &Path) -> Result<ToolsFile, Box<Diagnostic>> {
    let text = std::fs::read_to_string(root.join(TOOLS)).map_err(|error| {
        Box::new(Diagnostic::error(
            CODE,
            format!("cannot read {TOOLS}: {error}"),
        ))
    })?;
    parse(&text)
}

fn parse(text: &str) -> Result<ToolsFile, Box<Diagnostic>> {
    toml::from_str(text).map_err(|error| {
        Box::new(Diagnostic::error(
            CODE,
            format!("{TOOLS} is not valid: {error}"),
        ))
    })
}

fn check_pin(root: &Path, pin: &Pin<'_>) -> Option<Diagnostic> {
    let install = format!("cargo install --locked {}@{}", pin.crate_name, pin.version);
    let (program, args) = version_command(pin.name);
    let found = match tool::run(root, program, &args, &[]) {
        Run::Done(output) if output.success => extract_version(&output.text).map(str::to_owned),
        Run::Done(_) | Run::Missing => None,
        Run::Failed(reason) => {
            return Some(Diagnostic::error(
                CODE,
                format!("could not start {}: {reason}", pin.name),
            ));
        }
    };
    match found {
        Some(version) if version == pin.version => None,
        Some(version) => Some(
            Diagnostic::error(
                CODE,
                format!("{} is {version}, pinned {}", pin.name, pin.version),
            )
            .with_fix(Fix::command(install)),
        ),
        None => Some(tool::missing(CODE, pin.name, &install)),
    }
}

fn version_command(name: &str) -> (&str, Vec<&str>) {
    match name.strip_prefix("cargo-") {
        Some(subcommand) => ("cargo", vec![subcommand, "--version"]),
        None => (name, vec!["--version"]),
    }
}

fn install_spec(file: &ToolsFile, names: &[String]) -> Result<String, Box<Diagnostic>> {
    let unknown: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| !file.pins().any(|pin| pin.name == *name))
        .collect();
    if !unknown.is_empty() {
        return Err(Box::new(Diagnostic::error(
            CODE,
            format!("not pinned in {TOOLS}: {}", unknown.join(", ")),
        )));
    }
    let spec: Vec<String> = file
        .pins()
        .filter(|pin| names.is_empty() || names.iter().any(|name| name == pin.name))
        .map(|pin| format!("{}@{}", pin.name, pin.version))
        .collect();
    Ok(spec.join(","))
}

fn extract_version(text: &str) -> Option<&str> {
    text.split_whitespace()
        .map(|word| {
            word.trim_start_matches('v')
                .trim_end_matches([',', ')', ';'])
        })
        .find(|word| {
            let parts: Vec<&str> = word.split('.').collect();
            parts.len() == 3
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        })
}

fn is_dated_nightly(name: &str) -> bool {
    let Some(date) = name.strip_prefix("nightly-") else {
        return false;
    };
    let parts: Vec<&str> = date.split('-').collect();
    let widths: Vec<usize> = parts.iter().map(|part| part.len()).collect();
    widths == [4, 2, 2]
        && parts
            .iter()
            .all(|part| part.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::{extract_version, install_spec, is_dated_nightly, parse, version_command};

    const FILE: &str = r#"
[tools]
clippy = { source = "toolchain" }
cargo-nextest = { source = "crates-io", version = "0.9.152" }
typos = { source = "crates-io", version = "1.53.0", crate = "typos-cli" }

[toolchains]
ci-nightly = "nightly-2026-12-13"
"#;

    #[test]
    fn reads_version_from_every_tool_output_shape() {
        assert_eq!(
            extract_version("cargo-nextest 0.9.152 (26ebeda79 2026-11-13)"),
            Some("0.9.152")
        );
        assert_eq!(extract_version("Version: 1.14.1"), Some("1.14.1"));
        assert_eq!(extract_version("typos-cli 1.53.0\n"), Some("1.53.0"));
        assert_eq!(extract_version("tool v2.0.1"), Some("2.0.1"));
        assert_eq!(extract_version("no version here 1.2"), None);
    }

    #[test]
    fn runs_cargo_subcommands_through_cargo() {
        assert_eq!(
            version_command("cargo-vet"),
            ("cargo", vec!["vet", "--version"])
        );
        assert_eq!(version_command("ast-grep"), ("ast-grep", vec!["--version"]));
    }

    #[test]
    fn install_spec_lists_crates_io_pins_by_binary_name() {
        let file = parse(FILE).unwrap();

        assert_eq!(
            install_spec(&file, &[]).unwrap(),
            "cargo-nextest@0.9.152,typos@1.53.0"
        );
        assert_eq!(
            install_spec(&file, &["cargo-nextest".to_owned()]).unwrap(),
            "cargo-nextest@0.9.152"
        );
    }

    #[test]
    fn install_spec_rejects_tools_that_are_not_pinned() {
        let file = parse(FILE).unwrap();

        let error = install_spec(&file, &["clippy".to_owned(), "bacon".to_owned()]).unwrap_err();

        assert!(error.message.ends_with("clippy, bacon"));
    }

    #[test]
    fn rejects_unknown_keys_and_sources() {
        let typo = FILE.replace("ci-nightly", "ci-nighty");
        let source = FILE.replace("\"toolchain\"", "\"github\"");

        assert!(parse(&typo).is_err());
        assert!(parse(&source).is_err());
    }

    #[test]
    fn accepts_only_dated_nightlies() {
        assert!(is_dated_nightly("nightly-2026-12-13"));
        assert!(!is_dated_nightly("nightly"));
        assert!(!is_dated_nightly("nightly-2026-12"));
        assert!(!is_dated_nightly("beta-2026-12-13"));
        assert!(!is_dated_nightly("nightly-26-12-13"));
    }
}
