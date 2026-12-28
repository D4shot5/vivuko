use std::io;

use serde_json::Value;
use vivuko_diag::{Diagnostic, Report};

use crate::text;

/// What a command answers: a report of findings, or data.
///
/// ```
/// use vivuko_cli::Answer;
/// use vivuko_diag::Report;
///
/// let clean: Answer = Report::new().into();
/// # drop(clean);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    content: Content,
    with_errors: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Content {
    Report(Report),
    Data { json: Value, text: String },
}

impl Answer {
    /// Data: `json` is printed with `--json`, `text` without.
    ///
    /// ```
    /// use serde_json::json;
    /// use vivuko_cli::{Answer, Cli};
    ///
    /// let cli = Cli::new().command("count", |_| Ok(Answer::data(json!({ "posts": 3 }), "3 posts")));
    /// let mut out = Vec::new();
    /// cli.run(&["count"], &mut out, &mut Vec::new());
    /// assert_eq!(out, b"3 posts\n");
    /// ```
    #[must_use]
    pub fn data(json: Value, text: &str) -> Answer {
        Self {
            content: Content::Data {
                json,
                text: text.to_owned(),
            },
            with_errors: false,
        }
    }

    /// The same answer with exit code 1, for data that tells of errors.
    ///
    /// ```
    /// use serde_json::json;
    /// use vivuko_cli::{Answer, Cli};
    ///
    /// let cli = Cli::new().command("status", |_| {
    ///     Ok(Answer::data(json!({ "broken": ["check"] }), "check is broken").with_errors())
    /// });
    /// assert_eq!(cli.run(&["status"], &mut Vec::new(), &mut Vec::new()), 1);
    /// ```
    #[must_use]
    pub fn with_errors(mut self) -> Answer {
        self.with_errors = true;
        self
    }

    pub(crate) fn has_errors(&self) -> bool {
        self.with_errors || matches!(&self.content, Content::Report(report) if report.has_errors())
    }

    pub(crate) fn render(&self, as_json: bool) -> io::Result<String> {
        match (&self.content, as_json) {
            (Content::Report(report), true) => report.to_json().map_err(io::Error::other),
            (Content::Report(report), false) => Ok(text::report(report)),
            (Content::Data { json, .. }, true) => Ok(json.to_string()),
            (Content::Data { text, .. }, false) => Ok(text.clone()),
        }
    }
}

impl From<Report> for Answer {
    fn from(report: Report) -> Self {
        Self {
            content: Content::Report(report),
            with_errors: false,
        }
    }
}

pub(crate) fn failure(diagnostic: Diagnostic) -> Answer {
    let mut report = Report::new();
    report.push(diagnostic);
    report.into()
}
