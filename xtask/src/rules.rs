use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use vivuko_diag::{Diagnostic, Location, Severity};

use crate::diag_registry;

pub(crate) const RULES: &str = ".vivuko/guard/rules.toml";
const RULE_DIR: &str = ".vivuko/guard/rules";
const CODE: &str = "G1-RULE-ENTRY";
const CORE_BUDGET: usize = 70;
const PACK_BUDGET: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Proposed,
    Shadow,
    Enforced,
    Retired,
}

impl State {
    fn ast_grep_severity(self) -> Option<&'static str> {
        match self {
            Self::Proposed | Self::Shadow => Some("warning"),
            Self::Enforced => Some("error"),
            Self::Retired => None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    rule: Vec<Rule>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    pub(crate) id: String,
    pub(crate) state: State,
    owner: String,
    since: String,
    review_by: String,
    rationale: String,
    fp_budget: f64,
    evidence: Option<String>,
    pack: Option<String>,
}

pub(crate) struct Entry {
    rule: Rule,
    line: usize,
}

pub(crate) struct AstRule {
    path: String,
    id: String,
    severity: String,
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let entries = match load(root) {
        Ok(entries) => entries,
        Err(diagnostic) => return vec![*diagnostic],
    };
    let (registry, _) = diag_registry::load(root);
    let known: BTreeSet<String> = registry.into_iter().map(|item| item.entry.code).collect();
    let (ast_rules, mut diagnostics) = ast_rules(root);
    diagnostics.extend(lint(&entries, &known, &ast_rules, &|path| {
        root.join(path).exists()
    }));
    diagnostics
}

pub(crate) fn states(root: &Path) -> BTreeMap<String, State> {
    load(root).map_or_else(
        |_| BTreeMap::new(),
        |entries| {
            entries
                .into_iter()
                .map(|entry| (entry.rule.id, entry.rule.state))
                .collect()
        },
    )
}

pub(crate) fn apply(states: &BTreeMap<String, State>, found: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut retired = BTreeSet::new();
    for mut diagnostic in found {
        match states.get(diagnostic.code.as_str()) {
            Some(State::Proposed | State::Shadow) => diagnostic.severity = Severity::Warn,
            Some(State::Retired) => {
                retired.insert(diagnostic.code.clone());
            }
            Some(State::Enforced) | None => {}
        }
        out.push(diagnostic);
    }
    for code in retired {
        out.push(error(format!(
            "`{code}` is retired in {RULES} but still reports findings"
        )));
    }
    out
}

fn load(root: &Path) -> Result<Vec<Entry>, Box<Diagnostic>> {
    let text = std::fs::read_to_string(root.join(RULES))
        .map_err(|reason| Box::new(error(format!("cannot read {RULES}: {reason}"))))?;
    parse(&text)
}

fn parse(text: &str) -> Result<Vec<Entry>, Box<Diagnostic>> {
    let file: RulesFile = toml::from_str(text).map_err(|reason| {
        Box::new(
            error(format!(
                "{RULES} is not vivuko.rules/1: {}",
                reason.message()
            ))
            .at(Location::new(RULES, 1, 1)),
        )
    })?;
    Ok(file
        .rule
        .into_iter()
        .map(|rule| Entry {
            line: line_of(text, &rule.id),
            rule,
        })
        .collect())
}

fn line_of(text: &str, id: &str) -> usize {
    let wanted = format!("id=\"{id}\"");
    text.lines()
        .position(|line| line.split_whitespace().collect::<String>() == wanted)
        .map_or(1, |index| index.saturating_add(1))
}

fn ast_rules(root: &Path) -> (Vec<AstRule>, Vec<Diagnostic>) {
    let mut paths: Vec<_> = match std::fs::read_dir(root.join(RULE_DIR)) {
        Ok(read) => read
            .filter_map(|item| item.ok().map(|item| item.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
            .collect(),
        Err(reason) => {
            return (
                Vec::new(),
                vec![error(format!("cannot read {RULE_DIR}: {reason}"))],
            );
        }
    };
    paths.sort();
    let mut rules = Vec::new();
    let mut diagnostics = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let relative = format!("{RULE_DIR}/{name}");
        match std::fs::read_to_string(&path) {
            Ok(text) => rules.push(ast_rule(relative, &text)),
            Err(reason) => diagnostics.push(error(format!("cannot read {relative}: {reason}"))),
        }
    }
    (rules, diagnostics)
}

fn ast_rule(path: String, text: &str) -> AstRule {
    let field = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key))
            .map_or_else(String::new, |value| {
                value.trim().trim_matches('"').to_owned()
            })
    };
    AstRule {
        id: field("id:"),
        severity: field("severity:"),
        path,
    }
}

