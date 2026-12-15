use std::collections::BTreeSet;
use std::path::Path;

use vivuko_diag::{Diagnostic, Family, Location};

use crate::diag_registry;

const SKILLS_DIR: &str = "dev-skills";
const INDEX: &str = "AGENTS.md";
const CODE: &str = "G1-SKILL-LINT";
const KEYS: [&str; 5] = [
    "name",
    "description",
    "compatibility",
    "allowed-tools",
    "metadata",
];
const MAX_NAME: usize = 64;
const MAX_DESCRIPTION: usize = 1024;
const MAX_COMPATIBILITY: usize = 500;
const MAX_BODY_LINES: usize = 300;

pub(crate) struct Skill {
    folder: String,
    text: String,
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (skills, mut diagnostics) = load(root);
    let (registry, _) = diag_registry::load(root);
    let known: BTreeSet<String> = registry.into_iter().map(|item| item.entry.code).collect();
    let index = std::fs::read_to_string(root.join(INDEX)).unwrap_or_default();
    for skill in &skills {
        diagnostics.extend(lint(skill, &known, &index, &|path| {
            root.join(path).exists()
        }));
    }
    diagnostics
}

fn load(root: &Path) -> (Vec<Skill>, Vec<Diagnostic>) {
    let read = match std::fs::read_dir(root.join(SKILLS_DIR)) {
        Ok(read) => read,
        Err(reason) => {
            return (
                Vec::new(),
                vec![error(format!("cannot read {SKILLS_DIR}: {reason}"))],
            );
        }
    };
    let mut folders: Vec<_> = read
        .filter_map(|item| item.ok().map(|item| item.path()))
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    let mut skills = Vec::new();
    let mut diagnostics = Vec::new();
    for path in folders {
        let folder = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        match std::fs::read_to_string(path.join("SKILL.md")) {
            Ok(text) => skills.push(Skill { folder, text }),
            Err(reason) => diagnostics.push(error(format!(
                "{SKILLS_DIR}/{folder} has no readable SKILL.md: {reason}"
            ))),
        }
    }
    (skills, diagnostics)
}

fn lint(
    skill: &Skill,
    known: &BTreeSet<String>,
    index: &str,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<Diagnostic> {
    let file = format!("{SKILLS_DIR}/{}/SKILL.md", skill.folder);
    let lines: Vec<&str> = skill.text.lines().collect();
    let mut problems = match frontmatter_end(&lines) {
        Some(end) => {
            let mut problems = frontmatter(skill, &lines, end);
            let body = lines.len().saturating_sub(end.saturating_add(1));
            if body > MAX_BODY_LINES {
                problems.push((
                    end.saturating_add(2),
                    format!("body is {body} lines, limit {MAX_BODY_LINES}"),
                ));
            }
            problems.extend(references(&lines, known, exists));
            problems
        }
        None => vec![(1, format!("{file} does not start with --- frontmatter ---"))],
    };
    if !index.contains(&format!("{SKILLS_DIR}/{}", skill.folder)) {
        problems.push((
            1,
            format!("{INDEX} does not list {SKILLS_DIR}/{}", skill.folder),
        ));
    }
    problems
        .into_iter()
        .map(|(line, message)| error(message).at(Location::line(file.as_str(), line)))
        .collect()
}

fn frontmatter(skill: &Skill, lines: &[&str], end: usize) -> Vec<(usize, String)> {
    let mut problems = Vec::new();
    let mut fields = Vec::new();
    for (index, line) in lines.iter().enumerate().take(end).skip(1) {
        let number = index.saturating_add(1);
        if line.starts_with(' ') || line.trim().is_empty() {
            continue;
        }
        let (key, value) = line.split_once(':').unwrap_or((line, ""));
        if !KEYS.contains(&key) {
            problems.push((number, format!("unknown frontmatter key `{key}`")));
        }
        fields.push((key, value.trim().trim_matches('"'), number));
    }
    let field = |wanted: &str| fields.iter().find(|(key, _, _)| *key == wanted).copied();
    match field("name") {
        None => problems.push((1, "frontmatter has no name".to_owned())),
        Some((_, name, line)) => {
            if name != skill.folder {
                problems.push((
                    line,
                    format!("name `{name}` differs from its folder `{}`", skill.folder),
                ));
            }
            if !is_skill_name(name) {
                problems.push((
                    line,
                    format!(
                        "name `{name}` is not fw- plus lowercase words, at most {MAX_NAME} chars"
                    ),
                ));
            }
        }
    }
    match field("description") {
        None => problems.push((1, "frontmatter has no description".to_owned())),
        Some((_, description, line)) => {
            let length = description.chars().count();
            if length > MAX_DESCRIPTION {
                problems.push((
                    line,
                    format!("description is {length} chars, limit {MAX_DESCRIPTION}"),
                ));
            }
            for phrase in ["Use when", "Not for"] {
                if !description.contains(phrase) {
                    problems.push((line, format!("description has no \"{phrase}\"")));
                }
            }
        }
    }
    if let Some((_, compatibility, line)) = field("compatibility") {
        let length = compatibility.chars().count();
        if length > MAX_COMPATIBILITY {
            problems.push((
                line,
                format!("compatibility is {length} chars, limit {MAX_COMPATIBILITY}"),
            ));
        }
    }
    problems
}

fn references(
    lines: &[&str],
    known: &BTreeSet<String>,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<(usize, String)> {
    let mut problems = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let number = index.saturating_add(1);
        for code in codes_in(line) {
            if !known.contains(code) {
                problems.push((
                    number,
                    format!("code `{code}` has no entry in {}", diag_registry::CODES_DIR),
                ));
            }
        }
        for path in paths_in(line) {
            if !exists(path) {
                problems.push((number, format!("path `{path}` does not exist")));
            }
        }
    }
    problems
}

pub(crate) fn frontmatter_end(lines: &[&str]) -> Option<usize> {
    if lines.first().is_some_and(|line| *line == "---") {
        lines
            .iter()
            .skip(1)
            .position(|line| *line == "---")
            .map(|offset| offset.saturating_add(1))
    } else {
        None
    }
}

fn is_skill_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.strip_prefix("fw-").is_some_and(|rest| {
            !rest.is_empty()
                && rest.split('-').all(|word| {
                    !word.is_empty()
                        && word
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                })
        })
}

