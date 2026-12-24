use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use vivuko_diag::{Report, Result, SCHEMA};

use crate::build::{program, root};
use crate::failure::{cannot, failed};
use crate::folder::{Folder, copy_files, write_file};
use crate::process::{LIMIT, finish};

const EMPTY: &str = "empty";

/// A copy of a small app in a folder of its own, removed when the value is dropped.
///
/// ```
/// let app = vivuko_testing::FixtureApp::copy("minimal")?;
/// assert!(app.path().join("src/routes/index.rs").is_file());
/// # Ok::<(), vivuko_diag::Error>(())
/// ```
#[derive(Debug)]
pub struct FixtureApp {
    folder: Folder,
}

impl FixtureApp {
    /// Copies a fixture app into a new folder: `empty`, `minimal` or `blog`.
    ///
    /// # Errors
    /// `G8-TEST-TOOL` when no fixture app has that name or the copy fails.
    ///
    /// ```
    /// let app = vivuko_testing::FixtureApp::copy("empty")?;
    /// assert_eq!(std::fs::read_dir(app.path()).unwrap().count(), 0);
    /// assert!(vivuko_testing::FixtureApp::copy("../src").is_err());
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    pub fn copy(name: &str) -> Result<FixtureApp> {
        if name == EMPTY {
            return Folder::new().map(|folder| Self { folder });
        }
        Self::copy_from(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures"),
            name,
        )
    }

    /// Copies an example app from the repository's `examples/` into a new folder.
    ///
    /// # Errors
    /// `G8-TEST-TOOL` when no example has that name or the copy fails.
    ///
    /// ```
    /// assert!(vivuko_testing::FixtureApp::example("no-such-example").is_err());
    /// ```
    pub fn example(name: &str) -> Result<FixtureApp> {
        Self::copy_from(&root().join("examples"), name)
    }

    fn copy_from(apps: &Path, name: &str) -> Result<Self> {
        let known = names(apps);
        if !known.iter().any(|app| app == name) {
            return Err(failed(format!(
                "no app `{name}` in {}, which has: {}",
                apps.display(),
                known.join(", ")
            )));
        }
        let folder = Folder::new()?;
        copy_files(&apps.join(name), folder.path())?;
        Ok(Self { folder })
    }

    /// The folder of this copy.
    ///
    /// ```
    /// let app = vivuko_testing::FixtureApp::copy("minimal")?;
    /// assert!(app.path().is_absolute());
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    /// Writes a file of the app, with the folders it needs. The path is relative to the app.
    ///
    /// # Errors
    /// `G8-TEST-TOOL` when the path leaves the app, Windows would read it as something else, such as `NUL` or
    /// `a.rs:b`, or the file can't be written.
    ///
    /// ```
    /// let app = vivuko_testing::FixtureApp::copy("empty")?;
    /// app.write("src/routes/about.rs", "")?;
    /// assert!(app.write("../about.rs", "").is_err());
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    pub fn write(&self, path: &str, text: &str) -> Result<()> {
        write_file(&self.inside(path)?, text.as_bytes())
    }

    /// Reads a file of the app. The path is relative to the app.
    ///
    /// # Errors
    /// `G8-TEST-TOOL` when the path is one [`FixtureApp::write`] refuses, or the file is missing or not UTF-8.
    ///
    /// ```
    /// let app = vivuko_testing::FixtureApp::copy("minimal")?;
    /// assert!(app.read("src/routes/index.rs")?.contains("#[page]"));
    /// assert!(app.read("src/routes/missing.rs").is_err());
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    pub fn read(&self, path: &str) -> Result<String> {
        let path = self.inside(path)?;
        fs::read_to_string(&path).map_err(|error| cannot("read", &path, &error))
    }

    fn inside(&self, path: &str) -> Result<PathBuf> {
        let relative = Path::new(path);
        let stays = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        let is_portable = path.split(['/', '\\']).all(is_portable);
        if stays && is_portable && !path.is_empty() {
            Ok(self.path().join(relative))
        } else {
            Err(failed(format!(
                "`{path}` is not a path inside the app that every platform can use, such as src/routes/index.rs"
            )))
        }
    }

