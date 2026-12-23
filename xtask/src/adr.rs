use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use vivuko_diag::{Diagnostic, Location};

use crate::{rules, skills};

const DECISIONS: &str = "docs/decisions";
const CODE: &str = "G1-ADR-ENTRY";
const NOT_ADRS: [&str; 2] = ["README.md", "TEMPLATE.md"];
const REQUIRED: [&str; 7] = [
    "id",
    "title",
    "status",
    "date",
    "owner",
    "review_by",
    "revisit_when",
];
const OPTIONAL: [&str; 1] = ["superseded_by"];
const STATUSES: [&str; 4] = ["proposed", "accepted", "superseded", "rejected"];
const SECTIONS: [&str; 4] = [
    "## Context",
    "## Decision",
    "## Alternatives considered",
    "## Consequences",
];

pub(crate) struct Adr {
    path: String,
    number: String,
    text: String,
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (adrs, mut diagnostics) = load(root);
    let ids: BTreeSet<String> = adrs
        .iter()
        .map(|adr| format!("ADR-{}", adr.number))
        .collect();
    let mut numbers = BTreeMap::new();
    for adr in &adrs {
        if let Some(first) = numbers.insert(adr.number.as_str(), adr.path.as_str()) {
            diagnostics.push(
                error(format!(
                    "{} and {first} share the number {}",
                    adr.path, adr.number
                ))
                .at(Location::line(adr.path.as_str(), 1)),
            );
        }
        diagnostics.extend(lint(adr, &ids));
    }
    diagnostics
}

pub(crate) fn statuses(root: &Path) -> BTreeMap<String, String> {
    load(root)
        .0
        .iter()
        .filter_map(|adr| Some((format!("ADR-{}", adr.number), status_in(&adr.text)?)))
        .collect()
}

fn status_in(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let end = skills::frontmatter_end(&lines)?;
    lines
        .iter()
        .take(end)
        .find_map(|line| line.strip_prefix("status:"))
        .map(|status| status.trim().trim_matches('"').to_owned())
}

fn load(root: &Path) -> (Vec<Adr>, Vec<Diagnostic>) {
    let read = match std::fs::read_dir(root.join(DECISIONS)) {
        Ok(read) => read,
        Err(reason) => {
            return (
                Vec::new(),
                vec![error(format!("cannot read {DECISIONS}: {reason}"))],
            );
        }
    };
    let mut names: Vec<String> = read
        .filter_map(|item| {
            item.ok()
                .map(|item| item.file_name().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    let mut adrs = Vec::new();
    let mut diagnostics = Vec::new();
    for name in names {
        let path = format!("{DECISIONS}/{name}");
        if NOT_ADRS.contains(&name.as_str()) {
            continue;
        }
        let Some(number) = number_of(&name) else {
            diagnostics.push(
                error(format!(
                    "{path} is not NNNN-<slug>.md, README.md or TEMPLATE.md"
                ))
                .at(Location::line(path.as_str(), 1)),
            );
            continue;
        };
        match std::fs::read_to_string(root.join(&path)) {
            Ok(text) => adrs.push(Adr { path, number, text }),
            Err(reason) => diagnostics.push(error(format!("cannot read {path}: {reason}"))),
        }
    }
    (adrs, diagnostics)
}

fn number_of(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".md")?;
    let (number, slug) = stem.split_once('-')?;
    let numbered = number.len() == 4 && number.chars().all(|c| c.is_ascii_digit());
    let kebab = slug.split('-').all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    });
    (numbered && kebab).then(|| number.to_owned())
}

