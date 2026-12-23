mod accept;
mod format;
mod graph;
mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use ignore::WalkBuilder;
use vivuko_diag::{Diagnostic, Location};

use crate::guard::{Check, Format};
use crate::{adr, output};
use format::Task;

const TASKS: &str = "tasks";
const PLAN: &str = "docs/plan";
const FROZEN: &str = "schemas/frozen.sha256";
const CODE: &str = "G1-TASK-ENTRY";
const READY: &str = "G1-PLAN-READY";
const TITLE: &str = "cargo xtask plan-check";
const NOT_ONE_MODULE: &str =
    "is not one `#[cfg(test)] mod tests`, which Clippy asks of integration tests";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Check(Format),
    Tests,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Milestone {
    major: u32,
    minor: u32,
}

impl Milestone {
    fn parse(name: &str) -> Option<Self> {
        let (major, minor) = name.strip_prefix('v')?.split_once('.')?;
        let milestone = Self {
            major: major.parse().ok()?,
            minor: minor.parse().ok()?,
        };
        (milestone.to_string() == name).then_some(milestone)
    }
}

impl fmt::Display for Milestone {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "v{}.{}", self.major, self.minor)
    }
}

#[derive(Debug)]
struct Planned {
    path: String,
    milestone: Milestone,
    task: Task,
}

#[derive(Debug)]
struct AcceptFile {
    path: String,
    milestone: Milestone,
    id: String,
    text: String,
}

#[derive(Debug, Default)]
struct Plan {
    tasks: Vec<Planned>,
    accepts: Vec<AcceptFile>,
    unreadable: BTreeSet<String>,
}

#[derive(Debug, Default)]
struct Repo {
    sections: BTreeSet<String>,
    frozen: BTreeSet<String>,
    adrs: BTreeMap<String, String>,
    weeks: BTreeMap<Milestone, (u32, u32)>,
}

pub(crate) fn run(root: &Path, action: Action) -> ExitCode {
    match action {
        Action::Check(format) => plan_check(root, format),
        Action::Tests => list_tests(root),
    }
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (plan, _, mut diagnostics) = inspect(root);
    diagnostics.extend(accept::unformatted(root, &plan.accepts));
    diagnostics
}

fn plan_check(root: &Path, format: Format) -> ExitCode {
    let (plan, repo, mut diagnostics) = inspect(root);
    diagnostics.extend(accept::unformatted(root, &plan.accepts));
    let checks = [
        entry_check(diagnostics),
        Check {
            code: READY,
            label: "at least one task, every ADR accepted",
            diagnostics: graph::readiness(&plan, &repo),
        },
    ];
    let code = output::finish(root, TITLE, &checks, format);
    match format {
        Format::Human => print(&report::load_table(&plan), code),
        Format::Json => code,
    }
}

fn list_tests(root: &Path) -> ExitCode {
    let (files, mut diagnostics) = read_files(root);
    let (plan, unread) = sort_files(files);
    diagnostics.extend(unread);
    let code = if diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        output::finish(root, TITLE, &[entry_check(diagnostics)], Format::Human)
    };
    print(&report::test_list(&plan), code)
}

fn entry_check(diagnostics: Vec<Diagnostic>) -> Check {
    Check {
        code: CODE,
        label: "tasks/ (vivuko.task/1) and accept files",
        diagnostics,
    }
}

fn print(text: &str, code: ExitCode) -> ExitCode {
    match write!(io::stdout().lock(), "{text}") {
        Ok(()) => code,
        Err(_) => ExitCode::from(3),
    }
}

fn inspect(root: &Path) -> (Plan, Repo, Vec<Diagnostic>) {
    let (files, mut diagnostics) = read_files(root);
    if files.is_empty() {
        return (Plan::default(), Repo::default(), diagnostics);
    }
    let (plan, unread) = sort_files(files);
    diagnostics.extend(unread);
    let repo = match read_repo(root) {
        Ok(repo) => repo,
        Err(message) => {
            diagnostics.push(error(message));
            return (plan, Repo::default(), diagnostics);
        }
    };
    diagnostics.extend(problems(&plan, &repo));
    (plan, repo, diagnostics)
}

