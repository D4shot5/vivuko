use std::path::Path;

use ignore::WalkBuilder;
use vivuko_diag::{Diagnostic, Location};

const CODE: &str = "G1-CONFIG-COMMENT";
const MESSAGE: &str =
    "Comment in a config file. Use a reason or rationale field, an ADR or the commit message.";
const FIX: &str =
    "delete the comment; move its meaning into a schema field, an ADR or the commit message";
const SKIPPED_DIRS: [&str; 2] = [".git", "target"];
const TOOL_WRITTEN: [&str; 3] = [
    "supply-chain/config.toml",
    "supply-chain/audits.toml",
    "supply-chain/imports.lock",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Clone, Copy)]
enum Kind {
    Toml,
    Yaml,
    Json,
}

pub(crate) fn scan(root: &Path) -> Vec<Diagnostic> {
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(|entry| {
            entry
                .file_name()
                .to_str()
                .is_none_or(|name| !SKIPPED_DIRS.contains(&name))
        })
        .build();
    let mut diagnostics = Vec::new();
    for entry in walker {
        match entry {
            Ok(entry) => diagnostics.extend(scan_file(root, entry.path())),
            Err(error) => diagnostics.push(Diagnostic::error(CODE, error.to_string())),
        }
    }
    diagnostics
}

fn scan_file(root: &Path, path: &Path) -> Vec<Diagnostic> {
    let relative = relative_path(root, path);
    let Some(kind) = kind_of(path) else {
        return Vec::new();
    };
    if TOOL_WRITTEN.contains(&relative.as_str()) {
        return Vec::new();
    }
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            return vec![Diagnostic::error(
                CODE,
                format!("cannot read {relative}: {error}"),
            )];
        }
    };
    let positions = match kind {
        Kind::Toml => toml_comments(&text),
        Kind::Yaml => yaml_comments(&text),
        Kind::Json => json_comments(&text),
    };
    positions
        .into_iter()
        .map(|at| {
            Diagnostic::error(CODE, MESSAGE)
                .at(Location::new(relative.clone(), at.line, at.column))
                .with_fix(FIX)
        })
        .collect()
}

fn kind_of(path: &Path) -> Option<Kind> {
    match path.extension()?.to_str()? {
        "toml" => Some(Kind::Toml),
        "yml" | "yaml" => Some(Kind::Yaml),
        "json" => Some(Kind::Json),
        _ => None,
    }
}

fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

struct Cursor {
    chars: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
}

impl Cursor {
    fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            index: 0,
            line: 1,
            column: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn at(&self, token: &str) -> bool {
        token
            .chars()
            .enumerate()
            .all(|(offset, want)| self.chars.get(self.index.saturating_add(offset)) == Some(&want))
    }

    fn position(&self) -> Position {
        Position {
            line: self.line,
            column: self.column,
        }
    }

    fn bump(&mut self) -> Option<char> {
        let current = self.peek()?;
        self.index = self.index.saturating_add(1);
        if current == '\n' {
            self.line = self.line.saturating_add(1);
            self.column = 1;
        } else {
            self.column = self.column.saturating_add(1);
        }
        Some(current)
    }

    fn bump_n(&mut self, count: usize) {
        for _ in 0..count {
            if self.bump().is_none() {
                return;
            }
        }
    }

