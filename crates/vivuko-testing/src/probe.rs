use std::env::consts::EXE_SUFFIX;
use std::process::{Command, Output};
use std::time::Duration;

use serde::Deserialize;
use vivuko_diag::{Family, Result};

use crate::build::{libraries, root};
use crate::failure::failed;
use crate::folder::Folder;
use crate::process::{LIMIT, finish};

const STDIN: &str = "<anon>";
const LIBRARY: [&str; 4] = ["--crate-type", "lib", "--emit", "link"];
const PROGRAM: [&str; 4] = ["--crate-type", "bin", "--emit", "link"];

/// What the compiler said about a piece of source.
///
/// ```
/// let compiled = vivuko_testing::compile("pub fn idle() {}")?;
/// assert!(compiled.passes());
/// # Ok::<(), vivuko_diag::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    error: Option<Refusal>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Refusal {
    code: Option<String>,
    line: Option<u32>,
    message: String,
}

impl Compiled {
    /// Whether the source compiles; a warning doesn't count against it.
    ///
    /// ```
    /// let compiled = vivuko_testing::compile("pub fn broken() -> {}")?;
    /// assert!(!compiled.passes());
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn passes(&self) -> bool {
        self.error.is_none()
    }

    /// The code of the first error: the vivuko code its message starts with, or else the one of rustc.
    ///
    /// ```
    /// let compiled = vivuko_testing::compile("compile_error!(\"S0304: `delete` can't be a tool\");")?;
    /// assert_eq!(compiled.code(), Some("S0304"));
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.error.as_ref()?.code.as_deref()
    }

    /// The 1-based line of the source where the first error is.
    ///
    /// ```
    /// let compiled = vivuko_testing::compile("\npub fn count() -> u32 { \"three\" }")?;
    /// assert_eq!(compiled.line(), Some(2));
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn line(&self) -> Option<u32> {
        self.error.as_ref()?.line
    }

    /// The message of the first error, empty when the source compiles.
    ///
    /// ```
    /// let compiled = vivuko_testing::compile("pub fn count() -> u32 { \"three\" }")?;
    /// assert_eq!(compiled.message(), "mismatched types");
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        self.error.as_ref().map_or("", |error| &error.message)
    }
}

