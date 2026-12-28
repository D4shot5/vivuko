use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use vivuko_diag::{Diagnostic, Entry, Location, codes};

pub(crate) const CODES_DIR: &str = "crates/vivuko-diag/codes";
const EMBEDDED: &str = "crates/vivuko-diag/registry.json";
const DRIFT: &str = "G1-DIAG-DRIFT";
const SAVE: &str = "save the registry again: in a POSIX shell `cargo xtask diag-registry > crates/vivuko-diag/registry.json`, in PowerShell `cmd /c \"cargo xtask diag-registry > crates\\vivuko-diag\\registry.json\"`";
const BYTE_ORDER_MARK: char = '\u{feff}';

pub(crate) struct Loaded {
    pub(crate) path: String,
    pub(crate) entry: Entry,
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    let (loaded, mut diagnostics) = load(root);
    let every_file_parsed = diagnostics.is_empty();
    diagnostics.extend(lint(root, &loaded));
    if every_file_parsed {
        diagnostics.extend(embedded(root, &loaded));
    }
    diagnostics
}

pub(crate) fn print(root: &Path, out: &mut impl Write, err: &mut impl Write) -> ExitCode {
    print_entries(load(root), out, err)
}

fn print_entries(
    (loaded, unreadable): (Vec<Loaded>, Vec<Diagnostic>),
    out: &mut impl Write,
    err: &mut impl Write,
) -> ExitCode {
    let (written, exit) = if unreadable.is_empty() {
        let printed = render(&loaded)
            .map_err(io::Error::other)
            .and_then(|json| out.write_all(json.as_bytes()));
        (printed, ExitCode::SUCCESS)
    } else {
        (name_each(&unreadable, err), ExitCode::FAILURE)
    };
    match written {
        Ok(()) => exit,
        Err(_) => ExitCode::from(3),
    }
}

fn name_each(diagnostics: &[Diagnostic], err: &mut impl Write) -> io::Result<()> {
    for diagnostic in diagnostics {
        writeln!(err, "{}: {}", diagnostic.code, diagnostic.message)?;
    }
    Ok(())
}

fn render(loaded: &[Loaded]) -> serde_json::Result<String> {
    let mut entries: Vec<&Entry> = loaded.iter().map(|item| &item.entry).collect();
    entries.sort_by(|left, right| left.code.cmp(&right.code));
    let mut json = serde_json::to_string_pretty(&entries)?;
    json.push('\n');
    Ok(json)
}

fn embedded(root: &Path, loaded: &[Loaded]) -> Option<Diagnostic> {
    let problem = match std::fs::read_to_string(root.join(EMBEDDED)) {
        Ok(found) => drift(&found, loaded)?,
        Err(error) => format!("cannot be read: {error}"),
    };
    Some(
        Diagnostic::error(DRIFT, format!("{EMBEDDED} {problem}"))
            .at(start(EMBEDDED))
            .with_fix(SAVE),
    )
}

fn drift(found: &str, loaded: &[Loaded]) -> Option<String> {
    let expected = match render(loaded) {
        Ok(expected) => expected,
        Err(error) => {
            return Some(format!(
                "cannot be compared: the entries of {CODES_DIR} do not serialize ({error})"
            ));
        }
    };
    if found == expected {
        return None;
    }
    let unmarked = found.strip_prefix(BYTE_ORDER_MARK).unwrap_or(found);
    let plain = unmarked.replace("\r\n", "\n");
    if plain == expected {
        let differences: Vec<&str> = [
            (unmarked.len() < found.len(), "a byte order mark"),
            (plain.len() < unmarked.len(), "CRLF line endings"),
        ]
        .into_iter()
        .filter_map(|(present, name)| present.then_some(name))
        .collect();
        return Some(format!(
            "holds the right entries but has {}; expected UTF-8 without a byte order mark and LF line endings",
            differences.join(" and ")
        ));
    }
    let copies: Vec<Entry> = match serde_json::from_str(&plain) {
        Ok(copies) => copies,
        Err(error) => return Some(format!("is not a JSON list of entries: {error}")),
    };
    let source = by_code(loaded.iter().map(|item| &item.entry));
    let copy = by_code(&copies);
    let codes: BTreeSet<&str> = source.keys().chain(copy.keys()).copied().collect();
    let differing: Vec<&str> = codes
        .into_iter()
        .filter(|code| source.get(code) != copy.get(code))
        .collect();
    Some(if differing.is_empty() {
        format!("holds the entries of {CODES_DIR} in another order or layout")
    } else {
        format!("differs from {CODES_DIR} at {}", differing.join(", "))
    })
}

