use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use vivuko_diag::{Diagnostic, Fix, Location};

use crate::guard::{Check, Format};
use crate::output;
use crate::tool::{self, Run};

pub(crate) const BASELINE: &str = "supply-chain/unsafe.json";
const AUDITS: &str = "supply-chain/audits.toml";
const EXEMPTIONS: &str = "supply-chain/config.toml";
const ROOT_CRATE: &str = "crates/vivuko";
const TARGET: &str = "x86_64-unknown-linux-gnu";
const SCHEMA: &str = "vivuko.unsafe/1";
const ARTIFACT: &str = r#"{"$message_type":"artifact""#;
const UNPARSED: &str = "Failed to parse file: ";
const CRITERION: &str = "unsafe-reviewed";
const INSTALL: &str = "cargo install --locked cargo-geiger";
const GROWTH: &str = "G7-UNSAFE-GROWTH";
const STALE: &str = "G7-UNSAFE-STALE";
const TOOL: &str = "G7-UNSAFE";
const UNREAD: &str = "G7-UNSAFE-UNREAD";
const ACCEPTED: &str = "G7-UNSAFE-ACCEPTED";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Check,
    Update,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Baseline {
    schema: String,
    root: String,
    target: String,
    crates: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    version: String,
    used_unsafe: u64,
    forbids_unsafe: bool,
}

#[derive(Deserialize)]
struct GeigerReport {
    packages: Vec<GeigerPackage>,
}

#[derive(Deserialize)]
struct GeigerPackage {
    package: GeigerPackageInfo,
    unsafety: GeigerUnsafety,
}

#[derive(Deserialize)]
struct GeigerPackageInfo {
    id: GeigerId,
}

#[derive(Deserialize)]
struct GeigerId {
    name: String,
    version: String,
}

#[derive(Deserialize)]
struct GeigerUnsafety {
    used: GeigerCounts,
    forbids_unsafe: bool,
}

#[derive(Deserialize)]
struct GeigerCounts {
    functions: GeigerCount,
    exprs: GeigerCount,
    item_impls: GeigerCount,
    item_traits: GeigerCount,
    methods: GeigerCount,
}

#[derive(Deserialize)]
struct GeigerCount {
    unsafe_: u64,
}

#[derive(Deserialize, Default)]
struct AuditsFile {
    #[serde(default)]
    audits: BTreeMap<String, Vec<Audit>>,
}

#[derive(Deserialize)]
struct Audit {
    criteria: Criteria,
    version: Option<String>,
    delta: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Criteria {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Default)]
struct ExemptionsFile {
    #[serde(default)]
    exemptions: BTreeMap<String, Vec<Exemption>>,
}

#[derive(Deserialize)]
struct Exemption {
    version: String,
}

#[derive(Default)]
struct Vetted {
    audits: AuditsFile,
    exemptions: ExemptionsFile,
}

impl Vetted {
    fn covers(&self, name: &str, version: &str) -> bool {
        let audited = self
            .audits
            .audits
            .get(name)
            .is_some_and(|list| list.iter().any(|audit| audit.covers(version)));
        let exempted = self
            .exemptions
            .exemptions
            .get(name)
            .is_some_and(|list| list.iter().any(|exemption| exemption.version == version));
        audited || exempted
    }
}

impl Audit {
    fn covers(&self, version: &str) -> bool {
        let reviewed = match &self.criteria {
            Criteria::One(name) => name == CRITERION,
            Criteria::Many(names) => names.iter().any(|name| name == CRITERION),
        };
        let to_version = self
            .delta
            .as_deref()
            .and_then(|delta| delta.rsplit("->").next())
            .map(str::trim);
        reviewed && (self.version.as_deref() == Some(version) || to_version == Some(version))
    }
}