fn problems(plan: &Plan, repo: &Repo) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for planned in &plan.tasks {
        for problem in format::problems(&planned.task) {
            diagnostics.push(about(planned, &problem));
        }
    }
    diagnostics.extend(graph::problems(plan, repo));
    for file in &plan.accepts {
        if !accept::is_one_test_module(&file.text) {
            diagnostics.push(at(&file.path, 1, NOT_ONE_MODULE));
        }
        for (line, problem) in accept::problems(&file.text) {
            diagnostics.push(at(&file.path, line, &problem));
        }
    }
    diagnostics
}

fn read_files(root: &Path) -> (BTreeMap<String, String>, Vec<Diagnostic>) {
    let mut files = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let folder = root.join(TASKS);
    if !folder.exists() {
        return (files, diagnostics);
    }
    for entry in WalkBuilder::new(folder).hidden(false).build() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(reason) => {
                diagnostics.push(error(format!("cannot read {TASKS}/: {reason}")));
                continue;
            }
        };
        let is_planned = entry
            .path()
            .extension()
            .is_some_and(|ext| ext == "toml" || ext == "rs");
        if !is_planned || !entry.path().is_file() {
            continue;
        }
        let path = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        match std::fs::read_to_string(entry.path()) {
            Ok(text) => {
                files.insert(path, text);
            }
            Err(reason) => diagnostics.push(at(&path, 1, &format!("cannot read: {reason}"))),
        }
    }
    (files, diagnostics)
}

fn sort_files(files: BTreeMap<String, String>) -> (Plan, Vec<Diagnostic>) {
    let mut plan = Plan::default();
    let mut diagnostics = Vec::new();
    for (path, text) in files {
        match place_of(&path) {
            Some((milestone, id, Place::Accept)) => plan.accepts.push(AcceptFile {
                path,
                milestone,
                id,
                text,
            }),
            Some((milestone, id, Place::Task)) => match format::parse(&text) {
                Ok(task) => {
                    if task.id != id {
                        diagnostics.push(at(
                            &path,
                            1,
                            &format!("holds `{}`; name it {}.toml", task.id, task.id),
                        ));
                    }
                    plan.tasks.push(Planned {
                        path,
                        milestone,
                        task,
                    });
                }
                Err(message) => {
                    diagnostics.push(at(&path, 1, &message));
                    plan.unreadable.insert(id);
                }
            },
            None => diagnostics.push(at(
                &path,
                1,
                "is not tasks/vN.N/<id>.toml or tasks/vN.N/accept/<id>.rs",
            )),
        }
    }
    (plan, diagnostics)
}

#[derive(Debug, PartialEq, Eq)]
enum Place {
    Task,
    Accept,
}

fn place_of(path: &str) -> Option<(Milestone, String, Place)> {
    let parts: Vec<&str> = path.split('/').collect();
    let (milestone, id, place) = match parts.as_slice() {
        [TASKS, milestone, file] => (milestone, file.strip_suffix(".toml")?, Place::Task),
        [TASKS, milestone, "accept", file] => (milestone, file.strip_suffix(".rs")?, Place::Accept),
        _ => return None,
    };
    Some((Milestone::parse(milestone)?, id.to_owned(), place))
}

fn read_repo(root: &Path) -> Result<Repo, String> {
    let mut sections = BTreeSet::new();
    let mut weeks = BTreeMap::new();
    let read = std::fs::read_dir(root.join(PLAN))
        .map_err(|reason| format!("cannot read {PLAN}/: {reason}"))?;
    for path in read.filter_map(|item| item.ok().map(|item| item.path())) {
        if path.extension().is_some_and(|ext| ext == "md") {
            let text = std::fs::read_to_string(&path)
                .map_err(|reason| format!("cannot read {}: {reason}", path.display()))?;
            sections.extend(sections_in(&text));
            weeks.extend(weeks_in(&text));
        }
    }
    let frozen = std::fs::read_to_string(root.join(FROZEN))
        .map_err(|reason| format!("cannot read {FROZEN}: {reason}"))?;
    Ok(Repo {
        sections,
        frozen: frozen_in(&frozen),
        adrs: adr::statuses(root),
        weeks,
    })
}

fn sections_in(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let number = match line.strip_prefix("### ") {
                Some(heading) => heading
                    .split_once(' ')
                    .map(|(number, _)| number)
                    .filter(|number| number.contains('.') && !number.ends_with('.')),
                None => line
                    .strip_prefix("## ")
                    .and_then(|heading| heading.split_once(". "))
                    .map(|(number, _)| number),
            }?;
            number
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
                .then(|| format!("§{number}"))
        })
        .collect()
}

