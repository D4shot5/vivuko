use std::env;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use remap::cargo::{RustcError, Span};
use remap::paths;
use remap::remap::{Finding, Maps, Place, Tally, remap};

mod app;
mod cases;

use app::Spans;
use cases::Case;

const PASS_LINE: usize = 10;

#[derive(Debug)]
pub(crate) struct Failure(String);

impl Failure {
    pub(crate) fn new(message: &str) -> Self {
        Self(message.to_owned())
    }

    pub(crate) fn at(path: &Path, cause: &dyn fmt::Display) -> Self {
        Self(format!("{}: {cause}", path.display()))
    }
}

#[derive(Default)]
struct Score {
    rustc: usize,
    remapped: usize,
}

#[derive(Default)]
struct Paths {
    spans: usize,
    absolute: usize,
    with_backslashes: usize,
    with_both_separators: usize,
}

#[derive(Default)]
struct Totals {
    cases: usize,
    careless: Score,
    good: Score,
    errors: usize,
    findings: usize,
    moved: usize,
    moved_off_the_mark: usize,
    tally: Tally,
    paths: Paths,
    controls: usize,
    controls_kept: usize,
}

struct Column {
    exact: bool,
    lines: Vec<String>,
}

fn main() -> ExitCode {
    let show_spans = env::args().any(|argument| argument == "--spans");
    match run(show_spans) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(Failure(message)) => {
            eprintln!("the run failed: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(show_spans: bool) -> Result<bool, Failure> {
    let spike = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| Failure::new("the spike folder is missing"))?;
    let mut totals = Totals::default();
    for case in cases::load(&spike.join("cases"))? {
        let app = app::prepare(&spike, &case)?;
        let root = app.display().to_string();
        println!("{}: {}", case.name, case.mistake);
        println!("  source          {}", case.source);
        for mark in &case.marks {
            println!(
                "  expected        {}:{}:{} {}",
                mark.file,
                mark.line,
                mark.col,
                case.code.as_deref().unwrap_or("no code")
            );
        }
        let mut kept = true;
        for spans in [Spans::Careless, Spans::Good] {
            let run = app::check(&spike, &app, spans)?;
            if run.check.compiled.is_none() {
                return Err(Failure(format!(
                    "cargo check did not finish for {}:\n{}",
                    case.name, run.stderr
                )));
            }
            let errors = &run.check.errors;
            let findings = remap(&root, errors, &mut Maps::default());
            let rustc = rustc_column(&case, &root, errors, show_spans);
            let remapped = remapped_column(&case, &findings, show_spans);
            let label = match spans {
                Spans::Careless => "careless spans",
                Spans::Good => "good spans",
            };
            print(label, "rustc   ", &rustc);
            print("", "remapped", &remapped);
            if !case.counts {
                kept &= remapped.exact && findings.iter().all(|finding| !finding.moved());
                continue;
            }
            let score = match spans {
                Spans::Careless => &mut totals.careless,
                Spans::Good => &mut totals.good,
            };
            score.rustc += usize::from(rustc.exact);
            score.remapped += usize::from(remapped.exact);
            if spans == Spans::Good {
                totals.measure(&case, errors, &findings);
            }
        }
        if case.counts {
            totals.cases += 1;
        } else {
            totals.controls += 1;
            totals.controls_kept += usize::from(kept);
        }
        println!();
    }
    Ok(totals.report())
}

impl Totals {
    fn measure(&mut self, case: &Case, errors: &[RustcError], findings: &[Finding]) {
        self.errors += errors.len();
        self.findings += findings.len();
        for finding in findings {
            self.tally.add(finding.tally);
            if finding.moved() {
                self.moved += 1;
                self.moved_off_the_mark += usize::from(!on_a_mark(case, &finding.place, true));
            }
        }
        for span in errors.iter().flat_map(every_span) {
            self.paths.spans += 1;
            self.paths.absolute += usize::from(Path::new(&span.file).is_absolute());
            self.paths.with_backslashes += usize::from(span.file.contains('\\'));
            self.paths.with_both_separators +=
                usize::from(span.file.contains('\\') && span.file.contains('/'));
        }
    }

    fn report(&self) -> bool {
        let passed = self.cases == PASS_LINE && self.good.remapped == PASS_LINE;
        let controls = self.controls == self.controls_kept;
        println!(
            "exact, of {} cases   rustc alone   with the remapper",
            self.cases
        );
        println!(
            "  careless spans     {:<13} {}",
            self.careless.rustc, self.careless.remapped
        );
        println!(
            "  good spans         {:<13} {}",
            self.good.rustc, self.good.remapped
        );
        println!(
            "pass line: {PASS_LINE} of {PASS_LINE} with good spans and the remapper: {}",
            if passed { "PASS" } else { "FAIL" }
        );
        println!();
        println!("with good spans, over the {} cases:", self.cases);
        println!(
            "  rustc errors {}, findings after the remapper {}",
            self.errors, self.findings
        );
        println!(
            "  findings the remapper moved: {}, of them off the mark: {}",
            self.moved, self.moved_off_the_mark
        );
        println!(
            "  secondary spans: {}; in the generated file: {} ({} moved to the source, {} dropped); on tokens a macro made: {}",
            self.tally.secondary,
            self.tally.in_the_generated_file,
            self.tally.moved_to_the_source,
            self.tally.dropped,
            self.tally.on_tokens_a_macro_made
        );
        println!(
            "  suggestions: {}; in generated code and dropped: {}",
            self.tally.suggestions, self.tally.suggestions_in_generated_code
        );
        println!(
            "  file names in rustc's spans: {}; absolute: {}; with backslashes: {}; with both separators: {}",
            self.paths.spans,
            self.paths.absolute,
            self.paths.with_backslashes,
            self.paths.with_both_separators
        );
        println!(
            "controls: {} of {} unchanged by the remapper",
            self.controls_kept, self.controls
        );
        passed && controls
    }
}

fn every_span(error: &RustcError) -> impl Iterator<Item = &Span> {
    error
        .spans
        .iter()
        .chain(error.notes.iter().flat_map(|note| &note.spans))
}

fn print(label: &str, kind: &str, column: &Column) {
    for (index, line) in column.lines.iter().enumerate() {
        let label = if index == 0 { label } else { "" };
        println!("  {label:<15} {kind} {line}");
    }
}

fn same_error(case: &Case, code: Option<&str>, message: &str) -> bool {
    code == case.code.as_deref()
        && case
            .message
            .as_ref()
            .is_none_or(|expected| expected == message)
}

fn on_a_mark(case: &Case, place: &Place, with_col: bool) -> bool {
    case.marks.iter().any(|mark| {
        mark.file == place.file && mark.line == place.line && (!with_col || mark.col == place.col)
    })
}

fn every_mark_is_hit(case: &Case, places: &[&Place]) -> bool {
    case.marks.iter().all(|mark| {
        places.iter().any(|place| {
            mark.file == place.file && mark.line == place.line && mark.col == place.col
        })
    })
}

fn rustc_column(case: &Case, root: &str, errors: &[RustcError], show_spans: bool) -> Column {
    let mut lines = Vec::new();
    let mut places = Vec::new();
    let mut exact = true;
    for error in errors {
        let code = error.code.as_deref().unwrap_or("no code");
        let Some(primary) = error.primary() else {
            lines.push(format!("no place {code}"));
            exact = false;
            continue;
        };
        let place = Place {
            file: paths::relative(root, &primary.file),
            line: primary.line,
            col: primary.col,
        };
        let class = if !same_error(case, error.code.as_deref(), &error.message) {
            "another error"
        } else if on_a_mark(case, &place, true) {
            "exact"
        } else if Path::new(&format!("{}.map.json", primary.file)).exists() {
            "generated file"
        } else if primary.covers_the_macro_call() {
            "macro call"
        } else if on_a_mark(case, &place, false) {
            "right line"
        } else {
            "other line"
        };
        exact &= class == "exact";
        lines.push(format!(
            "{}:{}:{} {code} [{class}]",
            place.file, place.line, place.col
        ));
        if show_spans {
            lines.extend(details(root, error));
        }
        places.push(place);
    }
    if errors.is_empty() {
        lines.push("no error".to_owned());
    }
    exact &= every_mark_is_hit(case, &places.iter().collect::<Vec<_>>());
    Column { exact, lines }
}

fn remapped_column(case: &Case, findings: &[Finding], show_spans: bool) -> Column {
    let mut lines = Vec::new();
    let mut exact = findings.len() == case.marks.len();
    for finding in findings {
        let class = if !same_error(case, finding.rustc_code.as_deref(), &finding.message) {
            "another error"
        } else if on_a_mark(case, &finding.place, true) {
            "exact"
        } else if finding.unmapped {
            "generated file"
        } else if on_a_mark(case, &finding.place, false) {
            "right line"
        } else {
            "other line"
        };
        exact &= class == "exact";
        let mut line = format!(
            "{}:{}:{} {} [{class}]",
            finding.place.file,
            finding.place.line,
            finding.place.col,
            finding.rustc_code.as_deref().unwrap_or("no code")
        );
        if let Some(code) = &finding.code {
            line.push_str(&format!(" as {code}"));
        }
        if let Some(from) = &finding.remapped_from {
            line.push_str(&format!(", from {from}"));
        }
        if finding.merged > 1 {
            line.push_str(&format!(", {} rustc errors in one", finding.merged));
        }
        lines.push(line);
        for related in finding.related.iter().filter(|_| show_spans) {
            lines.push(format!(
                "    {}:{}:{} {}",
                related.place.file, related.place.line, related.place.col, related.text
            ));
        }
    }
    if findings.is_empty() {
        lines.push("no finding".to_owned());
    }
    let places: Vec<&Place> = findings.iter().map(|finding| &finding.place).collect();
    exact &= every_mark_is_hit(case, &places);
    Column { exact, lines }
}

fn details(root: &str, error: &RustcError) -> Vec<String> {
    let mut lines = vec![format!("    {}", error.message)];
    for span in &error.spans {
        lines.push(format!("    span {}", span_text(root, span)));
    }
    for note in &error.notes {
        lines.push(format!("    {}: {}", note.level, note.message));
        for span in &note.spans {
            lines.push(format!("      span {}", span_text(root, span)));
        }
    }
    lines
}

fn span_text(root: &str, span: &Span) -> String {
    let mut text = format!(
        "{}:{}:{}-{}:{}",
        paths::relative(root, &span.file),
        span.line,
        span.col,
        span.end_line,
        span.end_col
    );
    if span.primary {
        text.push_str(" primary");
    }
    if let Some(label) = &span.label {
        text.push_str(&format!(" label={label:?}"));
    }
    if let Some(suggestion) = &span.suggestion {
        text.push_str(&format!(" suggestion={suggestion:?}"));
    }
    if let Some(expansion) = &span.expansion {
        text.push_str(&format!(
            " in {} called at {}:{}",
            expansion.macro_name, expansion.call_site.line, expansion.call_site.col
        ));
    }
    text.push_str(&format!(" raw={:?}", span.file));
    text
}
