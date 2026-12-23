use std::collections::BTreeSet;
use std::path::Path;

use vivuko_diag::{Diagnostic, Family, Location};

use crate::diag_registry;

const SKILLS_DIR: &str = ".agents/skills";
const CLAUDE_DIR: &str = ".claude/skills";
const LINK_BASE: &str = "../../.agents/skills";
const LINK_SETUP: &str = "docs/development/setup.md";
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    Link(String),
    Text(String),
    Folder,
    Unreadable(String),
}

struct ClaudeSkills {
    folder_is_link: bool,
    entries: Vec<(String, Entry)>,
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (folders, skills, mut diagnostics) = load(root);
    let (registry, _) = diag_registry::load(root);
    let known: BTreeSet<String> = registry.into_iter().map(|item| item.entry.code).collect();
    let index = std::fs::read_to_string(root.join(INDEX)).unwrap_or_default();
    for skill in &skills {
        diagnostics.extend(lint(skill, &known, &index, &|path| {
            root.join(path).exists()
        }));
    }
    match claude_skills(root) {
        Ok(claude) => diagnostics.extend(claude_side(&folders, &claude, cfg!(windows))),
        Err(reason) => diagnostics.push(error(reason)),
    }
    diagnostics
}

fn load(root: &Path) -> (Vec<String>, Vec<Skill>, Vec<Diagnostic>) {
    let read = match std::fs::read_dir(root.join(SKILLS_DIR)) {
        Ok(read) => read,
        Err(reason) => {
            return (
                Vec::new(),
                Vec::new(),
                vec![error(format!("cannot read {SKILLS_DIR}: {reason}"))],
            );
        }
    };
    let mut paths: Vec<_> = read
        .filter_map(|item| item.ok().map(|item| item.path()))
        .filter(|path| path.is_dir())
        .collect();
    paths.sort();
    let mut folders = Vec::new();
    let mut skills = Vec::new();
    let mut diagnostics = Vec::new();
    for path in paths {
        let folder = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        folders.push(folder.clone());
        match std::fs::read_to_string(path.join("SKILL.md")) {
            Ok(text) => skills.push(Skill { folder, text }),
            Err(reason) => diagnostics.push(error(format!(
                "{SKILLS_DIR}/{folder} has no readable SKILL.md: {reason}"
            ))),
        }
    }
    (folders, skills, diagnostics)
}

fn claude_skills(root: &Path) -> Result<ClaudeSkills, String> {
    let dir = root.join(CLAUDE_DIR);
    let folder_is_link = std::fs::symlink_metadata(&dir)
        .map_err(|reason| format!("cannot read {CLAUDE_DIR}: {reason}"))?
        .file_type()
        .is_symlink();
    let read =
        std::fs::read_dir(&dir).map_err(|reason| format!("cannot read {CLAUDE_DIR}: {reason}"))?;
    let mut entries: Vec<(String, Entry)> = read
        .filter_map(Result::ok)
        .map(|item| (item.file_name().to_string_lossy().into_owned(), item.path()))
        .filter(|(name, _)| !is_os_file(name))
        .map(|(name, path)| (name, entry_at(&path)))
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(ClaudeSkills {
        folder_is_link,
        entries,
    })
}

fn is_os_file(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini")
}

fn entry_at(path: &Path) -> Entry {
    match std::fs::symlink_metadata(path) {
        Err(reason) => Entry::Unreadable(reason.to_string()),
        Ok(meta) if meta.file_type().is_symlink() => match std::fs::read_link(path) {
            Ok(target) => Entry::Link(target.to_string_lossy().replace('\\', "/")),
            Err(reason) => Entry::Unreadable(reason.to_string()),
        },
        Ok(meta) if meta.is_dir() => Entry::Folder,
        Ok(_) => match std::fs::read_to_string(path) {
            Ok(text) => Entry::Text(text),
            Err(reason) => Entry::Unreadable(reason.to_string()),
        },
    }
}