fn lint(adr: &Adr, ids: &BTreeSet<String>) -> Vec<Diagnostic> {
    let lines: Vec<&str> = adr.text.lines().collect();
    let problems = match skills::frontmatter_end(&lines) {
        None => vec![(1, "does not start with --- frontmatter ---".to_owned())],
        Some(end) => {
            let mut problems = fields(adr, &lines, end, ids);
            for section in SECTIONS {
                if !lines
                    .iter()
                    .skip(end)
                    .any(|line| line.trim_end() == section)
                {
                    problems.push((end.saturating_add(2), format!("has no `{section}` section")));
                }
            }
            if let Some(index) = lines
                .iter()
                .skip(end)
                .position(|line| line.contains('<') && line.contains('>'))
            {
                problems.push((
                    index.saturating_add(end).saturating_add(1),
                    "still holds a <placeholder> from TEMPLATE.md".to_owned(),
                ));
            }
            problems
        }
    };
    problems
        .into_iter()
        .map(|(line, message)| {
            error(format!("{}: {message}", adr.path)).at(Location::line(adr.path.as_str(), line))
        })
        .collect()
}

fn fields(adr: &Adr, lines: &[&str], end: usize, ids: &BTreeSet<String>) -> Vec<(usize, String)> {
    let mut problems = Vec::new();
    let mut values = BTreeMap::new();
    for (index, line) in lines.iter().enumerate().take(end).skip(1) {
        let number = index.saturating_add(1);
        let Some((key, value)) = line.split_once(':') else {
            problems.push((number, format!("`{line}` is not `key: value`")));
            continue;
        };
        let value = value.trim().trim_matches('"');
        if !REQUIRED.contains(&key) && !OPTIONAL.contains(&key) {
            problems.push((number, format!("unknown frontmatter key `{key}`")));
        }
        if value.contains('<') || value.is_empty() {
            problems.push((number, format!("`{key}` is empty or still a <placeholder>")));
        }
        values.insert(key, (value, number));
    }
    for key in REQUIRED {
        if !values.contains_key(key) {
            problems.push((1, format!("frontmatter has no `{key}`")));
        }
    }
    let expected = format!("ADR-{}", adr.number);
    let check =
        |key: &str, valid: &dyn Fn(&str) -> bool, wanted: &str, out: &mut Vec<(usize, String)>| {
            if let Some((value, line)) = values.get(key).copied()
                && !valid(value)
            {
                out.push((line, format!("{key} `{value}` is not {wanted}")));
            }
        };
    check(
        "id",
        &|id| id == expected,
        &format!("`{expected}`, the number in the file name"),
        &mut problems,
    );
    check(
        "status",
        &|status| STATUSES.contains(&status),
        &STATUSES.join(" | "),
        &mut problems,
    );
    check("date", &rules::is_date, "YYYY-MM-DD", &mut problems);
    check("review_by", &rules::is_date, "YYYY-MM-DD", &mut problems);
    check(
        "owner",
        &rules::is_owner,
        "an @user or @org/team",
        &mut problems,
    );
    check(
        "superseded_by",
        &|id| id != expected && ids.contains(id),
        "another ADR in docs/decisions",
        &mut problems,
    );
    let superseded = values
        .get("status")
        .is_some_and(|(status, _)| *status == "superseded");
    if superseded != values.contains_key("superseded_by") {
        let line = values.get("status").map_or(1, |(_, line)| *line);
        problems.push((
            line,
            "status superseded and superseded_by go together".to_owned(),
        ));
    }
    problems
}