    fn skip_line(&mut self) {
        while let Some(current) = self.peek() {
            if current == '\n' {
                return;
            }
            self.bump();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TomlState {
    Code,
    Basic,
    Literal,
    MultiBasic,
    MultiLiteral,
}

pub(crate) fn toml_comments(text: &str) -> Vec<Position> {
    let mut cursor = Cursor::new(text);
    let mut state = TomlState::Code;
    let mut found = Vec::new();
    while let Some(current) = cursor.peek() {
        state = match state {
            TomlState::Code => toml_code(&mut cursor, current, &mut found),
            TomlState::Basic => toml_basic(&mut cursor, current),
            TomlState::Literal => toml_closing(&mut cursor, current, '\'', TomlState::Literal),
            TomlState::MultiBasic => toml_multi(&mut cursor, current, "\"\"\"", true),
            TomlState::MultiLiteral => toml_multi(&mut cursor, current, "'''", false),
        };
    }
    found
}

fn toml_code(cursor: &mut Cursor, current: char, found: &mut Vec<Position>) -> TomlState {
    if cursor.at("\"\"\"") {
        cursor.bump_n(3);
        return TomlState::MultiBasic;
    }
    if cursor.at("'''") {
        cursor.bump_n(3);
        return TomlState::MultiLiteral;
    }
    match current {
        '#' => {
            found.push(cursor.position());
            cursor.skip_line();
            TomlState::Code
        }
        '"' => {
            cursor.bump();
            TomlState::Basic
        }
        '\'' => {
            cursor.bump();
            TomlState::Literal
        }
        _ => {
            cursor.bump();
            TomlState::Code
        }
    }
}

fn toml_basic(cursor: &mut Cursor, current: char) -> TomlState {
    if current == '\\' {
        cursor.bump_n(2);
        return TomlState::Basic;
    }
    toml_closing(cursor, current, '"', TomlState::Basic)
}

fn toml_closing(cursor: &mut Cursor, current: char, quote: char, open: TomlState) -> TomlState {
    cursor.bump();
    if current == quote || current == '\n' {
        TomlState::Code
    } else {
        open
    }
}

fn toml_multi(cursor: &mut Cursor, current: char, close: &str, escapes: bool) -> TomlState {
    let open = if escapes {
        TomlState::MultiBasic
    } else {
        TomlState::MultiLiteral
    };
    if escapes && current == '\\' {
        cursor.bump_n(2);
        return open;
    }
    if cursor.at(close) {
        cursor.bump_n(3);
        return TomlState::Code;
    }
    cursor.bump();
    open
}

pub(crate) fn json_comments(text: &str) -> Vec<Position> {
    let mut cursor = Cursor::new(text);
    let mut in_string = false;
    let mut found = Vec::new();
    while let Some(current) = cursor.peek() {
        if in_string {
            match current {
                '\\' => cursor.bump_n(2),
                '"' => {
                    in_string = false;
                    cursor.bump();
                }
                _ => {
                    cursor.bump();
                }
            }
        } else if cursor.at("//") || cursor.at("/*") {
            found.push(cursor.position());
            cursor.skip_line();
        } else {
            in_string = current == '"';
            cursor.bump();
        }
    }
    found
}

pub(crate) fn yaml_comments(text: &str) -> Vec<Position> {
    let mut found = Vec::new();
    let mut block_indent: Option<usize> = None;
    for (number, line) in text.lines().enumerate() {
        let indent = line.chars().take_while(|c| *c == ' ').count();
        if let Some(parent) = block_indent {
            if line.trim().is_empty() || indent > parent {
                continue;
            }
            block_indent = None;
        }
        let (content, comment_column) = yaml_line(line);
        if let Some(column) = comment_column {
            found.push(Position {
                line: number.saturating_add(1),
                column,
            });
        }
        if opens_block_scalar(&content) {
            block_indent = Some(indent);
        }
    }
    found
}

fn yaml_line(line: &str) -> (String, Option<usize>) {
    let mut quote: Option<char> = None;
    let mut previous: Option<char> = None;
    let mut content = String::new();
    let mut escaped = false;
    for (offset, current) in line.chars().enumerate() {
        match quote {
            Some('"') if escaped => escaped = false,
            Some('"') if current == '\\' => escaped = true,
            Some(open) if current == open => quote = None,
            None if current == '#' && previous.is_none_or(char::is_whitespace) => {
                return (content, Some(offset.saturating_add(1)));
            }
            None if (current == '"' || current == '\'') && opens_quote(previous, &content) => {
                quote = Some(current);
            }
            Some(_) | None => {}
        }
        content.push(current);
        previous = Some(current);
    }
    (content, None)
}

fn opens_quote(previous: Option<char>, content: &str) -> bool {
    match previous {
        None => true,
        Some(c) if c.is_whitespace() => content
            .trim_end()
            .chars()
            .last()
            .is_none_or(|last| matches!(last, ':' | '-' | ',' | '[' | '{' | '?')),
        Some(c) => matches!(c, '[' | '{' | ','),
    }
}

fn opens_block_scalar(content: &str) -> bool {
    let Some(last) = content.split_whitespace().last() else {
        return false;
    };
    let mut chars = last.chars();
    let starts_block = matches!(chars.next(), Some('|' | '>'));
    let rest_is_modifier = chars.all(|c| c == '-' || c == '+' || c.is_ascii_digit());
    let before = content
        .trim_end()
        .strip_suffix(last)
        .unwrap_or_default()
        .trim_end();
    starts_block
        && rest_is_modifier
        && (before.is_empty() || before.ends_with(':') || before.ends_with('-'))
}

#[cfg(test)]
mod tests {
    use super::{Position, json_comments, toml_comments, yaml_comments};

    fn lines(found: &[Position]) -> Vec<usize> {
        found.iter().map(|at| at.line).collect()
    }

    #[test]
    fn toml_flags_full_line_and_trailing_comments() {
        let text = "# header\n[a]\nkey = 1 # trailing\n";

        let found = toml_comments(text);

        assert_eq!(
            found,
            vec![
                Position { line: 1, column: 1 },
                Position { line: 3, column: 9 }
            ]
        );
    }

    #[test]
    fn toml_ignores_hashes_inside_every_string_kind() {
        let text = concat!(
            "a = \"#basic \\\" # still\"\n",
            "b = '#literal'\n",
            "c = \"\"\"\n# multi basic\n\"\"\"\n",
            "d = '''\n# multi literal\n'''\n",
            "e = { reason = \"use #[job]\" }\n",
        );

        assert_eq!(toml_comments(text), Vec::new());
    }

    #[test]
    fn toml_flags_comment_after_closed_string() {
        assert_eq!(lines(&toml_comments("a = \"x\" # why\n")), vec![1]);
    }

    #[test]
    fn yaml_flags_full_line_and_trailing_comments() {
        let text = "# top\nname: ci # trailing\nkey: value\n";

        assert_eq!(lines(&yaml_comments(text)), vec![1, 2]);
    }

    #[test]
    fn yaml_ignores_hashes_in_quotes_and_plain_scalars() {
        let text = concat!(
            "a: \"# quoted\"\n",
            "b: '# single'\n",
            "c: issue#12\n",
            "d: don't # flagged\n",
            "regex: '^#\\[(rustfmt::skip)'\n",
        );

        assert_eq!(lines(&yaml_comments(text)), vec![4]);
    }

    #[test]
    fn yaml_ignores_hashes_inside_block_scalars() {
        let text = concat!(
            "steps:\n",
            "  - run: |\n",
            "      # shell comment, not yaml\n",
            "      echo hi\n",
            "  - name: next\n",
            "# yaml comment\n",
        );

        assert_eq!(lines(&yaml_comments(text)), vec![6]);
    }

    #[test]
    fn yaml_ignores_block_scalar_in_list_item() {
        let text = "valid:\n  - |\n    // fine\n    # also content\nnext: 1\n";

        assert_eq!(yaml_comments(text), Vec::new());
    }

    #[test]
    fn json_flags_line_and_block_comments() {
        let text = "{\n  // line\n  \"a\": 1 /* block */\n}\n";

        assert_eq!(lines(&json_comments(text)), vec![2, 3]);
    }

    #[test]
    fn json_ignores_slashes_inside_strings() {
        let text = r#"{"url": "https://example.com/a//b", "q": "\"//\" /*"}"#;

        assert_eq!(json_comments(text), Vec::new());
    }
}
