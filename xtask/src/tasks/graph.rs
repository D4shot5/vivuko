use std::collections::{BTreeMap, BTreeSet};

use vivuko_diag::{Diagnostic, Location};

use super::format::Kind;
use super::{Plan, Planned, READY, Repo, about, at};

type ById<'a> = BTreeMap<&'a str, &'a Planned>;

pub(super) fn problems(plan: &Plan, repo: &Repo) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut by_id = ById::new();
    let mut codes = BTreeMap::new();
    let mut specs = BTreeMap::new();
    for planned in &plan.tasks {
        let task = &planned.task;
        if let Some(first) = by_id.get(task.id.as_str()) {
            diagnostics.push(about(
                planned,
                &format!("id `{}` is taken by {}", task.id, first.path),
            ));
        } else {
            by_id.insert(&task.id, planned);
        }
        diagnostics.extend(taken(planned, "codes", &task.codes, &mut codes));
        diagnostics.extend(taken(planned, "freezes", &task.freezes, &mut specs));
    }
    for planned in &plan.tasks {
        let found = [
            dependencies(planned, &by_id, &plan.unreadable),
            cycle(planned, &by_id),
            reads(planned, &by_id, repo),
            references(planned, repo),
            weeks(planned, repo),
        ];
        diagnostics.extend(
            found
                .iter()
                .flatten()
                .map(|problem| about(planned, problem)),
        );
    }
    diagnostics.extend(accept_files(plan));
    diagnostics
}

pub(super) fn readiness(plan: &Plan, repo: &Repo) -> Vec<Diagnostic> {
    if plan.tasks.is_empty() {
        return vec![
            Diagnostic::error(
                READY,
                "tasks/ holds no readable task, so there is no plan to check",
            )
            .with_fix("write the milestone's tasks as tasks/vN.N/<id>.toml (schemas/task.v1.json)"),
        ];
    }
    let mut diagnostics = Vec::new();
    for planned in &plan.tasks {
        for id in &planned.task.adrs {
            if let Some(status) = repo.adrs.get(id)
                && status != "accepted"
            {
                diagnostics.push(
                    Diagnostic::error(
                        READY,
                        format!("{}: {id} is `{status}`, not accepted", planned.path),
                    )
                    .at(Location::line(planned.path.as_str(), 1)),
                );
            }
        }
    }
    diagnostics
}

fn taken<'a>(
    planned: &'a Planned,
    field: &str,
    values: &'a [String],
    owners: &mut BTreeMap<&'a str, &'a str>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for value in values {
        let owner = *owners.entry(value).or_insert(&planned.path);
        if owner != planned.path {
            diagnostics.push(about(
                planned,
                &format!("{field} `{value}` is already in {owner}"),
            ));
        }
    }
    diagnostics
}

fn dependencies(planned: &Planned, by_id: &ById<'_>, unreadable: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    for id in &planned.task.depends_on {
        if *id == planned.task.id {
            problems.push("depends_on names the task itself".to_owned());
            continue;
        }
        let Some(other) = by_id.get(id.as_str()) else {
            if !unreadable.contains(id) {
                problems.push(format!("depends_on `{id}` is not a task"));
            }
            continue;
        };
        if other.milestone > planned.milestone {
            problems.push(format!(
                "depends_on `{id}` is in the later milestone {}",
                other.milestone
            ));
        } else if other.task.week > planned.task.week {
            problems.push(format!(
                "depends_on `{id}` is planned for week {}, after week {}",
                other.task.week, planned.task.week
            ));
        }
    }
    problems
}

fn cycle(planned: &Planned, by_id: &ById<'_>) -> Vec<String> {
    let id = planned.task.id.as_str();
    let before = reachable(id, by_id);
    if !before.contains(id) {
        return Vec::new();
    }
    let members: Vec<&str> = before
        .into_iter()
        .filter(|other| reachable(other, by_id).contains(id))
        .collect();
    if members.first() == Some(&id) {
        vec![format!(
            "depends_on makes a cycle of `{}`",
            members.join("`, `")
        )]
    } else {
        Vec::new()
    }
}

fn reachable<'a>(id: &str, by_id: &ById<'a>) -> BTreeSet<&'a str> {
    let mut found = BTreeSet::new();
    let mut open = vec![id];
    while let Some(current) = open.pop() {
        let Some(planned) = by_id.get(current) else {
            continue;
        };
        for next in &planned.task.depends_on {
            if next != current && by_id.contains_key(next.as_str()) && found.insert(next.as_str()) {
                open.push(next);
            }
        }
    }
    found
}

fn reads(planned: &Planned, by_id: &ById<'_>, repo: &Repo) -> Vec<String> {
    let id = planned.task.id.as_str();
    let before = reachable(id, by_id);
    let frozen_before: BTreeSet<&String> = before
        .iter()
        .filter(|other| **other != id)
        .filter_map(|other| by_id.get(other))
        .flat_map(|other| &other.task.freezes)
        .collect();
    planned
        .task
        .reads
        .iter()
        .filter(|spec| !repo.frozen.contains(*spec) && !frozen_before.contains(spec))
        .map(|spec| {
            format!(
                "reads `{spec}`, which is not in schemas/frozen.sha256 and which no task it depends on freezes"
            )
        })
        .collect()
}