fn codes_in(line: &str) -> Vec<&str> {
    line.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
        .map(|token| token.trim_matches('-'))
        .filter(|token| Family::of(token).is_some())
        .collect()
}

fn paths_in(line: &str) -> Vec<&str> {
    line.split('`')
        .skip(1)
        .step_by(2)
        .map(|span| span.trim_end_matches('/'))
        .filter(|span| {
            span.contains('/')
                && !span.starts_with("http")
                && !span
                    .chars()
                    .any(|c| c.is_whitespace() || "<>*{}()[]$:".contains(c))
        })
        .collect()
}

fn error(message: String) -> Diagnostic {
    Diagnostic::error(CODE, message)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use vivuko_diag::Diagnostic;

    use super::{Skill, check, codes_in, lint, paths_in};

    const GOOD: &str = "---\nname: fw-add-thing\ndescription: Use when adding a thing. Not for other things (fw-other).\nmetadata:\n  skill-version: \"1\"\n---\n\n# Add a thing\n- Rule → G3-COMMENT\n1. Edit `xtask/src/rules.rs` and `crates/vivuko-diag/codes/<code>.toml`.\n";

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    fn messages(folder: &str, text: &str) -> Vec<String> {
        let skill = Skill {
            folder: folder.to_owned(),
            text: text.to_owned(),
        };
        let known: BTreeSet<String> = ["G3-COMMENT".to_owned()].into();
        lint(&skill, &known, "dev-skills/fw-add-thing", &|path| {
            path == "xtask/src/rules.rs"
        })
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect()
    }

    #[test]
    fn repository_skills_pass() {
        assert_eq!(check(root()), Vec::<Diagnostic>::new());
    }

    #[test]
    fn a_well_formed_skill_passes() {
        assert_eq!(messages("fw-add-thing", GOOD), Vec::<String>::new());
    }

    #[test]
    fn name_must_match_the_folder_and_the_index() {
        assert_eq!(
            messages("fw-other", GOOD),
            [
                "name `fw-add-thing` differs from its folder `fw-other`",
                "AGENTS.md does not list dev-skills/fw-other",
            ]
        );
    }

    #[test]
    fn description_needs_use_when_and_not_for() {
        let vague = GOOD.replace(
            "Use when adding a thing. Not for other things (fw-other).",
            "Adds a thing.",
        );

        assert_eq!(
            messages("fw-add-thing", &vague),
            [
                "description has no \"Use when\"",
                "description has no \"Not for\""
            ]
        );
    }

    #[test]
    fn unknown_codes_paths_and_keys_are_reported() {
        let broken = GOOD
            .replace("G3-COMMENT", "G3-NOT-REGISTERED")
            .replace("xtask/src/rules.rs", "xtask/src/gone.rs")
            .replace("metadata:", "owner: me\nmetadata:");

        assert_eq!(
            messages("fw-add-thing", &broken),
            [
                "unknown frontmatter key `owner`",
                "code `G3-NOT-REGISTERED` has no entry in crates/vivuko-diag/codes",
                "path `xtask/src/gone.rs` does not exist",
            ]
        );
    }

    #[test]
    fn missing_frontmatter_and_long_bodies_are_reported() {
        let long = format!("{GOOD}{}", "line\n".repeat(300));

        assert_eq!(
            messages("fw-add-thing", "# no frontmatter"),
            ["dev-skills/fw-add-thing/SKILL.md does not start with --- frontmatter ---"]
        );
        assert_eq!(
            messages("fw-add-thing", &long),
            ["body is 304 lines, limit 300"]
        );
    }

    #[test]
    fn codes_and_paths_skip_placeholders() {
        assert_eq!(
            codes_in("`APP-<NAME>` and G3 and G1-RULE-ENTRY, R1401."),
            ["G1-RULE-ENTRY", "R1401"]
        );
        assert_eq!(
            paths_in("`a/b.rs`, `c/<d>.toml`, `https://x.dev/y`, `Bash(vivuko:*)`, `e/f/`"),
            ["a/b.rs", "e/f"]
        );
    }
}