fn error(message: String) -> Diagnostic {
    Diagnostic::error(CODE, message)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use vivuko_diag::Diagnostic;

    use super::{Adr, check, lint, number_of, status_in};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    fn filled() -> String {
        std::fs::read_to_string(root().join("docs/decisions/TEMPLATE.md"))
            .unwrap()
            .replace("ADR-NNNN", "ADR-0001")
            .replace("<the decision in a few words>", "Dev dylib split")
            .replace("<title>", "Dev dylib split")
            .replace("YYYY-MM-DD", "2026-12-15")
            .replace("@<github-user>", "@lead")
            .replace("<the observable event that reopens this decision>", "route edits exceed 3 s on the bench machine")
            .replace("<What forces a decision now: the constraint, the measurement or the spike result, with numbers and links.>", "S1 measured 2.4 s.")
            .replace("<What we do, stated so a test, a guard or a reviewer can check it.>", "Split the dev build.")
            .replace("- <option>: <why not, with the evidence>", "- one crate: 7.9 s per edit")
            .replace("- <what gets easier, what gets harder, which guards, codes, skills or schemas change>", "- faster loop")
            .replace("<For a spike (§25.4): what we do when the pass criterion fails. Delete this section for other decisions.>", "Markup HMR carries the loop.")
    }

    fn messages(text: &str, ids: &[&str]) -> Vec<String> {
        let adr = Adr {
            path: "docs/decisions/0001-dev-dylib-split.md".to_owned(),
            number: "0001".to_owned(),
            text: text.to_owned(),
        };
        let ids: BTreeSet<String> = ids.iter().map(|id| (*id).to_owned()).collect();
        lint(&adr, &ids)
            .into_iter()
            .map(|diagnostic| {
                diagnostic
                    .message
                    .replace("docs/decisions/0001-dev-dylib-split.md: ", "")
            })
            .collect()
    }

    #[test]
    fn repository_decisions_are_valid() {
        assert_eq!(check(root()), Vec::<Diagnostic>::new());
    }

    #[test]
    fn a_filled_template_passes() {
        assert_eq!(messages(&filled(), &["ADR-0001"]), Vec::<String>::new());
    }

    #[test]
    fn an_unfilled_template_is_rejected() {
        let template = std::fs::read_to_string(root().join("docs/decisions/TEMPLATE.md")).unwrap();

        let found = messages(&template, &[]);

        assert!(
            found.contains(
                &"id `ADR-NNNN` is not `ADR-0001`, the number in the file name".to_owned()
            ),
            "{found:?}"
        );
        assert!(
            found.contains(&"`owner` is empty or still a <placeholder>".to_owned()),
            "{found:?}"
        );
        assert!(
            found.contains(&"still holds a <placeholder> from TEMPLATE.md".to_owned()),
            "{found:?}"
        );
    }

    #[test]
    fn superseded_needs_an_existing_successor() {
        let superseded = filled().replace("status: proposed", "status: superseded");
        let pointed = superseded.replace("revisit_when:", "superseded_by: ADR-0002\nrevisit_when:");

        assert_eq!(
            messages(&superseded, &["ADR-0001"]),
            ["status superseded and superseded_by go together"]
        );
        assert_eq!(
            messages(&pointed, &["ADR-0001"]),
            ["superseded_by `ADR-0002` is not another ADR in docs/decisions"]
        );
        assert_eq!(
            messages(&pointed, &["ADR-0001", "ADR-0002"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn missing_sections_keys_and_bad_values_are_named() {
        let broken = filled()
            .replace("## Consequences", "## Results")
            .replace("status: proposed", "status: done")
            .replace("owner: \"@lead\"\n", "")
            .replace("title:", "tags: x\ntitle:");

        assert_eq!(
            messages(&broken, &["ADR-0001"]),
            [
                "unknown frontmatter key `tags`",
                "frontmatter has no `owner`",
                "status `done` is not proposed | accepted | superseded | rejected",
                "has no `## Consequences` section",
            ]
        );
    }

    #[test]
    fn the_status_comes_from_the_frontmatter() {
        assert_eq!(status_in(&filled()), Some("proposed".to_owned()));
        assert_eq!(status_in("status: accepted\n"), None);
    }

    #[test]
    fn file_names_are_numbered_kebab_case() {
        assert_eq!(
            number_of("0007-dev-dylib-split.md"),
            Some("0007".to_owned())
        );
        assert_eq!(number_of("7-split.md"), None);
        assert_eq!(number_of("0007-Split.md"), None);
        assert_eq!(number_of("0007-split.txt"), None);
    }
}