fn lint(
    entries: &[Entry],
    known: &BTreeSet<String>,
    ast_rules: &[AstRule],
    exists: &dyn Fn(&str) -> bool,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in entries {
        let at = Location::line(RULES, entry.line);
        let id = entry.rule.id.as_str();
        if !seen.insert(id) {
            diagnostics.push(error(format!("`{id}` is listed twice")).at(at.clone()));
        }
        if !known.contains(id) {
            diagnostics.push(
                error(format!(
                    "`{id}` has no entry in {}",
                    diag_registry::CODES_DIR
                ))
                .at(at.clone()),
            );
        }
        for problem in field_problems(&entry.rule, exists) {
            diagnostics.push(error(format!("`{id}`: {problem}")).at(at.clone()));
        }
    }
    let states: BTreeMap<&str, State> = entries
        .iter()
        .map(|entry| (entry.rule.id.as_str(), entry.rule.state))
        .collect();
    for rule in ast_rules {
        let at = Location::line(rule.path.as_str(), 1);
        let Some(state) = states.get(rule.id.as_str()) else {
            diagnostics.push(
                error(format!(
                    "ast-grep rule `{}` has no entry in {RULES}",
                    rule.id
                ))
                .at(at),
            );
            continue;
        };
        match state.ast_grep_severity() {
            None => diagnostics.push(
                error(format!(
                    "`{}` is retired in {RULES}; delete {}",
                    rule.id, rule.path
                ))
                .at(at),
            ),
            Some(wanted) if wanted != rule.severity => diagnostics.push(
                error(format!(
                    "`{}` has severity `{}`; a rule in state {state:?} needs `{wanted}`",
                    rule.id, rule.severity
                ))
                .at(at),
            ),
            Some(_) => {}
        }
    }
    diagnostics.extend(budget(entries));
    diagnostics
}

fn field_problems(rule: &Rule, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut problems = Vec::new();
    if !is_owner(&rule.owner) {
        problems.push(format!(
            "owner `{}` is not an @user or @org/team",
            rule.owner
        ));
    }
    if !is_version(&rule.since) {
        problems.push(format!("since `{}` is not MAJOR.MINOR.PATCH", rule.since));
    }
    if !is_date(&rule.review_by) {
        problems.push(format!("review_by `{}` is not YYYY-MM-DD", rule.review_by));
    }
    if rule.rationale.trim().is_empty() {
        problems.push("rationale is empty".to_owned());
    }
    if !(0.0..=1.0).contains(&rule.fp_budget) {
        problems.push(format!("fp_budget {} is outside 0..=1", rule.fp_budget));
    }
    match (&rule.evidence, rule.state) {
        (None, State::Enforced) => {
            problems.push("enforced without evidence of a real catch".to_owned());
        }
        (Some(evidence), _) if !evidence.starts_with("https://") => {
            let path = evidence.split('#').next().unwrap_or_default();
            if !exists(path) {
                problems.push(format!("evidence `{evidence}` does not exist"));
            }
        }
        _ => {}
    }
    if let Some(pack) = &rule.pack
        && !pack.starts_with("vivuko-ext-")
    {
        problems.push(format!("pack `{pack}` is not a vivuko-ext-<name> crate"));
    }
    problems
}