    /// Runs the real `vivuko` program in the folder of the app.
    ///
    /// Cargo builds the program first, once per test process, so a run never sees one older than the source.
    ///
    /// # Errors
    /// `G8-TEST-TOOL` when the program doesn't build, doesn't start, is killed, doesn't end within 60 seconds or
    /// prints something other than UTF-8.
    /// A run that ends with an exit code is a [`Run`], whatever the code.
    ///
    /// ```
    /// let app = vivuko_testing::FixtureApp::copy("minimal")?;
    /// assert_eq!(app.run(&["--help"])?.exit_code(), 0);
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    pub fn run(&self, args: &[&str]) -> Result<Run> {
        self.run_within(args, LIMIT)
    }

    fn run_within(&self, args: &[&str], limit: Duration) -> Result<Run> {
        let mut command = Command::new(program()?);
        command.args(args).current_dir(self.path());
        let output = finish(&format!("vivuko {args:?}"), &mut command, "", limit)?;
        let exit_code = output
            .status
            .code()
            .ok_or_else(|| failed(format!("vivuko {args:?} ended with {}", output.status)))?;
        Ok(Run {
            exit_code,
            stdout: text(args, output.stdout)?,
            stderr: text(args, output.stderr)?,
        })
    }
}

fn is_portable(part: &str) -> bool {
    !(is_device(part) || part.contains(':') || part.ends_with(['.', ' ']))
}

fn is_device(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part);
    let stem = stem.trim_end().to_ascii_uppercase();
    let digit = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    matches!(stem.as_str(), "NUL" | "CON" | "PRN" | "AUX")
        || digit.is_some_and(|digit| matches!(digit.as_bytes(), [b'1'..=b'9']))
}

fn names(apps: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(apps)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

fn text(args: &[&str], bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes).map_err(|error| {
        failed(format!(
            "vivuko {args:?} printed text that is not UTF-8: {error}"
        ))
    })
}

