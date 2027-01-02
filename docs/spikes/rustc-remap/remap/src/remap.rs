use std::collections::BTreeMap;

use serde_json::Value;

use crate::cargo::{RustcError, Span};
use crate::map::{Entry, SourceMap};
use crate::paths;

const NOT_SEND: &str = "future cannot be sent between threads safely";
const NOT_SEND_VALUE: &str = "which is not `Send`";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct Related {
    pub place: Place,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub secondary: usize,
    pub in_the_generated_file: usize,
    pub moved_to_the_source: usize,
    pub dropped: usize,
    pub on_tokens_a_macro_made: usize,
    pub suggestions: usize,
    pub suggestions_in_generated_code: usize,
}

impl Tally {
    pub fn add(&mut self, other: Self) {
        self.secondary += other.secondary;
        self.in_the_generated_file += other.in_the_generated_file;
        self.moved_to_the_source += other.moved_to_the_source;
        self.dropped += other.dropped;
        self.on_tokens_a_macro_made += other.on_tokens_a_macro_made;
        self.suggestions += other.suggestions;
        self.suggestions_in_generated_code += other.suggestions_in_generated_code;
    }
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub place: Place,
    pub rustc_place: Place,
    pub code: Option<String>,
    pub rustc_code: Option<String>,
    pub message: String,
    pub remapped_from: Option<String>,
    pub evidence: Option<Value>,
    pub unmapped: bool,
    pub merged: usize,
    pub related: Vec<Related>,
    pub tally: Tally,
}

impl Finding {
    pub fn moved(&self) -> bool {
        self.place != self.rustc_place
    }

    fn same_as(&self, other: &Self) -> bool {
        self.place == other.place
            && self.rustc_code == other.rustc_code
            && (self.rustc_code.is_some() || self.message == other.message)
    }
}

enum Lookup {
    Written,
    Unmapped,
    Mapped(Entry),
}

#[derive(Default)]
pub struct Maps {
    loaded: BTreeMap<String, Option<SourceMap>>,
}

impl Maps {
    pub fn insert(&mut self, generated: &str, map: SourceMap) {
        self.loaded.insert(generated.to_owned(), Some(map));
    }

    fn lookup(&mut self, span: &Span) -> Lookup {
        let map = self
            .loaded
            .entry(span.file.clone())
            .or_insert_with(|| SourceMap::beside(&span.file));
        match map {
            None => Lookup::Written,
            Some(map) => map
                .find(span.line, span.col)
                .map_or(Lookup::Unmapped, |entry| Lookup::Mapped(entry.clone())),
        }
    }
}

pub fn remap(root: &str, errors: &[RustcError], maps: &mut Maps) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    for found in errors.iter().filter_map(|error| finding(root, error, maps)) {
        match findings.iter_mut().find(|known| known.same_as(&found)) {
            Some(known) => {
                known.merged += 1;
                known.tally.add(found.tally);
                if found.remapped_from.is_none() {
                    known.remapped_from = None;
                }
            }
            None => findings.push(found),
        }
    }
    findings
}

fn finding(root: &str, error: &RustcError, maps: &mut Maps) -> Option<Finding> {
    let primary = error.primary()?;
    let rustc_place = place(root, primary);
    let mut found = Finding {
        place: rustc_place.clone(),
        rustc_place,
        code: None,
        rustc_code: error.code.clone(),
        message: error.message.clone(),
        remapped_from: primary.macro_name().map(|name| format!("expanded {name}")),
        evidence: None,
        unmapped: false,
        merged: 1,
        related: Vec::new(),
        tally: Tally::default(),
    };
    match maps.lookup(primary) {
        Lookup::Mapped(entry) => {
            found.place = source(&entry);
            found.code = entry.code;
            found.evidence = entry.evidence;
            found.remapped_from = Some(generated(primary));
        }
        Lookup::Unmapped => {
            found.unmapped = true;
            found.remapped_from = Some(generated(primary));
        }
        Lookup::Written => {
            if let Some(value) = value_that_is_not_send(error, primary) {
                found.place = place(root, value);
            }
        }
    }
    for (span, text) in secondary(error) {
        relate(root, span, text, maps, &mut found);
    }
    Some(found)
}

fn value_that_is_not_send<'a>(error: &'a RustcError, primary: &Span) -> Option<&'a Span> {
    if error.message != NOT_SEND || primary.macro_name().is_none() {
        return None;
    }
    error
        .notes
        .iter()
        .flat_map(|note| &note.spans)
        .find(|span| {
            span.label
                .as_ref()
                .is_some_and(|label| label.ends_with(NOT_SEND_VALUE))
        })
}

fn secondary(error: &RustcError) -> impl Iterator<Item = (&Span, String)> {
    let labels = error
        .spans
        .iter()
        .filter(|span| !span.primary)
        .map(|span| (span, span.label.clone().unwrap_or_default()));
    let notes = error.notes.iter().flat_map(|note| {
        note.spans.iter().map(|span| {
            let text = match span.label.as_deref() {
                Some(label) if !label.is_empty() => format!("{}: {label}", note.message),
                _ => note.message.clone(),
            };
            (span, text)
        })
    });
    labels.chain(notes)
}

fn relate(root: &str, span: &Span, text: String, maps: &mut Maps, found: &mut Finding) {
    let lookup = maps.lookup(span);
    if span.suggestion.is_some() {
        found.tally.suggestions += 1;
        if span.macro_name().is_some() || !matches!(lookup, Lookup::Written) {
            found.tally.suggestions_in_generated_code += 1;
        }
        return;
    }
    found.tally.secondary += 1;
    match lookup {
        Lookup::Mapped(entry) => {
            found.tally.in_the_generated_file += 1;
            found.tally.moved_to_the_source += 1;
            found.related.push(Related {
                place: source(&entry),
                text: format!("{text} ({})", entry.what),
            });
        }
        Lookup::Unmapped => {
            found.tally.in_the_generated_file += 1;
            found.tally.dropped += 1;
        }
        Lookup::Written => {
            if span.macro_name().is_some() {
                found.tally.on_tokens_a_macro_made += 1;
            }
            found.related.push(Related {
                place: place(root, span),
                text,
            });
        }
    }
}

fn place(root: &str, span: &Span) -> Place {
    Place {
        file: paths::relative(root, &span.file),
        line: span.line,
        col: span.col,
    }
}

fn source(entry: &Entry) -> Place {
    Place {
        file: entry.file.clone(),
        line: entry.at_line,
        col: entry.at_col,
    }
}

fn generated(span: &Span) -> String {
    let name = span
        .file
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(span.file.as_str());
    format!("generated {name}")
}
