use std::collections::BTreeMap;

use super::format::{Kind, Lane};
use super::{Plan, Planned, accept};

#[derive(Debug, Default, Clone, Copy)]
struct Load {
    dev: f64,
    agents: f64,
}

impl Load {
    fn add(&mut self, lane: Lane, days: f64) {
        match lane {
            Lane::Dev => self.dev += days,
            Lane::Agents => self.agents += days,
        }
    }

    fn row(self, label: &str) -> String {
        format!("  {label:<8} {:>5.1} {:>7.1}\n", self.dev, self.agents)
    }
}

pub(super) fn load_table(plan: &Plan) -> String {
    let mut milestones: BTreeMap<_, BTreeMap<u32, Load>> = BTreeMap::new();
    for Planned {
        milestone, task, ..
    } in &plan.tasks
    {
        milestones
            .entry(*milestone)
            .or_default()
            .entry(task.week)
            .or_default()
            .add(task.lane, task.days);
    }
    let mut rows = Vec::new();
    for (milestone, weeks) in milestones {
        let mut total = Load::default();
        rows.push(format!(
            "\n{milestone} load in days\n  {:<8} {:>5} {:>7}\n",
            "week", "dev", "agents"
        ));
        for (week, load) in weeks {
            total.add(Lane::Dev, load.dev);
            total.add(Lane::Agents, load.agents);
            rows.push(load.row(&week.to_string()));
        }
        rows.push(total.row("total"));
    }
    rows.concat()
}

pub(super) fn test_list(plan: &Plan) -> String {
    let mut tasks: Vec<&Planned> = plan.tasks.iter().collect();
    tasks.sort_by_key(|planned| {
        (
            planned.task.week,
            planned.task.lane.name(),
            planned.task.id.as_str(),
        )
    });
    tasks
        .into_iter()
        .map(|planned| entry(plan, planned))
        .collect()
}

fn entry(plan: &Plan, planned: &Planned) -> String {
    let task = &planned.task;
    let lines = match task.kind {
        Kind::Spike => vec![format!(
            "pass: {}",
            task.pass.as_deref().unwrap_or_default()
        )],
        Kind::Build => tests_of(plan, planned),
    };
    let title = format!(
        "{} {} {}: {}",
        task.week,
        task.lane.name(),
        task.id,
        task.title
    );
    format!("{title}\n  {}\n", lines.join("\n  "))
}

fn tests_of(plan: &Plan, planned: &Planned) -> Vec<String> {
    let names: Vec<String> = plan
        .accepts
        .iter()
        .filter(|file| file.milestone == planned.milestone && file.id == planned.task.id)
        .flat_map(|file| accept::test_names(&file.text))
        .map(|name| name.replace('_', " "))
        .collect();
    if names.is_empty() {
        vec!["(no tests)".to_owned()]
    } else {
        names
    }
}

#[cfg(test)]
mod tests {
    use super::super::Plan;
    use super::super::tests::{clean, edited, plan};
    use super::{load_table, test_list};

    #[test]
    fn the_load_table_adds_days_per_week_and_lane() {
        let files = edited("tasks/v0.1/server-fn.toml", "\"dev\"", "\"agents\"");

        assert_eq!(
            load_table(&plan(files)),
            "\nv0.1 load in days\n  week       dev  agents\n  3          1.5     0.0\n  6          0.0     2.0\n  7          2.0     0.0\n  total      3.5     2.0\n"
        );
        assert_eq!(load_table(&Plan::default()), "");
    }

    #[test]
    fn the_test_list_reads_in_order_of_week_lane_and_id() {
        let mut files = edited("tasks/v0.1/server-fn.toml", "week = 6", "week = 7");
        let server = files.get_mut("tasks/v0.1/server-fn.toml").unwrap();
        *server = server.replace("\"dev\"", "\"agents\"");

        assert_eq!(
            test_list(&plan(files)),
            "3 dev rustc-remap: Map rustc errors back to the user's lines\n  pass: 10 fixture errors land on the user's line\n7 agents server-fn: Serve tools on a stateless /mcp\n  an agent lists the tools\n7 dev mcp-endpoint: Serve tools on a stateless /mcp\n  an agent lists the tools\n"
        );
    }

    #[test]
    fn a_task_without_tests_says_so() {
        let mut files = clean();
        files.remove("tasks/v0.1/accept/server-fn.rs");

        assert!(
            test_list(&plan(files))
                .contains("6 dev server-fn: Serve tools on a stateless /mcp\n  (no tests)\n")
        );
    }
}