pub(crate) fn run(root: &Path, action: Action, format: Format) -> ExitCode {
    let (title, diagnostics) = match action {
        Action::Check => ("cargo xtask unsafe", check(root)),
        Action::Update => ("cargo xtask unsafe --update", update(root)),
    };
    let checks = [Check {
        code: TOOL,
        label: "unsafe in dependencies vs supply-chain/unsafe.json (Q27)",
        diagnostics,
    }];
    output::finish(root, title, &checks, format)
}

pub(crate) fn check(root: &Path) -> Vec<Diagnostic> {
    match inputs(root) {
        Ok((measured, baseline, vetted)) => {
            let mut diagnostics = compare(&baseline, &measured.counts, &vetted);
            diagnostics.extend(measured.warnings);
            diagnostics
        }
        Err(diagnostic) => vec![*diagnostic],
    }
}

fn update(root: &Path) -> Vec<Diagnostic> {
    if !root.join(BASELINE).exists() {
        return match measure(root) {
            Ok(measured) => save(root, measured),
            Err(diagnostic) => vec![*diagnostic],
        };
    }
    let (mut measured, baseline, vetted) = match inputs(root) {
        Ok(found) => found,
        Err(diagnostic) => return vec![*diagnostic],
    };
    let growth: Vec<Diagnostic> = compare(&baseline, &measured.counts, &vetted)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == GROWTH)
        .collect();
    if !growth.is_empty() {
        return growth;
    }
    let grown = accepted(&baseline, &measured.counts);
    measured.warnings.extend(grown);
    save(root, measured)
}

fn accepted(baseline: &Baseline, current: &Baseline) -> Vec<Diagnostic> {
    current
        .crates
        .iter()
        .filter_map(|(name, now)| {
            let before = baseline.crates.get(name);
            let was = before.map_or(0, |entry| entry.used_unsafe);
            (now.used_unsafe > was).then(|| {
                Diagnostic::warn(
                    ACCEPTED,
                    format!(
                        "{BASELINE} now holds more unsafe uses: {}",
                        describe(name, before, Some(now))
                    ),
                )
            })
        })
        .collect()
}

fn save(root: &Path, measured: Measured) -> Vec<Diagnostic> {
    match write_baseline(root, &measured.counts) {
        Ok(()) => measured.warnings,
        Err(reason) => vec![Diagnostic::error(
            TOOL,
            format!("cannot write {BASELINE}: {reason}"),
        )],
    }
}

struct Measured {
    counts: Baseline,
    warnings: Vec<Diagnostic>,
}

type Inputs = (Measured, Baseline, Vetted);

fn inputs(root: &Path) -> Result<Inputs, Box<Diagnostic>> {
    let measured = measure(root)?;
    let baseline = read_baseline(root)?;
    let vetted = Vetted {
        audits: read_vet_file(root, AUDITS)?,
        exemptions: read_vet_file(root, EXEMPTIONS)?,
    };
    Ok((measured, baseline, vetted))
}

fn measure(root: &Path) -> Result<Measured, Box<Diagnostic>> {
    let args = [
        "geiger",
        "--locked",
        "--target",
        TARGET,
        "--output-format",
        "Json",
        "--quiet",
    ];
    let env = [("CARGO_BUILD_TARGET", TARGET)];
    match tool::run(&root.join(ROOT_CRATE), "cargo", &args, &env) {
        Run::Done(output) if output.success => {
            require_target_build(&output.text)?;
            Ok(Measured {
                counts: parse_geiger(&output.stdout)?,
                warnings: unread_files(&output.text),
            })
        }
        Run::Done(output) => Err(Box::new(
            Diagnostic::error(
                TOOL,
                format!("cargo geiger failed:\n{}", tool::tail(&output.text)),
            )
            .with_fix(Fix::command(INSTALL)),
        )),
        Run::Missing => Err(Box::new(tool::missing(TOOL, "cargo", INSTALL))),
        Run::Failed(reason) => Err(Box::new(Diagnostic::error(
            TOOL,
            format!("could not start cargo geiger: {reason}"),
        ))),
    }
}