fn by_code<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> BTreeMap<&'a str, &'a Entry> {
    entries
        .into_iter()
        .map(|entry| (entry.code.as_str(), entry))
        .collect()
}

pub(crate) fn load(root: &Path) -> (Vec<Loaded>, Vec<Diagnostic>) {
    load_from(root, CODES_DIR)
}

fn load_from(root: &Path, dir: &str) -> (Vec<Loaded>, Vec<Diagnostic>) {
    let mut loaded = Vec::new();
    let mut diagnostics = Vec::new();
    let read = match std::fs::read_dir(root.join(dir)) {
        Ok(read) => read,
        Err(error) => {
            diagnostics.push(entry_error(format!("cannot read {dir}: {error}")));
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
        let relative = format!("{dir}/{name}");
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
        diagnostics.push(entry_error(format!("{dir} holds no <code>.toml entries")));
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
    let entries = by_code(loaded.iter().map(|item| &item.entry));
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
    use std::process::ExitCode;

    use vivuko_diag::{Diagnostic, Entry, Family, Fix, Location, Report};

    use super::{
        Loaded, check, describe_all, drift, embedded, lint, load, load_from, print, print_entries,
        render,
    };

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

    fn loaded(codes: &[&str]) -> Vec<Loaded> {
        codes
            .iter()
            .map(|code| Loaded {
                path: format!("crates/vivuko-diag/codes/{code}.toml"),
                entry: entry(code),
            })
            .collect()
    }

    #[test]
    fn repository_registry_is_clean() {
        let (loaded, _) = load(root());

        assert!(!loaded.is_empty());
        assert_eq!(check(root()), Vec::new());
    }

    #[test]
    fn the_registry_built_into_vivuko_diag_holds_the_entries_on_disk() {
        let (loaded, _) = load(root());
        let mut on_disk: Vec<Entry> = loaded.into_iter().map(|item| item.entry).collect();
        on_disk.sort_by(|left, right| left.code.cmp(&right.code));

        assert_eq!(vivuko_diag::registry(), on_disk);
    }

    #[test]
    fn rendered_registry_is_sorted_by_code_and_ends_with_one_newline() {
        let json = render(&loaded(&["G1-TYPOS", "G1-FMT"])).unwrap();
        let codes: Vec<String> = serde_json::from_str::<Vec<Entry>>(&json)
            .unwrap()
            .into_iter()
            .map(|entry| entry.code)
            .collect();

        assert_eq!(codes, ["G1-FMT", "G1-TYPOS"]);
        assert!(json.starts_with("[\n  {\n    \"code\": \"G1-FMT\",\n"));
        assert!(json.ends_with("}\n]\n"));
        assert_eq!(drift(&json, &loaded(&["G1-FMT", "G1-TYPOS"])), None);
    }

    #[test]
    fn embedded_copy_names_the_codes_it_lacks_adds_or_changes() {
        let mut reworded = loaded(&["G1-FMT", "G1-TYPOS", "G3-COMMENT"]);
        if let Some(item) = reworded.first_mut() {
            item.entry.title = "Rust code needs rustfmt".to_owned();
        }
        let stale = render(&reworded).unwrap();

        assert_eq!(
            drift(&stale, &loaded(&["G1-FMT", "G1-TYPOS", "R1401"])),
            Some("differs from crates/vivuko-diag/codes at G1-FMT, G3-COMMENT, R1401".to_owned())
        );
    }

    #[test]
    fn embedded_copy_in_another_layout_or_not_json_is_refused() {
        let source = loaded(&["G1-FMT", "G1-TYPOS"]);
        let entries: Vec<&Entry> = source.iter().map(|item| &item.entry).collect();
        let compact = serde_json::to_string(&entries).unwrap();

        assert_eq!(
            drift(&compact, &source),
            Some(
                "holds the entries of crates/vivuko-diag/codes in another order or layout"
                    .to_owned()
            )
        );
        assert_eq!(
            drift("<<<<<<< HEAD", &source),
            Some("is not a JSON list of entries: expected value at line 1 column 1".to_owned())
        );
    }

    #[test]
    fn a_copy_that_differs_only_by_encoding_says_so() {
        let source = loaded(&["G1-FMT", "G1-TYPOS"]);
        let json = render(&source).unwrap();
        let windows = json.replace('\n', "\r\n");

        for (copy, difference) in [
            (format!("\u{feff}{json}"), "a byte order mark"),
            (windows.clone(), "CRLF line endings"),
            (
                format!("\u{feff}{windows}"),
                "a byte order mark and CRLF line endings",
            ),
        ] {
            assert_eq!(
                drift(&copy, &source),
                Some(format!(
                    "holds the right entries but has {difference}; expected UTF-8 without a byte order mark and LF line endings"
                ))
            );
        }
    }

    #[test]
    fn a_marked_copy_with_other_entries_still_names_the_codes() {
        let stale = format!("\u{feff}{}", render(&loaded(&["G1-FMT"])).unwrap());

        assert_eq!(
            drift(&stale, &loaded(&["G1-FMT", "R1401"])),
            Some("differs from crates/vivuko-diag/codes at R1401".to_owned())
        );
    }

    #[test]
    fn a_missing_copy_is_a_drift_finding_with_its_place_and_both_commands() {
        let missing = embedded(&root().join("schemas"), &loaded(&["G1-FMT"])).unwrap();

        assert_eq!(missing.code, "G1-DIAG-DRIFT");
        assert!(
            missing
                .message
                .starts_with("crates/vivuko-diag/registry.json cannot be read: "),
            "{}",
            missing.message
        );
        assert_eq!(
            missing.location,
            Some(Location::new("crates/vivuko-diag/registry.json", 1, 1))
        );
        assert_eq!(
            missing.fix.and_then(|fix| fix.summary).as_deref(),
            Some(
                r#"save the registry again: in a POSIX shell `cargo xtask diag-registry > crates/vivuko-diag/registry.json`, in PowerShell `cmd /c "cargo xtask diag-registry > crates\vivuko-diag\registry.json"`"#
            )
        );
    }

    #[test]
    fn print_writes_the_bytes_of_the_embedded_copy_and_exits_zero() {
        let (mut out, mut err) = (Vec::new(), Vec::new());

        let exit = print(root(), &mut out, &mut err);

        let saved = std::fs::read(root().join("crates/vivuko-diag/registry.json")).unwrap();
        assert_eq!(exit, ExitCode::SUCCESS);
        assert_eq!(out, saved);
        assert_eq!(err, Vec::<u8>::new());
    }

    #[test]
    fn print_names_each_file_that_does_not_parse_and_exits_one() {
        let not_entries = "schemas/fixtures/bug.v1/valid";
        let read = load_from(root(), not_entries);
        let files = read.1.len();
        let (mut out, mut err) = (Vec::new(), Vec::new());

        let exit = print_entries(read, &mut out, &mut err);

        let named = String::from_utf8(err).unwrap();
        assert_eq!(exit, ExitCode::FAILURE);
        assert_eq!(out, Vec::<u8>::new());
        assert!(files > 0);
        assert_eq!(
            named
                .lines()
                .filter(
                    |line| line.starts_with(&format!("G1-DIAG-ENTRY: {not_entries}/"))
                        && line.contains(".toml: not a registry entry: ")
                )
                .count(),
            files,
            "{named}"
        );
    }

    #[test]
    fn print_exits_three_when_the_output_cannot_be_written() {
        let mut full = [0_u8; 8];

        let exit = print(root(), &mut full.as_mut_slice(), &mut Vec::new());

        assert_eq!(exit, ExitCode::from(3));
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
