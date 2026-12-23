use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;
use vivuko_diag::{Diagnostic, Location};

use crate::guard::{Check, Format};
use crate::{output, rules};

const BUGS: &str = "docs/bugs";
const CODE: &str = "G1-BUG-ENTRY";
const FOUND_BY: [&str; 4] = ["dogfood", "user", "audit", "eval"];
const LAYERS: [&str; 7] = [
    "types", "lint", "unit", "property", "scenario", "e2e", "review",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewBug {
    pub(crate) title: String,
    pub(crate) found_by: String,
    pub(crate) class: String,
    pub(crate) layer: String,
    pub(crate) found_in: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bug {
    id: String,
    title: String,
    found_by: String,
    found_in: String,
    class: String,
    should_have_caught: String,
    #[serde(default)]
    fixed_by: Vec<String>,
}

pub(crate) fn new(root: &Path, request: &NewBug) -> ExitCode {
    match create(root, request) {
        Ok(path) => match writeln!(io::stdout().lock(), "{path}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(3),
        },
        Err(diagnostics) => output::finish(
            root,
            "cargo xtask bug new",
            &[Check {
                code: CODE,
                label: "write docs/bugs/BUG-NNNN.toml",
                diagnostics,
            }],
            Format::Human,
        ),
    }
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (bugs, mut diagnostics) = load(root);
    let mut seen = BTreeSet::new();
    for (path, bug) in &bugs {
        let at = Location::line(path.as_str(), 1);
        if !seen.insert(bug.id.as_str()) {
            diagnostics.push(error(format!("`{}` is used by two files", bug.id)).at(at.clone()));
        }
        if *path != format!("{BUGS}/{}.toml", bug.id) {
            diagnostics.push(
                error(format!(
                    "{path} holds `{}`; name it {}.toml",
                    bug.id, bug.id
                ))
                .at(at.clone()),
            );
        }
        for problem in problems(bug, &|file| root.join(file).is_file()) {
            diagnostics.push(error(format!("{}: {problem}", bug.id)).at(at.clone()));
        }
    }
    diagnostics
}

fn create(root: &Path, request: &NewBug) -> Result<String, Vec<Diagnostic>> {
    let (bugs, diagnostics) = load(root);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    let found_in = match &request.found_in {
        Some(version) => version.clone(),
        None => workspace_version(root).map_err(|message| vec![error(message)])?,
    };
    let (path, text) = draft(&bugs, request, found_in)
        .map_err(|found| found.into_iter().map(error).collect::<Vec<_>>())?;
    write_bug(&root.join(&path), &text)
        .map_err(|reason| vec![error(format!("cannot write {path}: {reason}"))])?;
    Ok(path)
}

fn draft(
    existing: &[(String, Bug)],
    request: &NewBug,
    found_in: String,
) -> Result<(String, String), Vec<String>> {
    let bug = Bug {
        id: next_id(existing.iter().map(|(_, bug)| bug.id.as_str())),
        title: request.title.trim().to_owned(),
        found_by: request.found_by.clone(),
        found_in,
        class: request.class.clone(),
        should_have_caught: request.layer.clone(),
        fixed_by: Vec::new(),
    };
    let found = problems(&bug, &|_| true);
    if found.is_empty() {
        Ok((format!("{BUGS}/{}.toml", bug.id), render(&bug)))
    } else {
        Err(found)
    }
}

#[expect(clippy::disallowed_methods, reason = "EXC-0002")]
fn write_bug(path: &Path, text: &str) -> io::Result<()> {
    if path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "the file exists",
        ));
    }
    std::fs::write(path, text)
}

fn load(root: &Path) -> (Vec<(String, Bug)>, Vec<Diagnostic>) {
    let read = match std::fs::read_dir(root.join(BUGS)) {
        Ok(read) => read,
        Err(reason) => {
            return (
                Vec::new(),
                vec![error(format!("cannot read {BUGS}/: {reason}"))],
            );
        }
    };
    let mut paths: Vec<_> = read
        .filter_map(|item| item.ok().map(|item| item.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    let mut bugs = Vec::new();
    let mut diagnostics = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let relative = format!("{BUGS}/{name}");
        let parsed = std::fs::read_to_string(&path)
            .map_err(|reason| format!("cannot read: {reason}"))
            .and_then(|text| parse(&text));
        match parsed {
            Ok(bug) => bugs.push((relative, bug)),
            Err(message) => diagnostics.push(
                error(format!("{relative}: {message}")).at(Location::line(relative.as_str(), 1)),
            ),
        }
    }
    (bugs, diagnostics)
}

fn parse(text: &str) -> Result<Bug, String> {
    toml::from_str(text).map_err(|reason| format!("not vivuko.bug/1: {}", reason.message()))
}

fn problems(bug: &Bug, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut problems = Vec::new();
    if !is_id(&bug.id) {
        problems.push(format!("id `{}` is not BUG-NNNN", bug.id));
    }
    if bug.title.trim().is_empty() {
        problems.push("title is empty".to_owned());
    }
    if !FOUND_BY.contains(&bug.found_by.as_str()) {
        problems.push(format!(
            "found_by `{}` is not one of {}",
            bug.found_by,
            FOUND_BY.join(", ")
        ));
    }
    if !rules::is_version(&bug.found_in) {
        problems.push(format!(
            "found_in `{}` is not MAJOR.MINOR.PATCH",
            bug.found_in
        ));
    }
    if !is_kebab(&bug.class) {
        problems.push(format!("class `{}` is not kebab-case", bug.class));
    }
    if !LAYERS.contains(&bug.should_have_caught.as_str()) {
        problems.push(format!(
            "should_have_caught `{}` is not one of {}",
            bug.should_have_caught,
            LAYERS.join(", ")
        ));
    }
    let mut files = BTreeSet::new();
    for file in &bug.fixed_by {
        if !files.insert(file.as_str()) {
            problems.push(format!("fixed_by lists `{file}` twice"));
        } else if file.starts_with('/')
            || file.contains('\\')
            || file.split('/').any(|part| part == "..")
        {
            problems.push(format!(
                "fixed_by `{file}` is not a relative path inside the repo"
            ));
        } else if !exists(file) {
            problems.push(format!("fixed_by `{file}` does not exist"));
        }
    }
    problems
}

fn next_id<'a>(ids: impl Iterator<Item = &'a str>) -> String {
    let highest = ids
        .filter_map(|id| {
            id.strip_prefix("BUG-")
                .and_then(|number| number.parse::<u32>().ok())
        })
        .max()
        .unwrap_or(0);
    format!("BUG-{:04}", highest.saturating_add(1))
}