/// What a run of the `vivuko` program gave back.
///
/// ```
/// let run = vivuko_testing::FixtureApp::copy("empty")?.run(&["no-such-command"])?;
/// assert_eq!((run.exit_code(), run.stdout()), (2, ""));
/// # Ok::<(), vivuko_diag::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    exit_code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    /// The exit code: 0 no errors, 1 errors found, 2 wrong usage, 3 the tool itself failed.
    ///
    /// ```
    /// let run = vivuko_testing::FixtureApp::copy("empty")?.run(&[])?;
    /// assert_eq!(run.exit_code(), 2);
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        self.exit_code
    }

    /// Everything the program wrote to its standard output.
    ///
    /// ```
    /// let run = vivuko_testing::FixtureApp::copy("empty")?.run(&["--help"])?;
    /// assert!(run.stdout().contains("--json"));
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn stdout(&self) -> &str {
        &self.stdout
    }

    /// Everything the program wrote to its standard error.
    ///
    /// ```
    /// let run = vivuko_testing::FixtureApp::copy("empty")?.run(&["no-such-command"])?;
    /// assert!(run.stderr().contains("no-such-command"));
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    #[must_use]
    pub fn stderr(&self) -> &str {
        &self.stderr
    }

    /// The `vivuko.diag/1` report a command prints with `--json`.
    ///
    /// # Errors
    /// `G8-TEST-TOOL` when the standard output is not one such report, also when it is one with another `schema`.
    ///
    /// ```
    /// let run = vivuko_testing::FixtureApp::copy("empty")?.run(&["--help"])?;
    /// assert!(run.report().is_err());
    /// # Ok::<(), vivuko_diag::Error>(())
    /// ```
    pub fn report(&self) -> Result<Report> {
        let reason = match serde_json::from_str::<Report>(&self.stdout) {
            Ok(report) if report.schema == SCHEMA => return Ok(report),
            Ok(report) => format!("its schema is {:?}", report.schema),
            Err(error) => error.to_string(),
        };
        Err(failed(format!(
            "stdout is not a {SCHEMA} report: {reason}\nexit code: {}\nstdout: {}\nstderr: {}",
            self.exit_code, self.stdout, self.stderr
        )))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use vivuko_diag::{Diagnostic, Report};

    use super::{FixtureApp, Run};

    #[test]
    fn a_name_that_is_not_a_fixture_app_is_an_error_that_lists_the_ones_there_are() {
        let absolute = env!("CARGO_MANIFEST_DIR");
        for name in ["", ".", "..", "../src", "blog/src", "Blog", absolute] {
            let error = FixtureApp::copy(name).unwrap_err();
            assert_eq!(error.code(), "G8-TEST-TOOL");
            assert!(error.message().ends_with("has: blog, minimal"), "{error}");
        }
        assert!(FixtureApp::example("../crates").is_err());
    }

    #[test]
    fn a_path_that_leaves_the_app_is_neither_read_nor_written() {
        let app = FixtureApp::copy("minimal").unwrap();
        let absolute = app.path().join("Vivuko.toml");
        let sibling = format!("../{}-out", app.path().file_name().unwrap().display());
        for path in [
            "",
            ".",
            "..",
            &sibling,
            "src/../../out",
            absolute.to_str().unwrap(),
        ] {
            assert!(app.read(path).is_err(), "read {path:?}");
            assert!(app.write(path, "").is_err(), "wrote {path:?}");
        }
        assert!(!app.path().join(&sibling).exists());
        assert_ne!(app.read("Vivuko.toml").unwrap(), "");
    }

    #[test]
    fn the_blog_has_the_routes_later_tasks_build_on() {
        let app = FixtureApp::copy("blog").unwrap();
        for route in ["index", "posts/index", "posts/new", "posts/{id}"] {
            let source = app.read(&format!("src/routes/{route}.rs")).unwrap();
            assert!(source.contains("#[page]\nfn page("), "{route}");
        }
        let post = app.read("src/routes/posts/{id}.rs").unwrap();
        assert!(post.contains("#[tool(scope = \"posts:write\")]\nasync fn like("));
        assert!(post.contains("#[server]\n#[effect(destructive)]\nasync fn delete("));
    }

    #[test]
    fn a_report_is_read_from_stdout_and_other_text_is_an_error_that_shows_it() {
        let mut report = Report::new();
        report.push(Diagnostic::warn("S0107", "a warning about `id`"));
        let mut run = Run {
            exit_code: 0,
            stdout: report.to_json().unwrap(),
            stderr: String::new(),
        };
        assert_eq!(run.report().unwrap(), report);

        run.stdout = "3 posts".to_owned();
        assert!(run.report().unwrap_err().message().contains("3 posts"));
    }

    #[test]
    fn a_run_that_does_not_end_in_time_is_an_error_with_the_command_and_the_time() {
        let app = FixtureApp::copy("empty").unwrap();
        let error = app.run_within(&["--help"], Duration::ZERO).unwrap_err();

        assert_eq!(error.code(), "G8-TEST-TOOL");
        assert_eq!(
            error.message(),
            "vivuko [\"--help\"] did not end within 0ns and was killed"
        );
    }

    #[test]
    fn a_report_with_another_schema_is_an_error_that_names_both() {
        let run = Run {
            exit_code: 0,
            stdout: r#"{"schema":"vivuko.diag/2","diagnostics":[]}"#.to_owned(),
            stderr: String::new(),
        };
        let error = run.report().unwrap_err();
        assert_eq!(error.code(), "G8-TEST-TOOL");
        for schema in ["vivuko.diag/1", "vivuko.diag/2"] {
            assert!(error.message().contains(schema), "{error}");
        }
    }

    #[test]
    fn a_path_that_windows_reads_as_something_else_is_refused_on_every_platform() {
        let app = FixtureApp::copy("empty").unwrap();
        for path in [
            "NUL",
            "nul.txt",
            "src/Con.tar.gz",
            "PRN/a.rs",
            "aux",
            "com1.rs",
            "src\\LPT9",
            "NUL .txt",
            "a.rs:stream",
            "C:a.rs",
            "a.rs.",
            "src./a.rs",
            "a.rs ",
        ] {
            for result in [app.write(path, ""), app.read(path).map(drop)] {
                let error = result.unwrap_err();
                assert!(
                    error.message().contains("is not a path inside the app"),
                    "{path:?}: {error}"
                );
            }
        }
        for path in [
            "console.rs",
            "nullable/a.rs",
            "com0.rs",
            "com10.rs",
            ".env.example/{id}.rs",
        ] {
            app.write(path, "text").unwrap();
            assert_eq!(app.read(path).unwrap(), "text", "{path:?}");
        }
    }
}