fn require_target_build(log: &str) -> Result<(), Box<Diagnostic>> {
    let built_for_target = |line: &str| {
        let path = line.replace(r"\\", "/");
        path.rsplit_once("/debug/")
            .is_some_and(|(folder, _)| folder.rsplit('/').next() == Some(TARGET))
    };
    if log
        .lines()
        .any(|line| line.starts_with(ARTIFACT) && built_for_target(line))
    {
        return Ok(());
    }
    Err(Box::new(
        Diagnostic::error(
            TOOL,
            format!("cargo geiger counted the code of this machine's platform, not of {TARGET}"),
        )
        .with_fix(format!(
            "run cargo geiger with CARGO_BUILD_TARGET={TARGET}; its --target picks the crates, not the files"
        )),
    ))
}

fn unread_files(log: &str) -> Vec<Diagnostic> {
    log.lines()
        .filter_map(|line| line.strip_prefix(UNPARSED))
        .map(|rest| {
            let path = rest
                .split(", Syn(")
                .next()
                .unwrap_or(rest)
                .replace('\\', "/");
            let file = path
                .split_once("/registry/src/")
                .and_then(|(_, below)| below.split_once('/'))
                .map_or(path.as_str(), |(_, file)| file);
            Diagnostic::warn(
                UNREAD,
                format!("cargo geiger cannot parse {file}; {BASELINE} leaves its unsafe uses out"),
            )
            .with_fix("read the unsafe code of that file by hand when the crate is bumped")
        })
        .collect()
}

fn parse_geiger(json: &str) -> Result<Baseline, Box<Diagnostic>> {
    let report: GeigerReport = serde_json::from_str(json).map_err(|error| {
        Box::new(Diagnostic::error(
            TOOL,
            format!("unreadable cargo geiger JSON: {error}"),
        ))
    })?;
    let crates = report
        .packages
        .into_iter()
        .map(|found| {
            let used = &found.unsafety.used;
            let used_unsafe = [
                &used.functions,
                &used.exprs,
                &used.item_impls,
                &used.item_traits,
                &used.methods,
            ]
            .iter()
            .fold(0_u64, |total, count| total.saturating_add(count.unsafe_));
            let entry = Entry {
                version: found.package.id.version,
                used_unsafe,
                forbids_unsafe: found.unsafety.forbids_unsafe,
            };
            (found.package.id.name, entry)
        })
        .collect();
    Ok(Baseline {
        schema: SCHEMA.to_owned(),
        root: ROOT_CRATE.to_owned(),
        target: TARGET.to_owned(),
        crates,
    })
}

fn read_baseline(root: &Path) -> Result<Baseline, Box<Diagnostic>> {
    let text = std::fs::read_to_string(root.join(BASELINE)).map_err(|error| {
        Box::new(
            Diagnostic::error(TOOL, format!("cannot read {BASELINE}: {error}"))
                .with_fix("run cargo xtask unsafe --update to record the first baseline"),
        )
    })?;
    serde_json::from_str(&text).map_err(|error| {
        Box::new(
            Diagnostic::error(TOOL, format!("{BASELINE} does not match {SCHEMA}: {error}")).at(
                Location::new(BASELINE, error.line().max(1), error.column().max(1)),
            ),
        )
    })
}

fn read_vet_file<T: DeserializeOwned>(root: &Path, path: &str) -> Result<T, Box<Diagnostic>> {
    let text = std::fs::read_to_string(root.join(path)).map_err(|error| {
        Box::new(Diagnostic::error(
            TOOL,
            format!("cannot read {path}: {error}"),
        ))
    })?;
    toml::from_str(&text).map_err(|error| {
        Box::new(Diagnostic::error(
            TOOL,
            format!("unreadable {path}: {error}"),
        ))
    })
}

#[expect(clippy::disallowed_methods, reason = "EXC-0001")]
fn write_baseline(root: &Path, current: &Baseline) -> std::io::Result<()> {
    let mut text = serde_json::to_string_pretty(current).map_err(std::io::Error::other)?;
    text.push('\n');
    std::fs::write(root.join(BASELINE), text)
}