fn weeks_in(text: &str) -> Vec<(Milestone, (u32, u32))> {
    text.lines()
        .filter_map(|line| {
            let heading = line.strip_prefix("### ")?;
            let name = heading.split([':', ' ']).next()?;
            let (_, range) = heading.split_once("weeks ")?;
            let (first, last) = range.trim_end_matches(')').split_once('–')?;
            Some((
                Milestone::parse(name)?,
                (first.parse().ok()?, last.parse().ok()?),
            ))
        })
        .collect()
}

fn frozen_in(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.split_whitespace().nth(1)?.strip_suffix(".json"))
        .map(str::to_owned)
        .collect()
}

fn about(planned: &Planned, problem: &str) -> Diagnostic {
    at(&planned.path, 1, problem)
}

fn at(path: &str, line: usize, problem: &str) -> Diagnostic {
    error(format!("{path}: {problem}")).at(Location::line(path, line))
}

fn error(message: String) -> Diagnostic {
    Diagnostic::error(CODE, message)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use vivuko_diag::Diagnostic;

    use super::{
        Milestone, Place, Plan, Repo, check, frozen_in, inspect, place_of, problems, read_files,
        read_repo, sections_in, sort_files, weeks_in,
    };

    pub(super) const BUILD: &str = include_str!("../../schemas/fixtures/task.v1/valid/build.toml");
    pub(super) const SPIKE: &str = include_str!("../../schemas/fixtures/task.v1/valid/spike.toml");
    pub(super) const ACCEPT: &str = "#[cfg(test)]\nmod tests {\n    #[vivuko::test]\n    async fn an_agent_lists_the_tools() {\n        assert_eq!(tools().await, [\"posts\"]);\n    }\n}\n";

    pub(super) fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    pub(super) fn clean() -> BTreeMap<String, String> {
        let server_fn = BUILD
            .replace("id = \"mcp-endpoint\"", "id = \"server-fn\"")
            .replace("week = 7", "week = 6")
            .replace("codes = [\"R4003\"]", "codes = [\"S0301\"]")
            .replace("freezes = []", "freezes = [\"rpc.v1\"]")
            .replace("depends_on = [\"server-fn\"]", "depends_on = []");
        [
            ("tasks/v0.1/mcp-endpoint.toml", BUILD),
            ("tasks/v0.1/server-fn.toml", server_fn.as_str()),
            ("tasks/v0.1/rustc-remap.toml", SPIKE),
            ("tasks/v0.1/accept/mcp-endpoint.rs", ACCEPT),
            ("tasks/v0.1/accept/server-fn.rs", ACCEPT),
        ]
        .into_iter()
        .map(|(path, text)| (path.to_owned(), text.to_owned()))
        .collect()
    }

    pub(super) fn plan(files: BTreeMap<String, String>) -> Plan {
        let (plan, diagnostics) = sort_files(files);
        assert_eq!(diagnostics, Vec::<Diagnostic>::new());
        plan
    }

    pub(super) fn repo() -> Repo {
        let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        Repo {
            sections: set(&["§11", "§18.2", "§25.4"]),
            frozen: set(&["manifest.v1"]),
            adrs: BTreeMap::from([
                ("ADR-0001".to_owned(), "proposed".to_owned()),
                ("ADR-0002".to_owned(), "accepted".to_owned()),
            ]),
            weeks: BTreeMap::from([
                (Milestone { major: 0, minor: 1 }, (3, 10)),
                (Milestone { major: 0, minor: 2 }, (11, 18)),
            ]),
        }
    }

    pub(super) fn edited(path: &str, from: &str, to: &str) -> BTreeMap<String, String> {
        let mut files = clean();
        let text = files.get_mut(path).unwrap();
        assert!(text.contains(from), "{path} has no {from}");
        *text = text.replace(from, to);
        files
    }

    pub(super) fn messages(files: BTreeMap<String, String>) -> Vec<String> {
        let (plan, mut diagnostics) = sort_files(files);
        diagnostics.extend(problems(&plan, &repo()));
        diagnostics
            .into_iter()
            .map(|diagnostic| {
                assert_eq!(diagnostic.code, "G1-TASK-ENTRY");
                diagnostic.message
            })
            .collect()
    }

    #[test]
    fn repository_tasks_are_valid() {
        assert_eq!(inspect(root()).2, Vec::<Diagnostic>::new());
    }

    #[test]
    fn a_folder_without_tasks_has_no_findings() {
        assert_eq!(check(&root().join("docs")), Vec::<Diagnostic>::new());
    }

    #[test]
    fn files_outside_the_two_places_are_read_and_named() {
        let (files, unread) = read_files(&root().join("xtask/src"));
        let (plan, diagnostics) = sort_files(files);

        assert_eq!(unread, Vec::<Diagnostic>::new());
        assert!(plan.tasks.is_empty() && plan.accepts.is_empty());
        assert_eq!(
            diagnostics[0].message,
            "tasks/accept.rs: is not tasks/vN.N/<id>.toml or tasks/vN.N/accept/<id>.rs"
        );
    }

    #[test]
    fn a_clean_set_of_tasks_passes() {
        assert_eq!(messages(clean()), Vec::<String>::new());
    }

    #[test]
    fn a_file_named_after_another_id_is_named() {
        let mut files = clean();
        let spike = files.remove("tasks/v0.1/rustc-remap.toml").unwrap();
        files.insert("tasks/v0.1/remap.toml".to_owned(), spike);

        assert_eq!(
            messages(files),
            ["tasks/v0.1/remap.toml: holds `rustc-remap`; name it rustc-remap.toml"]
        );
    }

    #[test]
    fn a_broken_task_file_is_reported_once_and_not_through_its_dependents() {
        let files = edited("tasks/v0.1/server-fn.toml", "week = 6", "wek = 6");

        let found = messages(files);

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("unknown field `wek`"), "{found:?}");
    }

    #[test]
    fn files_have_two_possible_places() {
        let v01 = Milestone { major: 0, minor: 1 };

        assert_eq!(
            place_of("tasks/v0.1/a-b.toml"),
            Some((v01, "a-b".to_owned(), Place::Task))
        );
        assert_eq!(
            place_of("tasks/v0.1/accept/a-b.rs"),
            Some((v01, "a-b".to_owned(), Place::Accept))
        );
        for path in [
            "tasks/a.toml",
            "tasks/0.1/a.toml",
            "tasks/v0.01/a.toml",
            "tasks/v0.1/a.rs",
            "tasks/v0.1/accept/a.toml",
            "tasks/v0.1/accept/a/b.rs",
        ] {
            assert_eq!(place_of(path), None, "{path}");
        }
    }

    #[test]
    fn milestones_compare_by_number() {
        let parse = |name| Milestone::parse(name).unwrap();

        assert!(parse("v0.2") < parse("v0.10"));
        assert!(parse("v0.10") < parse("v1.0"));
    }

    #[test]
    fn only_numbered_headings_are_sections() {
        let text = "# 9. Title\n## 25. Build Kit\n### 25.1 Ready\n### 1. Rule lifecycle\n## E1 · Dev\n### Example 2.1\n";

        assert_eq!(sections_in(text), ["§25", "§25.1"]);
    }

    #[test]
    fn milestone_weeks_come_from_the_roadmap_headings() {
        let text = "### v0.1: Server Core (weeks 3–10)\n### v1.1 (1-dev default, ~weeks 53–62)\n## v0.2 · Forms (weeks 11–18)\n### 25.1 Ready\n";

        assert_eq!(
            weeks_in(text),
            [
                (Milestone { major: 0, minor: 1 }, (3, 10)),
                (Milestone { major: 1, minor: 1 }, (53, 62)),
            ]
        );
    }

    #[test]
    fn frozen_names_drop_the_hash_and_the_extension() {
        assert_eq!(
            frozen_in("d93197  bug.v1.json\nf3f076  diag.v1.json\n"),
            BTreeSet::from(["bug.v1".to_owned(), "diag.v1".to_owned()])
        );
    }

    #[test]
    fn the_repository_has_sections_frozen_specs_and_decisions() {
        let repo = read_repo(root()).unwrap();

        assert!(repo.sections.contains("§25.8"));
        assert!(repo.frozen.contains("diag.v1"));
        assert_eq!(
            repo.weeks.get(&Milestone { major: 0, minor: 1 }),
            Some(&(3, 10))
        );
        assert_eq!(
            repo.adrs.get("ADR-0004").map(String::as_str),
            Some("accepted")
        );
    }
}