fn references(planned: &Planned, repo: &Repo) -> Vec<String> {
    let mut problems = Vec::new();
    for section in &planned.task.plan {
        if !repo.sections.contains(section) {
            problems.push(format!(
                "plan `{section}` is not a numbered heading in docs/plan/"
            ));
        }
    }
    for id in &planned.task.adrs {
        if !repo.adrs.contains_key(id) {
            problems.push(format!("adrs `{id}` is not in docs/decisions/"));
        }
    }
    problems
}

fn weeks(planned: &Planned, repo: &Repo) -> Vec<String> {
    let week = planned.task.week;
    match repo.weeks.get(&planned.milestone) {
        Some((first, last)) if (*first..=*last).contains(&week) => Vec::new(),
        Some((first, last)) => vec![format!(
            "week {week} is outside {}, which has weeks {first} to {last}",
            planned.milestone
        )],
        None => vec![format!(
            "docs/plan/ has no heading `### {}: … (weeks A–B)`",
            planned.milestone
        )],
    }
}

fn accept_files(plan: &Plan) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for planned in &plan.tasks {
        let has_file = plan
            .accepts
            .iter()
            .any(|file| file.milestone == planned.milestone && file.id == planned.task.id);
        if planned.task.kind == Kind::Build && !has_file {
            diagnostics.push(about(
                planned,
                &format!(
                    "has no accept file tasks/{}/accept/{}.rs",
                    planned.milestone, planned.task.id
                ),
            ));
        }
    }
    for file in &plan.accepts {
        let owner = plan
            .tasks
            .iter()
            .find(|planned| planned.milestone == file.milestone && planned.task.id == file.id);
        let problem = match owner {
            Some(planned) if planned.task.kind == Kind::Spike => {
                "belongs to a spike, which is judged by its `pass` line"
            }
            None if !plan.unreadable.contains(&file.id) => "has no task with this id",
            Some(_) | None => continue,
        };
        diagnostics.push(at(&file.path, 1, problem));
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::tests::{ACCEPT, clean, edited, messages, plan, repo};
    use super::super::{Plan, READY};
    use super::readiness;

    const MCP: &str = "tasks/v0.1/mcp-endpoint.toml";
    const SERVER: &str = "tasks/v0.1/server-fn.toml";
    const SPIKE: &str = "tasks/v0.1/rustc-remap.toml";

    fn with(path: &str, text: &str) -> BTreeMap<String, String> {
        let mut files = clean();
        files.insert(path.to_owned(), text.to_owned());
        files
    }

    fn in_week(text: &str, week: u32) -> String {
        text.lines()
            .map(|line| {
                if line.starts_with("week = ") {
                    format!("week = {week}\n")
                } else {
                    format!("{line}\n")
                }
            })
            .collect()
    }

    fn moved(id: &str, milestone: &str, week: u32) -> BTreeMap<String, String> {
        let mut files = clean();
        for (from, to) in [
            (
                format!("tasks/v0.1/{id}.toml"),
                format!("tasks/{milestone}/{id}.toml"),
            ),
            (
                format!("tasks/v0.1/accept/{id}.rs"),
                format!("tasks/{milestone}/accept/{id}.rs"),
            ),
        ] {
            let text = files.remove(&from).unwrap();
            files.insert(to, in_week(&text, week));
        }
        files
    }

    #[test]
    fn an_id_is_unique_across_milestones() {
        let spike = clean()
            .remove(SPIKE)
            .unwrap()
            .replace("week = 3", "week = 11");

        assert_eq!(
            messages(with("tasks/v0.2/rustc-remap.toml", &spike)),
            [
                "tasks/v0.2/rustc-remap.toml: id `rustc-remap` is taken by tasks/v0.1/rustc-remap.toml"
            ]
        );
    }

    #[test]
    fn a_code_and_a_spec_have_one_task() {
        assert_eq!(
            messages(edited(SERVER, "\"S0301\"", "\"R4003\"")),
            ["tasks/v0.1/server-fn.toml: codes `R4003` is already in tasks/v0.1/mcp-endpoint.toml"]
        );
        assert_eq!(
            messages(edited(MCP, "freezes = []", "freezes = [\"rpc.v1\"]")),
            [
                "tasks/v0.1/server-fn.toml: freezes `rpc.v1` is already in tasks/v0.1/mcp-endpoint.toml"
            ]
        );
    }

    #[test]
    fn a_dependency_exists_and_is_another_task() {
        assert_eq!(
            messages(edited(MCP, "[\"server-fn\"]", "[\"router\"]")),
            ["tasks/v0.1/mcp-endpoint.toml: depends_on `router` is not a task"]
        );
        assert_eq!(
            messages(edited(MCP, "[\"server-fn\"]", "[\"mcp-endpoint\"]")),
            ["tasks/v0.1/mcp-endpoint.toml: depends_on names the task itself"]
        );
    }

    #[test]
    fn a_dependency_is_not_planned_later() {
        assert_eq!(
            messages(moved("server-fn", "v0.2", 11)),
            ["tasks/v0.1/mcp-endpoint.toml: depends_on `server-fn` is in the later milestone v0.2"]
        );
        assert_eq!(
            messages(edited(SERVER, "week = 6", "week = 8")),
            [
                "tasks/v0.1/mcp-endpoint.toml: depends_on `server-fn` is planned for week 8, after week 7"
            ]
        );
        assert_eq!(
            messages(moved("mcp-endpoint", "v0.2", 11)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_week_belongs_to_its_milestone() {
        assert_eq!(
            messages(edited(MCP, "week = 7", "week = 11")),
            ["tasks/v0.1/mcp-endpoint.toml: week 11 is outside v0.1, which has weeks 3 to 10"]
        );
        assert_eq!(
            messages(moved("mcp-endpoint", "v0.2", 7)),
            ["tasks/v0.2/mcp-endpoint.toml: week 7 is outside v0.2, which has weeks 11 to 18"]
        );
        assert_eq!(
            messages(moved("mcp-endpoint", "v0.3", 19)),
            ["tasks/v0.3/mcp-endpoint.toml: docs/plan/ has no heading `### v0.3: … (weeks A–B)`"]
        );
    }

    #[test]
    fn a_cycle_is_reported_once_with_its_members() {
        let mut files = edited(SERVER, "depends_on = []", "depends_on = [\"mcp-endpoint\"]");
        let server = files.get_mut(SERVER).unwrap();
        *server = server.replace("week = 6", "week = 7");

        assert_eq!(
            messages(files),
            [
                "tasks/v0.1/mcp-endpoint.toml: depends_on makes a cycle of `mcp-endpoint`, `server-fn`"
            ]
        );
    }

    #[test]
    fn a_spec_is_frozen_before_a_task_reads_it() {
        let reads_rpc = edited(MCP, "[\"manifest.v1\"]", "[\"rpc.v1\"]");
        let mut independent = reads_rpc.clone();
        let mcp = independent.get_mut(MCP).unwrap();
        *mcp = mcp.replace("[\"server-fn\"]", "[]");

        assert_eq!(messages(reads_rpc), Vec::<String>::new());
        assert_eq!(
            messages(independent),
            [
                "tasks/v0.1/mcp-endpoint.toml: reads `rpc.v1`, which is not in schemas/frozen.sha256 and which no task it depends on freezes"
            ]
        );
    }

    #[test]
    fn a_spec_frozen_further_back_can_be_read() {
        let mut files = edited(MCP, "[\"manifest.v1\"]", "[\"state.v1\"]");
        let spike = files.get_mut(SPIKE).unwrap();
        spike.push_str("freezes = [\"state.v1\"]\n");
        let server = files.get_mut(SERVER).unwrap();
        *server = server.replace("depends_on = []", "depends_on = [\"rustc-remap\"]");

        assert_eq!(messages(files), Vec::<String>::new());
    }

    #[test]
    fn sections_and_decisions_exist() {
        assert_eq!(
            messages(edited(MCP, "§18.2", "§18.20")),
            ["tasks/v0.1/mcp-endpoint.toml: plan `§18.20` is not a numbered heading in docs/plan/"]
        );
        assert_eq!(
            messages(edited(SPIKE, "spike = ", "adrs = [\"ADR-0099\"]\nspike = ")),
            ["tasks/v0.1/rustc-remap.toml: adrs `ADR-0099` is not in docs/decisions/"]
        );
    }

    #[test]
    fn accept_files_and_build_tasks_come_in_pairs() {
        let mut without = clean();
        without.remove("tasks/v0.1/accept/server-fn.rs");

        assert_eq!(
            messages(without),
            ["tasks/v0.1/server-fn.toml: has no accept file tasks/v0.1/accept/server-fn.rs"]
        );
        assert_eq!(
            messages(with("tasks/v0.1/accept/router.rs", ACCEPT)),
            ["tasks/v0.1/accept/router.rs: has no task with this id"]
        );
        assert_eq!(
            messages(with("tasks/v0.1/accept/rustc-remap.rs", ACCEPT)),
            [
                "tasks/v0.1/accept/rustc-remap.rs: belongs to a spike, which is judged by its `pass` line"
            ]
        );
    }

    #[test]
    fn a_plan_is_ready_when_it_has_tasks_and_its_decisions_are_accepted() {
        let open = plan(edited(MCP, "\"ADR-0002\"", "\"ADR-0001\""));
        let found = readiness(&open, &repo());
        let empty = readiness(&Plan::default(), &repo());

        assert_eq!(readiness(&plan(clean()), &repo()), []);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].code.as_str(), found[0].message.as_str()),
            (
                READY,
                "tasks/v0.1/mcp-endpoint.toml: ADR-0001 is `proposed`, not accepted"
            )
        );
        assert_eq!(
            empty.iter().map(|d| d.message.as_str()).collect::<Vec<_>>(),
            ["tasks/ holds no readable task, so there is no plan to check"]
        );
    }
}
