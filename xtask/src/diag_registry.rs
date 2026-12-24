use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use vivuko_diag::{Diagnostic, Entry, Location, codes};

pub(crate) const CODES_DIR: &str = "crates/vivuko-diag/codes";

pub(crate) struct Loaded {
    pub(crate) path: String,
    pub(crate) entry: Entry,
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (loaded, mut diagnostics) = load(root);
    diagnostics.extend(lint(root, &loaded));
    diagnostics
}

pub(crate) fn load(root: &Path) -> (Vec<Loaded>, Vec<Diagnostic>) {
    let mut loaded = Vec::new();
    let mut diagnostics = Vec::new();
    let read = match std::fs::read_dir(root.join(CODES_DIR)) {
        Ok(read) => read,
        Err(error) => {
            diagnostics.push(entry_error(format!("cannot read {CODES_DIR}: {error}")));
            return (loaded, diagnostics);
        }
    };
    let mut paths: Vec<_> = read
        .filter_map(|item| item.ok().map(|item| item.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let relative = format!("{CODES_DIR}/{name}");
        match parse(&path) {
            Ok(entry) => loaded.push(Loaded {
                path: relative,
                entry,
            }),
            Err(message) => {
                diagnostics
                    .push(entry_error(format!("{relative}: {message}")).at(start(&relative)));
            }
        }
    }
    if loaded.is_empty() && diagnostics.is_empty() {
        diagnostics.push(entry_error(format!(
            "{CODES_DIR} holds no <code>.toml entries"
        )));
    }
    (loaded, diagnostics)
}

fn parse(path: &Path) -> Result<Entry, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("cannot read: {error}"))?;
    toml::from_str(&text).map_err(|error| format!("not a registry entry: {}", error.message()))
}

pub(crate) fn lint(root: &Path, loaded: &[Loaded]) -> Vec<Diagnostic> {
    let known: BTreeSet<String> = loaded.iter().map(|item| item.entry.code.clone()).collect();
    let mut diagnostics = Vec::new();
    for item in loaded {
        let place = start(&item.path);
        let expected = format!("{CODES_DIR}/{}.toml", item.entry.code);
        if item.path != expected {
            diagnostics.push(
                entry_error(format!(
                    "{} holds code `{}`; expected the file {expected}",
                    item.path, item.entry.code
                ))
                .at(place.clone()),
            );
        }
        for example in item
            .entry
            .causes
            .iter()
            .filter_map(|cause| cause.example.as_ref())
        {
            if !root.join(example).exists() {
                diagnostics.push(
                    entry_error(format!(
                        "{}: example `{example}` does not exist",
                        item.entry.code
                    ))
                    .at(place.clone()),
                );
            }
        }
        diagnostics.extend(
            item.entry
                .lint(&known)
                .into_iter()
                .map(|diagnostic| diagnostic.at(place.clone())),
        );
    }
    diagnostics
}

pub(crate) fn describe_all(root: &Path, diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let (loaded, _) = load(root);
    let entries: BTreeMap<&str, &Entry> = loaded
        .iter()
        .map(|item| (item.entry.code.as_str(), &item.entry))
        .collect();
    let describe = |diagnostic: Diagnostic| match entries.get(diagnostic.code.as_str()) {
        Some(entry) => entry.describe(diagnostic),
        None => diagnostic,
    };
    let mut unregistered = BTreeSet::new();
    let mut described = Vec::new();
    for diagnostic in diagnostics {
        if !entries.contains_key(diagnostic.code.as_str()) {
            unregistered.insert(diagnostic.code.clone());
        }
        described.push(describe(diagnostic));
    }
    for code in unregistered {
        described.push(describe(entry_error(format!(
            "`{code}` has no entry in {CODES_DIR}, so its diagnostics carry no kind or title"
        ))));
    }
    described
}

fn entry_error(message: String) -> Diagnostic {
    Diagnostic::error(codes::DIAG_ENTRY, message).with_fix(
        "make the file match the registry entry format (crates/vivuko-diag/src/registry.rs)",
    )
}