fn budget(entries: &[Entry]) -> Vec<Diagnostic> {
    let mut core = 0_usize;
    let mut packs: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries
        .iter()
        .filter(|entry| entry.rule.state == State::Enforced)
    {
        match &entry.rule.pack {
            Some(pack) => *packs.entry(pack.as_str()).or_default() += 1,
            None if is_counted(&entry.rule.id) => core = core.saturating_add(1),
            None => {}
        }
    }
    let mut diagnostics = Vec::new();
    if core > CORE_BUDGET {
        diagnostics.push(error(format!(
            "{core} enforced core rules in G3 to G8, budget {CORE_BUDGET}; merge or retire one"
        )));
    }
    for (pack, count) in packs {
        if count > PACK_BUDGET {
            diagnostics.push(error(format!(
                "{count} enforced rules in pack {pack}, budget {PACK_BUDGET}; merge or retire one"
            )));
        }
    }
    diagnostics
}

fn is_counted(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next() == Some('G')
        && chars
            .next()
            .is_some_and(|layer| ('3'..='8').contains(&layer))
        && chars.next() == Some('-')
}

pub(crate) fn is_owner(owner: &str) -> bool {
    owner.strip_prefix('@').is_some_and(|name| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | '_' | '.'))
    })
}

pub(crate) fn is_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

pub(crate) fn is_date(date: &str) -> bool {
    let parts: Vec<&str> = date.split('-').collect();
    let digits =
        |part: &str, len: usize| part.len() == len && part.chars().all(|c| c.is_ascii_digit());
    match parts.as_slice() {
        [year, month, day] => {
            digits(year, 4)
                && digits(month, 2)
                && digits(day, 2)
                && ("01"..="12").contains(month)
                && ("01"..="31").contains(day)
        }
        _ => false,
    }
}

