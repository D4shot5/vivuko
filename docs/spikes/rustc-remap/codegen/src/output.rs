use serde_json::{Map, Value, json};

use crate::Generated;
use crate::scan::Place;

pub(crate) struct Origin {
    pub(crate) file: String,
    pub(crate) at: Place,
    pub(crate) what: String,
    pub(crate) code: Option<&'static str>,
    pub(crate) evidence: Option<Value>,
}

impl Origin {
    pub(crate) fn new(file: &str, at: Place, what: impl Into<String>) -> Self {
        Self {
            file: file.to_owned(),
            at,
            what: what.into(),
            code: None,
            evidence: None,
        }
    }
}

pub(crate) struct Output {
    code: String,
    line: usize,
    col: usize,
    entries: Vec<Value>,
}

impl Output {
    pub(crate) fn new() -> Self {
        Self {
            code: String::new(),
            line: 1,
            col: 1,
            entries: Vec::new(),
        }
    }

    pub(crate) fn plain(&mut self, text: &str) {
        for character in text.chars() {
            if character == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
        }
        self.code.push_str(text);
    }

    pub(crate) fn line(&mut self, text: &str) {
        self.plain(text);
        self.plain("\n");
    }

    pub(crate) fn mapped(&mut self, text: &str, origin: &Origin) {
        let mut entry = Map::new();
        entry.insert("line".to_owned(), json!(self.line));
        entry.insert("col".to_owned(), json!(self.col));
        self.plain(text);
        entry.insert("end_col".to_owned(), json!(self.col));
        entry.insert("file".to_owned(), json!(origin.file));
        entry.insert(
            "at".to_owned(),
            json!({ "line": origin.at.line, "col": origin.at.col }),
        );
        entry.insert("what".to_owned(), json!(origin.what));
        if let Some(code) = origin.code {
            entry.insert("code".to_owned(), json!(code));
        }
        if let Some(evidence) = &origin.evidence {
            entry.insert("evidence".to_owned(), evidence.clone());
        }
        self.entries.push(Value::Object(entry));
    }

    pub(crate) fn finish(self) -> Generated {
        let map = json!({ "entries": self.entries });
        Generated {
            code: self.code,
            map: format!("{map:#}\n"),
        }
    }
}
