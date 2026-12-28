use std::fs;

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Entry {
    line: usize,
    col: usize,
    end_col: usize,
    pub file: String,
    pub at_line: usize,
    pub at_col: usize,
    pub what: String,
    pub code: Option<String>,
    pub evidence: Option<Value>,
}

#[derive(Clone, Debug, Default)]
pub struct SourceMap {
    entries: Vec<Entry>,
}

impl SourceMap {
    pub fn beside(generated: &str) -> Option<Self> {
        Self::parse(&fs::read_to_string(format!("{generated}.map.json")).ok()?)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let map: Value = serde_json::from_str(text).ok()?;
        let entries = map.get("entries")?.as_array()?;
        Some(Self {
            entries: entries.iter().filter_map(entry).collect(),
        })
    }

    pub fn find(&self, line: usize, col: usize) -> Option<&Entry> {
        self.entries
            .iter()
            .filter(|entry| entry.line == line && entry.col <= col && col < entry.end_col)
            .min_by_key(|entry| entry.end_col - entry.col)
    }
}

fn entry(value: &Value) -> Option<Entry> {
    let at = value.get("at")?;
    Some(Entry {
        line: number(value, "line")?,
        col: number(value, "col")?,
        end_col: number(value, "end_col")?,
        file: value.get("file")?.as_str()?.to_owned(),
        at_line: number(at, "line")?,
        at_col: number(at, "col")?,
        what: value.get("what")?.as_str()?.to_owned(),
        code: value.get("code").and_then(Value::as_str).map(str::to_owned),
        evidence: value.get("evidence").cloned(),
    })
}

fn number(value: &Value, key: &str) -> Option<usize> {
    usize::try_from(value.get(key)?.as_u64()?).ok()
}

#[cfg(test)]
mod tests {
    use super::SourceMap;

    const MAP: &str = r#"{ "entries": [
        { "line": 3, "col": 1, "end_col": 40, "file": "src/routes/a.rs", "at": { "line": 4, "col": 15 }, "what": "the whole line", "code": "S0107" },
        { "line": 3, "col": 20, "end_col": 24, "file": "src/routes/a.rs", "at": { "line": 9, "col": 9 }, "what": "one token" }
    ] }"#;

    #[test]
    fn the_narrowest_entry_that_holds_the_column_wins() {
        let map = SourceMap::parse(MAP).unwrap_or_default();
        let found = map
            .find(3, 21)
            .map(|entry| (entry.at_line, entry.what.as_str()));
        assert_eq!(found, Some((9, "one token")));
        let found = map
            .find(3, 5)
            .map(|entry| (entry.at_line, entry.code.as_deref()));
        assert_eq!(found, Some((4, Some("S0107"))));
    }

    #[test]
    fn a_position_outside_every_entry_is_not_moved() {
        let map = SourceMap::parse(MAP).unwrap_or_default();
        assert!(map.find(3, 40).is_none());
        assert!(map.find(4, 5).is_none());
    }
}
