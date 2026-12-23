use std::collections::BTreeSet;

use serde::Deserialize;
use vivuko_diag::Family;

const DAYS: [f64; 4] = [0.5, 1.0, 1.5, 2.0];
const LAST_WEEK: u32 = 104;
const SURFACES: [&str; 3] = ["mcp", "cli", "none"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Build,
    Spike,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Lane {
    Agents,
    Dev,
}

impl Lane {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Dev => "dev",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Task {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) kind: Kind,
    pub(super) week: u32,
    pub(super) lane: Lane,
    pub(super) days: f64,
    goal: String,
    #[serde(default)]
    crates: Vec<String>,
    #[serde(default)]
    paths: Vec<String>,
    api: Option<String>,
    #[serde(default)]
    pub(super) codes: Vec<String>,
    pub(super) plan: Vec<String>,
    #[serde(default)]
    pub(super) reads: Vec<String>,
    #[serde(default)]
    pub(super) freezes: Vec<String>,
    #[serde(default)]
    pub(super) adrs: Vec<String>,
    #[serde(default)]
    pub(super) depends_on: Vec<String>,
    agent_surface: String,
    skill: Option<String>,
    spike: Option<String>,
    pub(super) pass: Option<String>,
    fallback: Option<String>,
}

pub(super) fn parse(text: &str) -> Result<Task, String> {
    toml::from_str(text).map_err(|reason| format!("not vivuko.task/1: {}", reason.message()))
}

pub(super) fn problems(task: &Task) -> Vec<String> {
    let mut problems = Vec::new();
    basics(task, &mut problems);
    kind(task, &mut problems);
    place(task, &mut problems);
    names(task, &mut problems);
    surface(task, &mut problems);
    repeats(task, &mut problems);
    problems
}

fn basics(task: &Task, problems: &mut Vec<String>) {
    if !is_kebab(&task.id) {
        problems.push(format!("id `{}` is not kebab-case", task.id));
    }
    for (field, value) in [
        ("title", Some(&task.title)),
        ("goal", Some(&task.goal)),
        ("api", task.api.as_ref()),
    ] {
        if value.is_some_and(|text| text.trim().is_empty()) {
            problems.push(format!("{field} is empty"));
        }
    }
    if !(1..=LAST_WEEK).contains(&task.week) {
        problems.push(format!("week `{}` is not 1 to {LAST_WEEK}", task.week));
    }
    if !DAYS
        .iter()
        .any(|days| (days - task.days).abs() < f64::EPSILON)
    {
        problems.push(format!(
            "days `{}` is not 0.5, 1, 1.5 or 2; split a bigger task",
            task.days
        ));
    }
    if task.plan.is_empty() {
        problems.push("plan names no section".to_owned());
    }
}

fn kind(task: &Task, problems: &mut Vec<String>) {
    let spike_fields = [
        ("spike", &task.spike),
        ("pass", &task.pass),
        ("fallback", &task.fallback),
    ];
    match task.kind {
        Kind::Build => {
            if task.api.is_none() {
                problems.push("a build task needs `api`".to_owned());
            }
            for (field, value) in spike_fields {
                if value.is_some() {
                    problems.push(format!("a build task can't have `{field}`"));
                }
            }
        }
        Kind::Spike => {
            for (field, value) in spike_fields {
                if value.as_ref().is_none_or(|text| text.trim().is_empty()) {
                    problems.push(format!("a spike needs `{field}`"));
                }
            }
            if let Some(spike) = &task.spike
                && !spike.trim().is_empty()
                && !is_spike(spike)
            {
                problems.push(format!("spike `{spike}` is not S and a number"));
            }
        }
    }
}

fn place(task: &Task, problems: &mut Vec<String>) {
    if task.crates.is_empty() && task.paths.is_empty() {
        problems.push("crates and paths are both empty".to_owned());
    }
    for name in &task.crates {
        if !["xtask", "vivuko"].contains(&name.as_str()) && !is_vivuko_name(name) {
            problems.push(format!(
                "crates `{name}` is not xtask, vivuko or vivuko-<kebab-case>"
            ));
        }
    }
    for path in &task.paths {
        if path.is_empty()
            || path.starts_with('/')
            || path.contains(['\\', ':'])
            || path.split('/').any(|part| part == "..")
        {
            problems.push(format!(
                "paths `{path}` is not a relative path inside the repo"
            ));
        }
    }
}

fn names(task: &Task, problems: &mut Vec<String>) {
    for code in &task.codes {
        if !matches!(
            Family::of(code),
            Some(Family::Static | Family::Runtime | Family::Dev | Family::Guard)
        ) {
            problems.push(format!(
                "codes `{code}` fits none of S0nnn, Rnnnn, D0nnn and G<layer>-<NAME>"
            ));
        }
    }
    for spec in &task.freezes {
        if !is_spec(spec) {
            problems.push(format!("freezes `{spec}` is not <name>.v<number>"));
        }
    }
}

fn surface(task: &Task, problems: &mut Vec<String>) {
    let surface = &task.agent_surface;
    let kind = surface
        .split_once(": ")
        .filter(|(kind, what)| SURFACES.contains(kind) && !what.trim().is_empty())
        .map(|(kind, _)| kind);
    match kind {
        None => problems.push(format!(
            "agent_surface `{surface}` is not `mcp: `, `cli: ` or `none: ` and what it offers or why not"
        )),
        Some(kind) if kind != "none" && task.skill.is_none() => problems.push(format!(
            "agent_surface `{kind}` needs the `skill` that teaches it"
        )),
        Some(_) => {}
    }
    if let Some(skill) = &task.skill
        && !is_vivuko_name(skill)
    {
        problems.push(format!("skill `{skill}` is not vivuko-<kebab-case>"));
    }
}

fn repeats(task: &Task, problems: &mut Vec<String>) {
    for (field, values) in [
        ("crates", &task.crates),
        ("paths", &task.paths),
        ("codes", &task.codes),
        ("plan", &task.plan),
        ("reads", &task.reads),
        ("freezes", &task.freezes),
        ("adrs", &task.adrs),
        ("depends_on", &task.depends_on),
    ] {
        let mut seen = BTreeSet::new();
        for value in values {
            if !seen.insert(value) {
                problems.push(format!("{field} lists `{value}` twice"));
            }
        }
    }
}

fn is_kebab(text: &str) -> bool {
    text.split('-').all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

fn is_vivuko_name(name: &str) -> bool {
    name.strip_prefix("vivuko-").is_some_and(is_kebab)
}

fn is_spike(spike: &str) -> bool {
    spike.strip_prefix('S').is_some_and(is_number)
}

fn is_spec(spec: &str) -> bool {
    spec.rsplit_once(".v")
        .is_some_and(|(name, version)| is_kebab(name) && is_number(version))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{BUILD, SPIKE};
    use super::{parse, problems};

    fn found(text: &str, from: &str, to: &str) -> Vec<String> {
        assert!(text.contains(from), "the fixture has no {from}");
        problems(&parse(&text.replace(from, to)).unwrap())
    }

    fn rejected(text: &str, from: &str, to: &str) -> String {
        assert!(text.contains(from), "the fixture has no {from}");
        parse(&text.replace(from, to)).unwrap_err()
    }

    #[test]
    fn the_fixtures_are_clean() {
        for text in [BUILD, SPIKE] {
            assert_eq!(problems(&parse(text).unwrap()), Vec::<String>::new());
        }
    }

    #[test]
    fn unknown_and_missing_fields_and_values_are_rejected() {
        for (from, to, message) in [
            (
                "title =",
                "owner = \"me\"\ntitle =",
                "unknown field `owner`",
            ),
            ("agent_surface =", "surface =", "unknown field `surface`"),
            ("week = 7\n", "", "missing field `week`"),
            ("\"build\"", "\"chore\"", "unknown variant `chore`"),
            ("\"dev\"", "\"docs\"", "unknown variant `docs`"),
        ] {
            let error = rejected(BUILD, from, to);
            assert!(
                error.starts_with("not vivuko.task/1: ") && error.contains(message),
                "{error}"
            );
        }
    }

    #[test]
    fn each_bad_value_is_named() {
        for (from, to, message) in [
            ("\"mcp-endpoint\"", "\"MCP\"", "id `MCP` is not kebab-case"),
            (
                "\"Serve tools on a stateless /mcp\"",
                "\" \"",
                "title is empty",
            ),
            ("week = 7", "week = 105", "week `105` is not 1 to 104"),
            ("week = 7", "week = 0", "week `0` is not 1 to 104"),
            (
                "days = 2.0",
                "days = 3",
                "days `3` is not 0.5, 1, 1.5 or 2; split a bigger task",
            ),
            ("[\"§11\", \"§18.2\"]", "[]", "plan names no section"),
            (
                "crates = [\"vivuko-agent\"]",
                "crates = []",
                "crates and paths are both empty",
            ),
            (
                "crates = [\"vivuko-agent\"]",
                "crates = [\"agent\"]",
                "crates `agent` is not xtask, vivuko or vivuko-<kebab-case>",
            ),
            (
                "paths = []",
                "paths = [\"../other\"]",
                "paths `../other` is not a relative path inside the repo",
            ),
            (
                "\"R4003\"",
                "\"X4003\"",
                "codes `X4003` fits none of S0nnn, Rnnnn, D0nnn and G<layer>-<NAME>",
            ),
            (
                "\"R4003\"",
                "\"APP-POSTS\"",
                "codes `APP-POSTS` fits none of S0nnn, Rnnnn, D0nnn and G<layer>-<NAME>",
            ),
            (
                "\"R4003\"",
                "\"R4003\", \"R4003\"",
                "codes lists `R4003` twice",
            ),
            (
                "freezes = []",
                "freezes = [\"rpc\"]",
                "freezes `rpc` is not <name>.v<number>",
            ),
            (
                "\"mcp: tools/list, tools/call\"",
                "\"web: a page\"",
                "agent_surface `web: a page` is not `mcp: `, `cli: ` or `none: ` and what it offers or why not",
            ),
            (
                "\"mcp: tools/list, tools/call\"",
                "\"none: \"",
                "agent_surface `none: ` is not `mcp: `, `cli: ` or `none: ` and what it offers or why not",
            ),
            (
                "skill = \"vivuko-server-fns-tools\"\n",
                "",
                "agent_surface `mcp` needs the `skill` that teaches it",
            ),
            (
                "\"vivuko-server-fns-tools\"",
                "\"fw-docs\"",
                "skill `fw-docs` is not vivuko-<kebab-case>",
            ),
        ] {
            assert_eq!(found(BUILD, from, to), [message]);
        }
    }

    #[test]
    fn a_build_task_has_an_api_and_no_spike_fields() {
        let without_api = BUILD.split("api = ").next().unwrap().to_owned()
            + "plan = [\"§11\"]\nagent_surface = \"none: internal\"\n";

        assert_eq!(
            problems(&parse(&without_api).unwrap()),
            ["a build task needs `api`"]
        );
        for field in ["spike", "pass", "fallback"] {
            assert_eq!(
                found(BUILD, "freezes =", &format!("{field} = \"S4\"\nfreezes =")),
                [format!("a build task can't have `{field}`")]
            );
        }
    }

    #[test]
    fn a_spike_names_its_question_pass_mark_and_fallback() {
        for (from, to, message) in [
            ("spike = \"S5\"\n", "", "a spike needs `spike`"),
            (
                "spike = \"S5\"",
                "spike = \"remap\"",
                "spike `remap` is not S and a number",
            ),
        ] {
            assert_eq!(found(SPIKE, from, to), [message]);
        }
        let mut spike = parse(SPIKE).unwrap();
        spike.pass = Some(" ".to_owned());
        spike.fallback = None;
        assert_eq!(
            problems(&spike),
            ["a spike needs `pass`", "a spike needs `fallback`"]
        );
    }
}