fn render(bug: &Bug) -> String {
    let quote = |text: &str| serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned());
    [
        ("id", &bug.id),
        ("title", &bug.title),
        ("found_by", &bug.found_by),
        ("found_in", &bug.found_in),
        ("class", &bug.class),
        ("should_have_caught", &bug.should_have_caught),
    ]
    .into_iter()
    .map(|(key, value)| format!("{key} = {}\n", quote(value)))
    .collect::<Vec<_>>()
    .concat()
}

fn workspace_version(root: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|reason| format!("cannot read Cargo.toml: {reason}"))?;
    let manifest: toml::Table = toml::from_str(&text)
        .map_err(|reason| format!("Cargo.toml is not TOML: {}", reason.message()))?;
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "Cargo.toml has no [workspace.package] version; pass --found-in".to_owned())
}

fn is_id(id: &str) -> bool {
    id.strip_prefix("BUG-")
        .is_some_and(|number| number.len() >= 4 && number.chars().all(|c| c.is_ascii_digit()))
}

fn is_kebab(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn error(message: String) -> Diagnostic {
    Diagnostic::error(CODE, message)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use vivuko_diag::Diagnostic;

    use super::{Bug, NewBug, check, draft, next_id, parse, problems, render, workspace_version};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    fn bug() -> Bug {
        Bug {
            id: "BUG-0042".to_owned(),
            title: "double submit creates two \"orders\"".to_owned(),
            found_by: "dogfood".to_owned(),
            found_in: "0.3.1".to_owned(),
            class: "idempotency".to_owned(),
            should_have_caught: "scenario".to_owned(),
            fixed_by: Vec::new(),
        }
    }

    #[test]
    fn repository_bugs_are_valid() {
        assert_eq!(check(root()), Vec::<Diagnostic>::new());
    }

    #[test]
    fn rendered_bug_parses_back_and_matches_the_schema_fixture_shape() {
        let rendered = render(&bug());
        let fixture = std::fs::read_to_string(
            root().join("schemas/fixtures/bug.v1/valid/not-yet-fixed.toml"),
        )
        .unwrap();

        assert_eq!(parse(&rendered), Ok(bug()));
        assert_eq!(
            rendered
                .lines()
                .map(|line| line.split(" = ").next())
                .collect::<Vec<_>>(),
            fixture
                .lines()
                .map(|line| line.split(" = ").next())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn next_id_follows_the_highest_number() {
        assert_eq!(next_id(std::iter::empty()), "BUG-0001");
        assert_eq!(
            next_id(["BUG-0002", "BUG-0010", "BUG-0007"].into_iter()),
            "BUG-0011"
        );
    }

    #[test]
    fn bad_values_are_named() {
        let mut bad = bug();
        bad.found_by = "customer".to_owned();
        bad.class = "Idempotency".to_owned();
        bad.should_have_caught = "qa".to_owned();
        bad.fixed_by = vec!["../outside.rs".to_owned(), "src/gone.rs".to_owned()];

        assert_eq!(
            problems(&bad, &|_| false),
            [
                "found_by `customer` is not one of dogfood, user, audit, eval",
                "class `Idempotency` is not kebab-case",
                "should_have_caught `qa` is not one of types, lint, unit, property, scenario, e2e, review",
                "fixed_by `../outside.rs` is not a relative path inside the repo",
                "fixed_by `src/gone.rs` does not exist",
            ]
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let error = parse(&format!("{}severity = \"high\"\n", render(&bug()))).unwrap_err();

        assert!(error.contains("unknown field `severity`"), "{error}");
    }

    #[test]
    fn found_in_defaults_to_the_workspace_version() {
        assert!(workspace_version(root()).is_ok_and(|version| super::rules::is_version(&version)));
    }

    #[test]
    fn draft_numbers_the_next_bug_and_rejects_bad_flags() {
        let existing = vec![("docs/bugs/BUG-0042.toml".to_owned(), bug())];
        let request = NewBug {
            title: "  redirect drops the query string ".to_owned(),
            found_by: "user".to_owned(),
            class: "routing".to_owned(),
            layer: "unit".to_owned(),
            found_in: None,
        };
        let bad = NewBug {
            layer: "manual".to_owned(),
            ..request.clone()
        };

        let (path, text) = draft(&existing, &request, "0.0.0".to_owned()).unwrap();

        assert_eq!(path, "docs/bugs/BUG-0043.toml");
        assert_eq!(
            parse(&text).map(|b| (b.id, b.title)),
            Ok((
                "BUG-0043".to_owned(),
                "redirect drops the query string".to_owned()
            ))
        );
        assert_eq!(
            draft(&existing, &bad, "0.0.0".to_owned()),
            Err(vec!["should_have_caught `manual` is not one of types, lint, unit, property, scenario, e2e, review".to_owned()])
        );
    }
}
