use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Span {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub primary: bool,
    pub label: Option<String>,
    pub suggestion: Option<String>,
    pub expansion: Option<Expansion>,
}

const DESUGARING: &str = "desugaring of";

impl Span {
    pub fn macro_name(&self) -> Option<&str> {
        let expansion = self.expansion.as_ref()?;
        if expansion.macro_name.starts_with(DESUGARING) {
            expansion.call_site.macro_name()
        } else {
            Some(&expansion.macro_name)
        }
    }

    pub fn covers_the_macro_call(&self) -> bool {
        self.expansion.as_ref().is_some_and(|expansion| {
            let call = &expansion.call_site;
            (call.line, call.col, call.end_line, call.end_col)
                == (self.line, self.col, self.end_line, self.end_col)
        })
    }
}

#[derive(Clone, Debug)]
pub struct Expansion {
    pub macro_name: String,
    pub call_site: Box<Span>,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub level: String,
    pub message: String,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug)]
pub struct RustcError {
    pub code: Option<String>,
    pub message: String,
    pub spans: Vec<Span>,
    pub notes: Vec<Note>,
}

impl RustcError {
    pub fn primary(&self) -> Option<&Span> {
        self.spans.iter().find(|span| span.primary)
    }
}

pub struct Check {
    pub errors: Vec<RustcError>,
    pub compiled: Option<bool>,
}

pub fn read(stdout: &str) -> Check {
    let lines: Vec<Value> = stdout
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    Check {
        errors: lines.iter().filter_map(error).collect(),
        compiled: lines
            .iter()
            .filter(|line| text(line, "reason").as_deref() == Some("build-finished"))
            .find_map(|line| line.get("success")?.as_bool()),
    }
}

fn error(line: &Value) -> Option<RustcError> {
    if text(line, "reason").as_deref() != Some("compiler-message") {
        return None;
    }
    let message = line.get("message")?;
    if text(message, "level").as_deref() != Some("error") {
        return None;
    }
    let spans = spans(message);
    let wording = text(message, "message")?;
    if spans.is_empty() && wording.starts_with("aborting due to") {
        return None;
    }
    Some(RustcError {
        code: message.get("code").and_then(|code| text(code, "code")),
        message: wording,
        spans,
        notes: message
            .get("children")
            .and_then(Value::as_array)
            .map(|children| children.iter().filter_map(note).collect())
            .unwrap_or_default(),
    })
}

fn note(child: &Value) -> Option<Note> {
    Some(Note {
        level: text(child, "level")?,
        message: text(child, "message")?,
        spans: spans(child),
    })
}

fn spans(message: &Value) -> Vec<Span> {
    message
        .get("spans")
        .and_then(Value::as_array)
        .map(|spans| spans.iter().filter_map(span).collect())
        .unwrap_or_default()
}

fn span(value: &Value) -> Option<Span> {
    Some(Span {
        file: text(value, "file_name")?,
        line: number(value, "line_start")?,
        col: number(value, "column_start")?,
        end_line: number(value, "line_end")?,
        end_col: number(value, "column_end")?,
        primary: value.get("is_primary")?.as_bool()?,
        label: text(value, "label"),
        suggestion: text(value, "suggested_replacement"),
        expansion: value.get("expansion").and_then(expansion),
    })
}

fn expansion(value: &Value) -> Option<Expansion> {
    Some(Expansion {
        macro_name: text(value, "macro_decl_name")?,
        call_site: Box::new(span(value.get("span")?)?),
    })
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn number(value: &Value, key: &str) -> Option<usize> {
    usize::try_from(value.get(key)?.as_u64()?).ok()
}