#[derive(Deserialize)]
struct Reported {
    message: String,
    level: String,
    code: Option<Code>,
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Span {
    file_name: String,
    line_start: u32,
    is_primary: bool,
    expansion: Option<Box<Expansion>>,
}

#[derive(Deserialize)]
struct Expansion {
    span: Span,
}

impl Reported {
    fn into_refusal(self) -> Refusal {
        let line = self
            .spans
            .iter()
            .find(|span| span.is_primary)
            .map(line_in_source);
        let code = our_code(&self.message)
            .map(ToOwned::to_owned)
            .or_else(|| self.code.map(|code| code.code));
        Refusal {
            code,
            line,
            message: self.message,
        }
    }
}

fn our_code(message: &str) -> Option<&str> {
    let (code, _) = message.split_once(':')?;
    Family::of(code).map(|_| code)
}

fn line_in_source(span: &Span) -> u32 {
    std::iter::successors(Some(span), |span| {
        span.expansion.as_ref().map(|expansion| &expansion.span)
    })
    .find(|span| span.file_name == STDIN)
    .unwrap_or(span)
    .line_start
}

/// Compiles `source` as a library that may use every vivuko crate, and says what the compiler found.
///
/// The crates are built once per test process, from the repository's own `Cargo.lock`.
///
/// # Errors
/// `G8-TEST-TOOL` when the vivuko crates don't build or the compiler can't run. A source that doesn't compile is
/// an answer, not an error.
///
/// ```
/// let compiled = vivuko_testing::compile("pub fn find() -> vivuko::Result<u32> { Err(vivuko::not_found()) }")?;
/// assert!(compiled.passes(), "{}", compiled.message());
/// # Ok::<(), vivuko_diag::Error>(())
/// ```
pub fn compile(source: &str) -> Result<Compiled> {
    let folder = Folder::new()?;
    compile_into(&folder, source, &LIBRARY)
}

/// Compiles `source` as a program that may use every vivuko crate, runs it in a temp folder of its own and gives back
/// what it printed.
///
/// # Errors
/// `G8-TEST-TOOL` when the source doesn't compile, or the program fails, doesn't end within 60 seconds or prints
/// something other than UTF-8.
///
/// ```
/// let printed = vivuko_testing::run("fn main() { println!(\"{}\", vivuko::not_found().code()); }")?;
/// assert_eq!(printed, "R1401\n");
/// # Ok::<(), vivuko_diag::Error>(())
/// ```
pub fn run(source: &str) -> Result<String> {
    run_within(source, LIMIT)
}

fn run_within(source: &str, limit: Duration) -> Result<String> {
    let folder = Folder::new()?;
    if let Some(error) = compile_into(&folder, source, &PROGRAM)?.error {
        let line = error.line.unwrap_or_default();
        return Err(failed(format!(
            "the program does not compile, line {line}: {}",
            error.message
        )));
    }
    let program = folder.path().join(format!("probe{EXE_SUFFIX}"));
    let output = finish(
        &program.display().to_string(),
        Command::new(&program).current_dir(folder.path()),
        "",
        limit,
    )?;
    if !output.status.success() {
        return Err(failed(format!(
            "the program ended with {}:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    String::from_utf8(output.stdout).map_err(|error| {
        failed(format!(
            "the program printed text that is not UTF-8: {error}"
        ))
    })
}

fn compile_into(folder: &Folder, source: &str, kind: &[&str]) -> Result<Compiled> {
    let output = rustc(folder, source, kind)?;
    if output.status.success() {
        return Ok(Compiled { error: None });
    }
    let messages = String::from_utf8_lossy(&output.stderr);
    let error = messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Reported>(line).ok())
        .find(|message| message.level == "error")
        .ok_or_else(|| failed(format!("rustc ended with {}:\n{messages}", output.status)))?;
    Ok(Compiled {
        error: Some(error.into_refusal()),
    })
}

fn rustc(folder: &Folder, source: &str, kind: &[&str]) -> Result<Output> {
    let libraries = libraries()?;
    let mut command = Command::new("rustc");
    command
        .args(["-", "--crate-name", "probe", "--edition", "2024"])
        .args(["--error-format", "json"])
        .args(kind)
        .arg("--out-dir")
        .arg(folder.path());
    for (name, library) in &libraries.ours {
        command
            .arg("--extern")
            .arg(format!("{name}={}", library.display()));
    }
    for path in &libraries.folders {
        command
            .arg("-L")
            .arg(format!("dependency={}", path.display()));
    }
    finish("rustc", command.current_dir(root()), source, LIMIT)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::{Reported, compile, our_code, run, run_within};

    #[test]
    fn an_error_inside_a_macro_of_another_file_is_on_the_line_that_calls_it() {
        let span = |file: &str, line: u32, expansion: serde_json::Value| json!({ "file_name": file, "line_start": line, "is_primary": true, "expansion": expansion });
        let call = json!({ "span": span("<anon>", 4, json!(null)) });
        let nested = json!({ "span": span("macros.rs", 90, call) });
        let message: Reported = serde_json::from_value(json!({
            "message": "mismatched types",
            "level": "error",
            "code": { "code": "E0308" },
            "spans": [span("macros.rs", 80, nested)],
        }))
        .unwrap();

        assert_eq!(message.into_refusal().line, Some(4));
    }

    #[test]
    fn only_a_code_of_a_family_at_the_start_of_a_message_is_ours() {
        assert_eq!(our_code("S0311: parse it first"), Some("S0311"));
        assert_eq!(our_code("APP-PAY-001: no card"), Some("APP-PAY-001"));
        assert_eq!(our_code("unresolved import: S0311"), None);
        assert_eq!(our_code("S0311 has no colon"), None);
    }

    #[test]
    fn a_program_that_fails_is_an_error_with_what_it_said() {
        let error = run("fn main() { panic!(\"out of ink\"); }").unwrap_err();

        assert_eq!(error.code(), "G8-TEST-TOOL");
        assert!(error.message().contains("out of ink"), "{error}");
    }

    #[test]
    fn a_program_that_does_not_compile_is_an_error_with_the_line_and_the_reason() {
        let error = run("fn main() {\n    let _: u32 = \"three\";\n}").unwrap_err();

        assert_eq!(
            error.message(),
            "the program does not compile, line 2: mismatched types"
        );
    }

    #[test]
    fn a_library_needs_no_main_and_may_have_one() {
        for source in ["", "fn main() {}"] {
            assert!(compile(source).unwrap().passes(), "{source:?}");
        }
    }

    #[test]
    fn an_error_that_rustc_finds_while_it_generates_code_does_not_pass() {
        let source = |size: u32| {
            format!(
                "fn small<const N: u32>() {{
    const {{ assert!(N < 4, \"S0311: too large\") }}
}}

pub fn start() {{
    small::<{size}>();
}}
"
            )
        };
        assert!(compile(&source(3)).unwrap().passes());

        let compiled = compile(&source(4)).unwrap();
        assert!(!compiled.passes());
        assert_eq!((compiled.code(), compiled.line()), (Some("E0080"), Some(2)));
        assert!(compiled.message().contains("S0311: too large"));
    }

    #[test]
    fn a_program_that_waits_is_killed_and_is_an_error_with_the_command_and_the_time() {
        let waits = "fn main() { loop { std::thread::park(); } }";
        let error = run_within(waits, Duration::from_millis(200)).unwrap_err();

        assert_eq!(error.code(), "G8-TEST-TOOL");
        assert!(error.message().contains("vivuko-testing-"), "{error}");
        assert!(
            error
                .message()
                .ends_with("did not end within 200ms and was killed"),
            "{error}"
        );
    }

    #[test]
    fn a_program_that_prints_more_than_a_pipe_holds_ends() {
        let printed = run("fn main() {
    let text = \"x\".repeat(1 << 20);
    eprint!(\"{text}\");
    print!(\"{text}\");
}")
        .unwrap();
        assert_eq!(printed.len(), 1 << 20);
    }

    #[test]
    fn a_program_runs_in_a_folder_of_its_own() {
        let printed =
            run("fn main() { print!(\"{}\", std::env::current_dir().unwrap().display()); }")
                .unwrap();
        let folder = std::path::Path::new(&printed).file_name().unwrap();
        assert!(
            folder.to_str().unwrap().starts_with("vivuko-testing-"),
            "{printed}"
        );
    }
}
