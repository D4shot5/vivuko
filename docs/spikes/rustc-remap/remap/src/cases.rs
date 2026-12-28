use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::Failure;

const MARK: char = '§';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) col: usize,
}

pub(crate) struct Case {
    pub(crate) name: String,
    pub(crate) counts: bool,
    pub(crate) source: String,
    pub(crate) mistake: String,
    pub(crate) code: Option<String>,
    pub(crate) message: Option<String>,
    pub(crate) files: Vec<(String, String)>,
    pub(crate) marks: Vec<Mark>,
}

pub(crate) fn load(folder: &Path) -> Result<Vec<Case>, Failure> {
    let index = folder.join("cases.json");
    let text = fs::read_to_string(&index).map_err(|error| Failure::at(&index, &error))?;
    let listed: Vec<Value> =
        serde_json::from_str(&text).map_err(|error| Failure::at(&index, &error))?;
    listed.iter().map(|entry| case(folder, entry)).collect()
}

fn case(folder: &Path, entry: &Value) -> Result<Case, Failure> {
    let field = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
    let name = field("name").ok_or_else(|| Failure::new("a case has no name"))?;
    let mut files = Vec::new();
    let mut marks = Vec::new();
    let mut written = Vec::new();
    collect(&folder.join(&name), "", &mut written)?;
    written.sort();
    for (file, marked) in written {
        let (text, found) = unmark(&file, &marked);
        files.push((file, text));
        marks.extend(found);
    }
    Ok(Case {
        counts: entry.get("counts").and_then(Value::as_bool) == Some(true),
        source: field("source").unwrap_or_default(),
        mistake: field("mistake").unwrap_or_default(),
        code: field("code"),
        message: field("message"),
        name,
        files,
        marks,
    })
}

fn collect(folder: &Path, prefix: &str, found: &mut Vec<(String, String)>) -> Result<(), Failure> {
    if !folder.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(folder).map_err(|error| Failure::at(folder, &error))? {
        let path = entry.map_err(|error| Failure::at(folder, &error))?.path();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let inside = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            collect(&path, &inside, found)?;
        } else {
            let text = fs::read_to_string(&path).map_err(|error| Failure::at(&path, &error))?;
            found.push((inside, text));
        }
    }
    Ok(())
}

fn unmark(file: &str, marked: &str) -> (String, Vec<Mark>) {
    let mut text = String::new();
    let mut marks = Vec::new();
    let (mut line, mut col) = (1, 1);
    for character in marked.chars() {
        if character == MARK {
            marks.push(Mark {
                file: file.to_owned(),
                line,
                col,
            });
            continue;
        }
        if character == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
        text.push(character);
    }
    (text, marks)
}

#[cfg(test)]
mod tests {
    use super::{Mark, unmark};

    #[test]
    fn a_mark_gives_the_line_and_the_column_in_characters_and_leaves_the_text() {
        let (text, marks) = unmark("a.rs", "fn a() {\n    \"♥\"; §b();\n}\n");
        assert_eq!(text, "fn a() {\n    \"♥\"; b();\n}\n");
        assert_eq!(
            marks,
            [Mark {
                file: "a.rs".to_owned(),
                line: 2,
                col: 10
            }]
        );
    }
}