fn start(path: &str) -> Location {
    Location::new(path, 1, 1)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use vivuko_diag::{Diagnostic, Entry, Family, Fix, Location, Report};

    use super::{Loaded, describe_all, lint, load};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    fn entry(code: &str) -> Entry {
        toml::from_str(&format!(
            "code = \"{code}\"\ntitle = \"Rust code is not formatted\"\nkind = \"cause\"\nseverity = \"error\"\nsince = \"0.0.0\"\nsummary = \"cargo fmt --check lists files.\"\nfix = \"run cargo fmt --all\"\n"
        ))
        .unwrap()
    }

    fn codes_in(text: &str) -> Vec<String> {
        let code_part = text.split("#[cfg(test)]").next().unwrap_or_default();
        code_part
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                !line.starts_with("///") && !line.starts_with("//!")
            })
            .flat_map(|line| line.split('"').skip(1).step_by(2))
            .filter(|literal| Family::of(literal).is_some())
            .map(str::to_owned)
            .collect()
    }

    fn rule_ids(root: &Path) -> Vec<String> {
        std::fs::read_dir(root.join(".vivuko/guard/rules"))
            .unwrap()
            .map(|item| std::fs::read_to_string(item.unwrap().path()).unwrap())
            .filter_map(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("id: "))
                    .map(|id| id.trim().to_owned())
            })
            .collect()
    }

    fn rust_sources(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|item| item.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect()
    }

    #[test]
    fn repository_registry_is_clean() {
        let (loaded, mut diagnostics) = load(root());
        diagnostics.extend(lint(root(), &loaded));

        assert!(!loaded.is_empty());
        assert_eq!(diagnostics, Vec::new());
    }

    #[test]
    fn every_emitted_code_has_a_registry_entry() {
        let (loaded, _) = load(root());
        let known: BTreeSet<String> = loaded.into_iter().map(|item| item.entry.code).collect();
        let mut emitted: BTreeSet<String> = rule_ids(root()).into_iter().collect();
        let crates = std::fs::read_dir(root().join("crates")).unwrap();
        let sources = crates
            .map(|entry| entry.unwrap().path().join("src"))
            .chain([root().join("xtask/src")]);
        for folder in sources {
            for text in rust_sources(&folder) {
                emitted.extend(codes_in(&text));
            }
        }

        let missing: Vec<&String> = emitted.difference(&known).collect();

        assert!(emitted.contains("G1-DIAG-MESSAGE"));
        assert!(emitted.contains("R1401"));
        assert!(emitted.contains("G8-TEST-TOOL"));
        assert_eq!(missing, Vec::<&String>::new());
    }

    #[test]
    fn code_scan_skips_docs_and_tests() {
        let text = "/// \"G3-DOC-ONLY\"\nconst A: &str = \"G1-FMT\";\nlet b = (\"x\", \"R1401\");\n#[cfg(test)]\nmod tests { \"G3-TEST-ONLY\" }";

        assert_eq!(codes_in(text), ["G1-FMT", "R1401"]);
    }

    #[test]
    fn file_name_must_match_the_code() {
        let loaded = [Loaded {
            path: "crates/vivuko-diag/codes/G1-TYPOS.toml".to_owned(),
            entry: entry("G1-FMT"),
        }];

        let diagnostics = lint(root(), &loaded);

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics.first().map(|d| d.message.as_str()),
            Some(
                "crates/vivuko-diag/codes/G1-TYPOS.toml holds code `G1-FMT`; expected the file crates/vivuko-diag/codes/G1-FMT.toml"
            )
        );
    }

    #[test]
    fn missing_example_path_is_reported() {
        let mut with_example = entry("G1-FMT");
        with_example.causes = vec![
            toml::from_str(
                "id = \"x\"\ntitle = \"Row was deleted\"\nconfirm = \"check\"\nfix = \"fix it\"\nexample = \"crates/vivuko-diag/examples/none\"\n",
            )
            .unwrap(),
        ];
        let loaded = [Loaded {
            path: "crates/vivuko-diag/codes/G1-FMT.toml".to_owned(),
            entry: with_example,
        }];

        let messages: Vec<String> = lint(root(), &loaded)
            .into_iter()
            .map(|d| d.message)
            .collect();

        assert_eq!(
            messages,
            ["G1-FMT: example `crates/vivuko-diag/examples/none` does not exist"]
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let parsed: Result<Entry, _> = toml::from_str(
            "code = \"G1-FMT\"\ntitle = \"t\"\nkind = \"cause\"\nseverity = \"error\"\nsince = \"0.0.0\"\nsummary = \"s\"\nfixes = \"x\"\n",
        );

        assert!(parsed.is_err());
    }

    #[test]
    fn described_guard_report_matches_the_schema_fixture() {
        let found = vec![
            Diagnostic::error(
                "G3-COMMENT",
                "Comment in code. Say it with a name, a type or a test; put the why in an ADR or the commit message.",
            )
            .at(Location::new("src/lib.rs", 3, 5)),
            Diagnostic::error("G1-FMT", "rustfmt failed:\nDiff in src/lib.rs at line 4")
                .with_fix(Fix::command("cargo fmt --all")),
        ];
        let mut report = Report::new();
        report.extend(describe_all(root(), found));
        let fixture = std::fs::read_to_string(
            root().join("schemas/fixtures/diag.v1/valid/guard-report.json"),
        )
        .unwrap();

        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            serde_json::from_str::<serde_json::Value>(&fixture).unwrap()
        );
    }

    #[test]
    fn unregistered_code_adds_one_entry_error() {
        let found = vec![
            Diagnostic::warn("G3-TEST-NAME", "test name `it_works` names no behavior"),
            Diagnostic::warn("G3-TEST-NAME", "test name `test1` names no behavior"),
        ];

        let described = describe_all(root(), found);
        let codes: Vec<(&str, Option<&str>)> = described
            .iter()
            .map(|d| (d.code.as_str(), d.title.as_deref()))
            .collect();

        assert_eq!(
            codes,
            [
                ("G3-TEST-NAME", None),
                ("G3-TEST-NAME", None),
                ("G1-DIAG-ENTRY", Some("Malformed diag registry entry")),
            ]
        );
    }
}