fn error(message: String) -> Diagnostic {
    Diagnostic::error(CODE, message)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use vivuko_diag::{Diagnostic, Severity};

    use super::{AstRule, State, apply, ast_rule, check, lint, parse, states};

    const ENFORCED: &str = r#"
[[rule]]
id = "G3-COMMENT"
state = "enforced"
owner = "@lead"
since = "0.0.0"
review_by = "2027-06-14"
rationale = "agents leave stale comments"
fp_budget = 0.05
evidence = "rule-tests/comment-test.yml"
"#;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    fn known() -> BTreeSet<String> {
        ["G3-COMMENT", "G3-WORKAROUND"].map(str::to_owned).into()
    }

    fn messages(text: &str, ast: &[AstRule]) -> Vec<String> {
        let entries = parse(text).unwrap();
        lint(&entries, &known(), ast, &|path| {
            path == "rule-tests/comment-test.yml"
        })
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect()
    }

    fn ast(id: &str, severity: &str) -> AstRule {
        ast_rule(
            format!(".vivuko/guard/rules/{id}.yml"),
            &format!("id: {id}\nlanguage: rust\nseverity: {severity}\n"),
        )
    }

    #[test]
    fn repository_rules_match_the_registry_and_rule_files() {
        let diagnostics = check(root());

        assert_eq!(diagnostics, Vec::<Diagnostic>::new());
    }

    #[test]
    fn a_consistent_entry_passes() {
        assert_eq!(
            messages(ENFORCED, &[ast("G3-COMMENT", "error")]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn enforced_rule_needs_existing_evidence() {
        let missing = ENFORCED.replace("evidence = \"rule-tests/comment-test.yml\"\n", "");
        let wrong = ENFORCED.replace("rule-tests/comment-test.yml", "evals/none.md#catch");

        assert_eq!(
            messages(&missing, &[]),
            ["`G3-COMMENT`: enforced without evidence of a real catch"]
        );
        assert_eq!(
            messages(&wrong, &[]),
            ["`G3-COMMENT`: evidence `evals/none.md#catch` does not exist"]
        );
    }

    #[test]
    fn rule_file_must_have_an_entry_and_the_severity_of_its_state() {
        let shadow = ENFORCED.replace("\"enforced\"", "\"shadow\"");

        assert_eq!(
            messages(ENFORCED, &[ast("G3-WORKAROUND", "error")]),
            ["ast-grep rule `G3-WORKAROUND` has no entry in .vivuko/guard/rules.toml"]
        );
        assert_eq!(
            messages(&shadow, &[ast("G3-COMMENT", "error")]),
            ["`G3-COMMENT` has severity `error`; a rule in state Shadow needs `warning`"]
        );
    }

    #[test]
    fn retired_rule_file_must_be_deleted() {
        let retired = ENFORCED.replace("\"enforced\"", "\"retired\"");

        assert_eq!(
            messages(&retired, &[ast("G3-COMMENT", "error")]),
            [
                "`G3-COMMENT` is retired in .vivuko/guard/rules.toml; delete .vivuko/guard/rules/G3-COMMENT.yml"
            ]
        );
    }

    #[test]
    fn unknown_duplicate_and_malformed_entries_are_reported() {
        let text = format!(
            "{ENFORCED}{}{}",
            ENFORCED,
            ENFORCED
                .replace("G3-COMMENT", "G3-UNREGISTERED")
                .replace("@lead", "lead")
                .replace("2027-06-14", "2027-13-01")
                .replace("0.05", "1.5")
        );

        assert_eq!(
            messages(&text, &[]),
            [
                "`G3-COMMENT` is listed twice",
                "`G3-UNREGISTERED` has no entry in crates/vivuko-diag/codes",
                "`G3-UNREGISTERED`: owner `lead` is not an @user or @org/team",
                "`G3-UNREGISTERED`: review_by `2027-13-01` is not YYYY-MM-DD",
                "`G3-UNREGISTERED`: fp_budget 1.5 is outside 0..=1",
            ]
        );
    }

    #[test]
    fn unknown_fields_are_rejected_with_a_location() {
        let error = parse(&ENFORCED.replace("fp_budget", "budget"))
            .err()
            .unwrap();

        assert!(
            error.message.contains("unknown field `budget`"),
            "{}",
            error.message
        );
        assert_eq!(error.location.map(|at| at.line), Some(1));
    }

    #[test]
    fn budget_counts_enforced_core_rules_in_g3_to_g8_only() {
        let rule = |n: usize, layer: &str, state: &str| {
            ENFORCED
                .replace("G3-COMMENT", &format!("{layer}-R{n}"))
                .replace("\"enforced\"", &format!("\"{state}\""))
        };
        let mut text: String = (0..70).map(|n| rule(n, "G3", "enforced")).collect();
        text.push_str(&rule(70, "G1", "enforced"));
        text.push_str(&rule(71, "G9", "enforced"));
        text.push_str(&rule(72, "G4", "shadow"));
        let entries = parse(&text).unwrap();
        let at_budget = super::budget(&entries);
        text.push_str(&rule(73, "G8", "enforced"));
        let over = super::budget(&parse(&text).unwrap());

        assert_eq!(at_budget, Vec::<Diagnostic>::new());
        assert_eq!(
            over.into_iter().map(|d| d.message).collect::<Vec<_>>(),
            ["71 enforced core rules in G3 to G8, budget 70; merge or retire one"]
        );
    }

    #[test]
    fn shadow_findings_become_warnings_and_retired_findings_are_flagged() {
        let lifecycle: BTreeMap<String, State> = [
            ("G3-COMMENT".to_owned(), State::Shadow),
            ("G3-WORKAROUND".to_owned(), State::Retired),
        ]
        .into();
        let found = vec![
            Diagnostic::error("G3-COMMENT", "`// x` in src/lib.rs"),
            Diagnostic::error("G3-WORKAROUND", "#[rustfmt::skip] in src/lib.rs"),
            Diagnostic::error("G1-FMT", "src/lib.rs differs"),
        ];

        let applied = apply(&lifecycle, found);
        let summary: Vec<(&str, Severity)> = applied
            .iter()
            .map(|d| (d.code.as_str(), d.severity))
            .collect();

        assert_eq!(
            summary,
            [
                ("G3-COMMENT", Severity::Warn),
                ("G3-WORKAROUND", Severity::Error),
                ("G1-FMT", Severity::Error),
                ("G1-RULE-ENTRY", Severity::Error),
            ]
        );
    }

    #[test]
    fn repository_states_are_loaded() {
        assert_eq!(states(root()).get("G3-COMMENT"), Some(&State::Enforced));
    }
}