fn claude_side(
    skills: &[String],
    claude: &ClaudeSkills,
    links_may_be_text: bool,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if claude.folder_is_link {
        diagnostics.push(
            error(format!(
                "{CLAUDE_DIR} is a link; Claude Code reads skills from a real folder that holds one link per skill"
            ))
            .with_fix(format!(
                "replace {CLAUDE_DIR} with a folder and link each skill into it, see {LINK_SETUP}"
            )),
        );
    }
    for name in skills {
        let path = format!("{CLAUDE_DIR}/{name}");
        let target = format!("{LINK_BASE}/{name}");
        let found = claude
            .entries
            .iter()
            .find(|(entry, _)| entry == name)
            .map(|(_, entry)| entry);
        let link = format!(
            "`ln -s {target} {path}` from the repo root (Git Bash on Windows: with MSYS=winsymlinks:nativestrict), see {LINK_SETUP}"
        );
        let finding = match found {
            Some(Entry::Link(text)) if *text == target => None,
            Some(Entry::Text(text)) if links_may_be_text && *text == target => None,
            None => Some((
                format!("{path} is missing, so Claude Code does not see {SKILLS_DIR}/{name}"),
                format!("link it: {link}"),
            )),
            Some(Entry::Link(text)) => Some((
                format!("{path} links to `{text}`, not `{target}`"),
                format!("delete the link, then link it again: {link}"),
            )),
            Some(Entry::Text(_)) => Some((
                format!("{path} is a plain file, not a link to `{target}`"),
                format!("delete the file, then link it: {link}"),
            )),
            Some(Entry::Folder) => Some((
                format!("{path} is a folder; it must be a link to `{target}`"),
                format!(
                    "move any change in it to {SKILLS_DIR}/{name}, delete the folder, then link it: {link}"
                ),
            )),
            Some(Entry::Unreadable(reason)) => Some((
                format!("cannot read {path}: {reason}"),
                format!("delete it, then link it again: {link}"),
            )),
        };
        if let Some((message, fix)) = finding {
            diagnostics.push(error(message).with_fix(fix));
        }
    }
    for (name, _) in &claude.entries {
        if !skills.contains(name) {
            diagnostics.push(
                error(format!(
                    "{CLAUDE_DIR}/{name} has no skill folder {SKILLS_DIR}/{name}"
                ))
                .with_fix(format!(
                    "delete {CLAUDE_DIR}/{name}, or add {SKILLS_DIR}/{name}/SKILL.md"
                )),
            );
        }
    }
    diagnostics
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

    use super::{
        ClaudeSkills, Entry, Skill, check, claude_side, codes_in, is_os_file, lint, paths_in,
    };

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
        lint(&skill, &known, ".agents/skills/fw-add-thing", &|path| {
            path == "xtask/src/rules.rs"
        })
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect()
    }

    fn link(target: &str) -> Entry {
        Entry::Link(target.to_owned())
    }

    fn claude(folder_is_link: bool, entries: &[(&str, Entry)]) -> Vec<(String, String)> {
        claude_on(true, folder_is_link, entries)
    }

    fn claude_on(
        links_may_be_text: bool,
        folder_is_link: bool,
        entries: &[(&str, Entry)],
    ) -> Vec<(String, String)> {
        let skills = ["fw-a".to_owned(), "fw-b".to_owned()];
        let claude = ClaudeSkills {
            folder_is_link,
            entries: entries
                .iter()
                .map(|(name, entry)| ((*name).to_owned(), entry.clone()))
                .collect(),
        };
        claude_side(&skills, &claude, links_may_be_text)
            .into_iter()
            .map(|diagnostic| {
                assert_eq!(diagnostic.code, "G1-SKILL-LINT");
                let fix = diagnostic
                    .fix
                    .and_then(|fix| fix.summary)
                    .unwrap_or_default();
                (diagnostic.message, fix)
            })
            .collect()
    }

    fn claude_messages(entries: &[(&str, Entry)]) -> Vec<String> {
        claude(false, entries)
            .into_iter()
            .map(|(message, _)| message)
            .collect()
    }

    #[test]
    fn repository_skills_pass() {
        assert_eq!(check(root()), Vec::<Diagnostic>::new());
    }

    #[test]
    fn relative_links_to_every_skill_pass() {
        assert_eq!(
            claude(
                false,
                &[
                    ("fw-a", link("../../.agents/skills/fw-a")),
                    ("fw-b", link("../../.agents/skills/fw-b")),
                ]
            ),
            Vec::<(String, String)>::new()
        );
    }

    #[test]
    fn a_checkout_without_symlinks_passes_with_the_target_as_text() {
        assert_eq!(
            claude_messages(&[
                ("fw-a", Entry::Text("../../.agents/skills/fw-a".to_owned())),
                ("fw-b", link("../../.agents/skills/fw-b")),
            ]),
            Vec::<String>::new()
        );
        assert_eq!(
            claude_messages(&[
                (
                    "fw-a",
                    Entry::Text("../../.agents/skills/fw-a\n".to_owned())
                ),
                ("fw-b", Entry::Text("---\nname: fw-b\n".to_owned())),
            ]),
            [
                ".claude/skills/fw-a is a plain file, not a link to `../../.agents/skills/fw-a`",
                ".claude/skills/fw-b is a plain file, not a link to `../../.agents/skills/fw-b`",
            ]
        );
    }

    #[test]
    fn a_committed_text_file_fails_where_links_work() {
        let found = claude_on(
            false,
            false,
            &[
                ("fw-a", Entry::Text("../../.agents/skills/fw-a".to_owned())),
                ("fw-b", link("../../.agents/skills/fw-b")),
            ],
        );

        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].0,
            ".claude/skills/fw-a is a plain file, not a link to `../../.agents/skills/fw-a`"
        );
    }

    #[test]
    fn only_files_the_os_drops_are_skipped() {
        assert!(is_os_file(".DS_Store"));
        assert!(is_os_file("Desktop.ini"));
        assert!(!is_os_file("fw-a"));
        assert!(!is_os_file("notes.md"));
    }

    #[test]
    fn a_skill_without_a_claude_entry_is_reported_with_the_link_command() {
        let found = claude(false, &[("fw-b", link("../../.agents/skills/fw-b"))]);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].0,
            ".claude/skills/fw-a is missing, so Claude Code does not see .agents/skills/fw-a"
        );
        assert!(
            found[0]
                .1
                .starts_with("link it: `ln -s ../../.agents/skills/fw-a .claude/skills/fw-a`"),
            "{}",
            found[0].1
        );
    }

    #[test]
    fn an_entry_without_a_skill_is_reported() {
        assert_eq!(
            claude(
                false,
                &[
                    ("fw-a", link("../../.agents/skills/fw-a")),
                    ("fw-b", link("../../.agents/skills/fw-b")),
                    ("fw-gone", link("../../.agents/skills/fw-gone")),
                ]
            ),
            [(
                ".claude/skills/fw-gone has no skill folder .agents/skills/fw-gone".to_owned(),
                "delete .claude/skills/fw-gone, or add .agents/skills/fw-gone/SKILL.md".to_owned(),
            )]
        );
    }

    #[test]
    fn a_link_to_another_place_a_copy_or_a_linked_folder_is_reported() {
        assert_eq!(
            claude_messages(&[
                ("fw-a", link("../../.agents/skills/fw-b")),
                ("fw-b", Entry::Folder),
            ]),
            [
                ".claude/skills/fw-a links to `../../.agents/skills/fw-b`, not `../../.agents/skills/fw-a`",
                ".claude/skills/fw-b is a folder; it must be a link to `../../.agents/skills/fw-b`",
            ]
        );
        assert_eq!(
            claude_messages(&[
                ("fw-a", link("/home/me/vivuko/.agents/skills/fw-a")),
                ("fw-b", link("../../.agents/skills/fw-b")),
            ]),
            [
                ".claude/skills/fw-a links to `/home/me/vivuko/.agents/skills/fw-a`, not `../../.agents/skills/fw-a`"
            ]
        );
        assert_eq!(
            claude(true, &[])
                .into_iter()
                .map(|(message, _)| message)
                .next(),
            Some(
                ".claude/skills is a link; Claude Code reads skills from a real folder that holds one link per skill"
                    .to_owned()
            )
        );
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
                "AGENTS.md does not list .agents/skills/fw-other",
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
            [".agents/skills/fw-add-thing/SKILL.md does not start with --- frontmatter ---"]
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