fn compare(baseline: &Baseline, current: &Baseline, vetted: &Vetted) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut stale = Vec::new();
    for (name, now) in &current.crates {
        let before = baseline.crates.get(name);
        let grew = now.used_unsafe > before.map_or(0, |entry| entry.used_unsafe);
        if grew && !vetted.covers(name, &now.version) {
            diagnostics.push(growth(name, before, now));
        } else if before != Some(now) {
            stale.push(describe(name, before, Some(now)));
        }
    }
    for (name, before) in &baseline.crates {
        if !current.crates.contains_key(name) {
            stale.push(describe(name, Some(before), None));
        }
    }
    if baseline.target != current.target || baseline.root != current.root {
        stale.push(format!(
            "root or target changed to {} on {}",
            current.root, current.target
        ));
    }
    if !stale.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                STALE,
                format!("{BASELINE} is out of date: {}", stale.join("; ")),
            )
            .with_fix(Fix::command("cargo xtask unsafe --update")),
        );
    }
    diagnostics
}

fn growth(name: &str, before: Option<&Entry>, now: &Entry) -> Diagnostic {
    let was = before.map_or(0, |entry| entry.used_unsafe);
    Diagnostic::error(
        GROWTH,
        format!(
            "{name} {} uses unsafe {} times (baseline {was}) without an `{CRITERION}` audit or a cargo vet exemption for that version",
            now.version, now.used_unsafe
        ),
    )
    .with_fix(format!(
        "audit it: cargo vet certify {name} {} --criteria {CRITERION}, then cargo xtask unsafe --update",
        now.version
    ))
}

fn describe(name: &str, before: Option<&Entry>, now: Option<&Entry>) -> String {
    let show = |entry: Option<&Entry>| {
        entry.map_or_else(
            || "absent".to_owned(),
            |found| format!("{} ({} unsafe)", found.version, found.used_unsafe),
        )
    };
    format!("{name}: {} -> {}", show(before), show(now))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use vivuko_diag::Severity;

    use super::{
        ACCEPTED, AuditsFile, Baseline, Entry, ExemptionsFile, GROWTH, STALE, Vetted, accepted,
        compare, parse_geiger, require_target_build, unread_files,
    };

    const VET_CONFIG: &str = "[cargo-vet]\nversion = \"0.10\"\n\n[imports.mozilla]\nurl = \"https://raw.githubusercontent.com/mozilla/supply-chain/main/audits.toml\"\n\n[policy.xtask]\ncriteria = \"safe-to-run\"\n\n[[exemptions.mio]]\nversion = \"1.2.6\"\ncriteria = \"safe-to-deploy\"\n";

    fn baseline(crates: &[(&str, &str, u64)]) -> Baseline {
        Baseline {
            schema: "vivuko.unsafe/1".to_owned(),
            root: "crates/vivuko".to_owned(),
            target: "x86_64-unknown-linux-gnu".to_owned(),
            crates: crates
                .iter()
                .map(|(name, version, used)| {
                    let entry = Entry {
                        version: (*version).to_owned(),
                        used_unsafe: *used,
                        forbids_unsafe: false,
                    };
                    ((*name).to_owned(), entry)
                })
                .collect::<BTreeMap<_, _>>(),
        }
    }

    fn audits(text: &str) -> Vetted {
        Vetted {
            audits: toml::from_str(text).unwrap(),
            exemptions: ExemptionsFile::default(),
        }
    }

    fn exemptions(text: &str) -> Vetted {
        Vetted {
            audits: AuditsFile::default(),
            exemptions: toml::from_str(text).unwrap(),
        }
    }

    fn codes(baseline: &Baseline, current: &Baseline, vetted: &Vetted) -> Vec<String> {
        compare(baseline, current, vetted)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect()
    }

    #[test]
    fn matching_baseline_passes() {
        let base = baseline(&[("memchr", "2.8.4", 2138)]);

        assert_eq!(
            codes(&base, &base.clone(), &Vetted::default()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn rejects_unsafe_growth_without_unsafe_reviewed_audit() {
        let base = baseline(&[("memchr", "2.8.4", 2138)]);
        let now = baseline(&[("memchr", "2.9.0", 2200)]);

        assert_eq!(codes(&base, &now, &Vetted::default()), vec![GROWTH]);
    }

    #[test]
    fn rejects_new_crate_with_unsafe_and_no_audit() {
        let base = baseline(&[]);
        let now = baseline(&[("zmij", "1.0.23", 629)]);

        assert_eq!(codes(&base, &now, &Vetted::default()), vec![GROWTH]);
    }

    #[test]
    fn growth_with_audit_for_that_version_only_needs_a_baseline_update() {
        let base = baseline(&[("memchr", "2.8.4", 2138)]);
        let now = baseline(&[("memchr", "2.9.0", 2200)]);
        let reviewed = audits(
            "[[audits.memchr]]\nwho = \"a\"\ncriteria = [\"safe-to-deploy\", \"unsafe-reviewed\"]\ndelta = \"2.8.4 -> 2.9.0\"\n",
        );

        assert_eq!(codes(&base, &now, &reviewed), vec![STALE]);
    }

    #[test]
    fn audit_for_another_version_or_criterion_does_not_count() {
        let base = baseline(&[]);
        let now = baseline(&[("itoa", "1.0.19", 149)]);
        let wrong = audits(
            "[[audits.itoa]]\nwho = \"a\"\ncriteria = \"unsafe-reviewed\"\nversion = \"1.0.18\"\n\n[[audits.itoa]]\nwho = \"b\"\ncriteria = \"safe-to-deploy\"\nversion = \"1.0.19\"\n",
        );

        assert_eq!(codes(&base, &now, &wrong), vec![GROWTH]);
    }

    #[test]
    fn growth_with_an_exemption_for_that_version_only_needs_a_baseline_update() {
        let base = baseline(&[]);
        let now = baseline(&[("mio", "1.2.6", 310)]);

        assert_eq!(codes(&base, &now, &exemptions(VET_CONFIG)), vec![STALE]);
    }

    #[test]
    fn an_exemption_for_another_version_does_not_count() {
        let base = baseline(&[("mio", "1.2.6", 310)]);
        let now = baseline(&[("mio", "1.2.7", 320)]);

        let diagnostics = compare(&base, &now, &exemptions(VET_CONFIG));

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, GROWTH);
        assert_eq!(
            diagnostics[0].message,
            "mio 1.2.7 uses unsafe 320 times (baseline 310) without an `unsafe-reviewed` audit or a cargo vet exemption for that version"
        );
    }

    #[test]
    fn an_exemption_for_another_crate_does_not_count() {
        let base = baseline(&[]);
        let now = baseline(&[("socket2", "1.2.6", 310)]);

        assert_eq!(codes(&base, &now, &exemptions(VET_CONFIG)), vec![GROWTH]);
    }

    #[test]
    fn shrinking_removed_and_new_safe_crates_make_the_baseline_stale() {
        let base = baseline(&[("memchr", "2.8.4", 2138), ("old", "1.0.0", 3)]);
        let now = baseline(&[("memchr", "2.8.4", 2000), ("quote", "1.0.47", 0)]);

        let diagnostics = compare(&base, &now, &Vetted::default());

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, STALE);
        assert!(
            diagnostics[0]
                .message
                .contains("old: 1.0.0 (3 unsafe) -> absent")
        );
        assert!(
            diagnostics[0]
                .message
                .contains("quote: absent -> 1.0.47 (0 unsafe)")
        );
    }

    #[test]
    fn counts_of_another_platform_are_refused() {
        let artifact = |folder: &str| {
            format!(
                r#"{{"$message_type":"artifact","artifact":"E:\\app\\target\\{folder}\\deps\\libmio-1.rmeta","emit":"metadata"}}"#
            )
        };
        let host = format!("Checking mio\n{}\n", artifact("debug"));
        let target = format!("{host}{}\n", artifact(r"x86_64-unknown-linux-gnu\\debug"));

        let refused = require_target_build(&host).unwrap_err();

        assert_eq!(
            refused.message,
            "cargo geiger counted the code of this machine's platform, not of x86_64-unknown-linux-gnu"
        );
        assert_eq!(require_target_build(&target), Ok(()));
        assert_ne!(
            require_target_build("Failed to match x86_64-unknown-linux-gnu"),
            Ok(())
        );
    }

    #[test]
    fn a_target_name_elsewhere_in_the_path_does_not_make_a_count_of_the_target() {
        let below = |folder: &str| {
            format!(
                r#"{{"$message_type":"artifact","artifact":"/ci/x86_64-unknown-linux-gnu/debug/app/target/{folder}/deps/libmio-1.rmeta","emit":"metadata"}}"#
            )
        };

        assert_ne!(require_target_build(&below("debug")), Ok(()));
        assert_eq!(
            require_target_build(&below("x86_64-unknown-linux-gnu/debug")),
            Ok(())
        );
    }

    #[test]
    fn an_update_names_each_growth_it_accepts_also_at_the_same_version() {
        let before = baseline(&[("serde_json", "1.0.157", 75), ("mio", "1.2.6", 181)]);
        let after = baseline(&[
            ("serde_json", "1.0.157", 81),
            ("mio", "1.2.6", 180),
            ("slab", "0.4.12", 19),
            ("tower", "0.5.3", 0),
        ]);

        let found: Vec<(String, String)> = accepted(&before, &after)
            .into_iter()
            .map(|one| (one.code, one.message))
            .collect();

        assert_eq!(
            found,
            [
                "serde_json: 1.0.157 (75 unsafe) -> 1.0.157 (81 unsafe)",
                "slab: absent -> 0.4.12 (19 unsafe)",
            ]
            .map(|change| (
                ACCEPTED.to_owned(),
                format!("supply-chain/unsafe.json now holds more unsafe uses: {change}")
            ))
        );
        assert_eq!(accepted(&after, &after), Vec::new());
    }

    #[test]
    fn a_file_that_geiger_cannot_parse_is_named_on_windows_and_unix() {
        let windows = r#"Failed to parse file: \\?\C:\Users\me\.cargo\registry\src\index.crates.io-1949\hook-1.4.9\src\lib.rs, Syn(Error("expected `;`"), "lib.rs") "#;
        let unix = r#"Failed to parse file: /home/me/.cargo/registry/src/index.crates.io-1949/hook-1.4.9/src/lib.rs, Syn(Error("expected `;`"), "lib.rs") "#;

        for line in [windows, unix] {
            let found = unread_files(&format!("Checking hook\n{line}\n"));
            assert_eq!(
                found
                    .iter()
                    .map(|one| one.message.as_str())
                    .collect::<Vec<_>>(),
                [
                    "cargo geiger cannot parse hook-1.4.9/src/lib.rs; supply-chain/unsafe.json leaves its unsafe uses out"
                ]
            );
            assert!(found.iter().all(|one| one.severity == Severity::Warn));
        }
        assert_eq!(unread_files("Checking hook\n"), Vec::new());
    }

    #[test]
    fn sums_every_kind_of_used_unsafe_from_geiger_json() {
        let json = r#"{"packages":[{"package":{"id":{"name":"itoa","version":"1.0.19"}},"unsafety":{"used":{"functions":{"safe":4,"unsafe_":1},"exprs":{"safe":1,"unsafe_":148},"item_impls":{"safe":0,"unsafe_":2},"item_traits":{"safe":0,"unsafe_":3},"methods":{"safe":0,"unsafe_":4}},"unused":{},"forbids_unsafe":false}}],"packages_without_metrics":[]}"#;

        let measured = parse_geiger(json).unwrap();

        assert_eq!(measured.crates["itoa"].used_unsafe, 158);
        assert_eq!(measured.crates["itoa"].version, "1.0.19");
    }
}
