use std::path::Path;

use vivuko_diag::Diagnostic;

use super::{AcceptFile, CODE, error};
use crate::tool::{self, Run};

const TEST_ATTRIBUTES: [&[&str]; 3] = [
    &["#", "[", "test"],
    &["#", "[", "vivuko", ":", ":", "test"],
    &["#", "[", "tokio", ":", ":", "test"],
];
const TEST_MODULE: [&str; 9] = ["#", "[", "cfg", "(", "test", ")", "]", "mod", "tests"];
const FILES_PER_RUN: usize = 100;
const MIN_UNDERSCORES: usize = 3;
const RUSTFMT_ARGS: [&str; 5] = ["--check", "--color", "never", "--edition", "2024"];
const FORMAT_FIX: &str = "run rustfmt --edition 2024 on the accept files";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    text: String,
    line: usize,
}

#[derive(Debug, PartialEq, Eq)]
struct Test {
    name: String,
    line: usize,
    asserts: bool,
}

pub(super) fn test_names(text: &str) -> Vec<String> {
    tests(&lex(text))
        .into_iter()
        .map(|test| test.name)
        .collect()
}

pub(super) fn problems(text: &str) -> Vec<(usize, String)> {
    let tokens = lex(text);
    let tests = tests(&tokens);
    let mut problems = Vec::new();
    if tests.is_empty() {
        problems.push((1, "has no test".to_owned()));
    }
    for test in tests {
        if test.name.matches('_').count() < MIN_UNDERSCORES {
            problems.push((
                test.line,
                format!(
                    "test `{}` is not a sentence of four words or more",
                    test.name
                ),
            ));
        }
        if !test.asserts {
            problems.push((test.line, format!("test `{}` asserts nothing", test.name)));
        }
    }
    for (index, token) in tokens.iter().enumerate() {
        let rest = tokens.get(index..).unwrap_or_default();
        if let Some(found) = placeholder(rest) {
            problems.push((token.line, format!("holds {found}")));
        }
    }
    problems
}

pub(super) fn is_one_test_module(text: &str) -> bool {
    let tokens = lex(text);
    starts(&tokens, &TEST_MODULE)
        && group(&tokens, "{", "}").is_some_and(|(_, closing)| closing.len() == 1)
}

pub(super) fn unformatted(root: &Path, files: &[AcceptFile]) -> Vec<Diagnostic> {
    files
        .chunks(FILES_PER_RUN)
        .flat_map(|files| {
            let paths = files.iter().map(|file| file.path.as_str());
            let args: Vec<&str> = RUSTFMT_ARGS.into_iter().chain(paths).collect();
            format_findings(tool::run(root, "rustfmt", &args, &[]))
        })
        .collect()
}

fn format_findings(run: Run) -> Vec<Diagnostic> {
    match run {
        Run::Done(output) if output.success => Vec::new(),
        Run::Done(output) => vec![
            error(format!(
                "rustfmt rejects an accept file:\n{}",
                tool::tail(&output.text)
            ))
            .with_fix(FORMAT_FIX),
        ],
        Run::Missing => vec![tool::missing(
            CODE,
            "rustfmt",
            "rustup component add rustfmt",
        )],
        Run::Failed(reason) => vec![error(format!("could not start rustfmt: {reason}"))],
    }
}

fn placeholder(tokens: &[Token]) -> Option<&'static str> {
    let is_attribute = starts(tokens, &["#", "["]) || starts(tokens, &["#", "!", "["]);
    if is_attribute
        && group(tokens, "[", "]")
            .is_some_and(|(attribute, _)| attribute.iter().any(|token| token.text == "ignore"))
    {
        return Some("#[ignore]");
    }
    if starts(tokens, &["todo", "!"]) {
        return Some("todo!");
    }
    if starts(tokens, &["unimplemented", "!"]) {
        return Some("unimplemented!");
    }
    let asserts = tokens
        .first()
        .is_some_and(|token| token.text.ends_with("assert"));
    let always = tokens
        .get(1..)
        .is_some_and(|rest| starts(rest, &["!", "(", "true"]));
    (asserts && always).then_some("assert!(true), which can't fail")
}

fn tests(tokens: &[Token]) -> Vec<Test> {
    (0..tokens.len())
        .filter_map(|index| tokens.get(index..))
        .filter_map(after_test_attribute)
        .filter_map(test_in)
        .collect()
}

fn after_test_attribute(tokens: &[Token]) -> Option<&[Token]> {
    TEST_ATTRIBUTES.iter().find_map(|attribute| {
        let rest = tokens.get(attribute.len()..)?;
        let closes = starts(rest, &["]"]) || starts(rest, &["("]);
        (starts(tokens, attribute) && closes).then_some(rest)
    })
}

fn test_in(tokens: &[Token]) -> Option<Test> {
    let keyword = tokens.iter().position(|token| token.text == "fn")?;
    let signature = tokens.get(keyword.checked_add(1)?..)?;
    let name = signature.first()?;
    let (_, after_arguments) = group(signature, "(", ")")?;
    let (body, _) = group(after_arguments, "{", "}")?;
    Some(Test {
        name: name.text.clone(),
        line: name.line,
        asserts: (0..body.len())
            .filter_map(|index| body.get(index..))
            .any(is_assertion),
    })
}

fn group<'a>(tokens: &'a [Token], open: &str, close: &str) -> Option<(&'a [Token], &'a [Token])> {
    let start = tokens.iter().position(|token| token.text == open)?;
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        if token.text == open {
            depth = depth.saturating_add(1);
        } else if token.text == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some((tokens.get(start..index)?, tokens.get(index..)?));
            }
        }
    }
    None
}

fn is_assertion(tokens: &[Token]) -> bool {
    let is_macro = tokens.first().is_some_and(|token| {
        token.text.starts_with("assert") || token.text.starts_with("prop_assert")
    }) && tokens.get(1).is_some_and(|token| token.text == "!");
    is_macro || starts(tokens, &[".", "pass", "("]) || starts(tokens, &[".", "compile_fail", "("])
}

fn starts(tokens: &[Token], pattern: &[&str]) -> bool {
    tokens.len() >= pattern.len()
        && tokens
            .iter()
            .zip(pattern)
            .all(|(token, want)| token.text == *want)
}

fn lex(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = source;
    let mut line = 1_usize;
    while let Some(first) = rest.chars().next() {
        let (token, tail) = step(rest, first);
        tokens.extend(token.map(|text| Token { text, line }));
        let consumed = rest.len().saturating_sub(tail.len());
        line = line.saturating_add(
            rest.get(..consumed)
                .map_or(0, |part| part.matches('\n').count()),
        );
        rest = tail;
    }
    tokens
}

fn step(rest: &str, first: char) -> (Option<String>, &str) {
    if first.is_whitespace() {
        return (None, rest.trim_start());
    }
    if rest.starts_with("//") {
        return (None, rest.trim_start_matches(|c| c != '\n'));
    }
    if rest.starts_with("/*") {
        return (None, after_block_comment(rest));
    }
    if is_word(first) {
        let tail = rest.trim_start_matches(is_word);
        let word = rest.strip_suffix(tail).unwrap_or(rest);
        return match after_literal(word, tail) {
            Some(tail) => (Some(String::new()), tail),
            None => (Some(word.to_owned()), tail),
        };
    }
    let mut chars = rest.chars();
    chars.next();
    let tail = chars.as_str();
    match first {
        '"' => (Some(String::new()), after_string(tail)),
        '\'' => match after_char(tail) {
            Some(tail) => (Some(String::new()), tail),
            None => (Some(first.to_string()), tail),
        },
        _ => (Some(first.to_string()), tail),
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn after_literal<'a>(prefix: &str, tail: &'a str) -> Option<&'a str> {
    match prefix {
        "b" | "c" if tail.starts_with('"') => tail.strip_prefix('"').map(after_string),
        "b" => tail.strip_prefix('\'').and_then(after_char),
        "r" | "br" | "cr" => {
            let quoted = tail.trim_start_matches('#');
            let hashes = tail.len().saturating_sub(quoted.len());
            let closing = format!("\"{}", "#".repeat(hashes));
            let body = quoted.strip_prefix('"')?;
            Some(body.split_once(&closing).map_or("", |(_, after)| after))
        }
        _ => None,
    }
}

fn after_string(body: &str) -> &str {
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => break,
            _ => {}
        }
    }
    chars.as_str()
}

fn after_char(body: &str) -> Option<&str> {
    let mut chars = body.chars();
    let first = chars.next()?;
    if first == '\\' {
        chars.next();
        return chars.as_str().split_once('\'').map(|(_, tail)| tail);
    }
    chars.as_str().strip_prefix('\'')
}

fn after_block_comment(comment: &str) -> &str {
    let mut rest = comment;
    let mut depth = 0_usize;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix("/*") {
            depth = depth.saturating_add(1);
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("*/") {
            depth = depth.saturating_sub(1);
            rest = tail;
            if depth == 0 {
                break;
            }
        } else {
            let mut chars = rest.chars();
            chars.next();
            rest = chars.as_str();
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ACCEPT, clean, messages};
    use super::{format_findings, is_one_test_module, problems, test_names};
    use crate::tool::{Output, Run};

    fn body(body: &str) -> Vec<(usize, String)> {
        problems(&format!(
            "#[test]\nfn an_agent_lists_the_tools() {{\n{body}\n}}\n"
        ))
    }

    fn found(line: usize, message: &str) -> Vec<(usize, String)> {
        vec![(line, message.to_owned())]
    }

    #[test]
    fn a_finding_names_the_file_and_the_line() {
        let mut files = clean();
        files.insert(
            "tasks/v0.1/accept/server-fn.rs".to_owned(),
            ACCEPT.replace("assert_eq!(tools()", "todo!();\n        assert_eq!(tools()"),
        );

        assert_eq!(
            messages(files),
            ["tasks/v0.1/accept/server-fn.rs: holds todo!"]
        );
    }

    #[test]
    fn a_file_is_one_test_module_and_nothing_else() {
        assert!(is_one_test_module(ACCEPT));
        for text in [
            "",
            "#[test]\nfn an_agent_lists_the_tools() {}\n",
            "mod tests {}\n",
            "#[cfg(test)]\nmod checks {}\n",
            "#[cfg(test)]\nmod tests {}\nfn helper() {}\n",
            "use std::fs;\n#[cfg(test)]\nmod tests {}\n",
        ] {
            assert!(!is_one_test_module(text), "{text}");
        }

        let mut files = clean();
        files.insert(
            "tasks/v0.1/accept/server-fn.rs".to_owned(),
            "#[test]\nfn a_call_returns_its_answer() {\n    assert_eq!(call(), 3);\n}\n".to_owned(),
        );
        assert_eq!(
            messages(files),
            [
                "tasks/v0.1/accept/server-fn.rs: is not one `#[cfg(test)] mod tests`, which Clippy asks of integration tests"
            ]
        );
    }

    #[test]
    fn a_file_without_a_test_is_empty() {
        assert_eq!(problems("fn helper() {}\n"), found(1, "has no test"));
        assert_eq!(
            problems("const TEXT: &str = \"#[test] fn a_b_c_d() { assert!(x) }\";\n"),
            found(1, "has no test")
        );
    }

    #[test]
    fn each_test_attribute_counts_with_and_without_arguments() {
        for attribute in [
            "#[test]",
            "#[vivuko::test]",
            "#[vivuko::test(db = \"postgres\")]",
            "#[tokio::test]",
            "#[tokio::test(flavor = \"multi_thread\")]",
        ] {
            let text = format!(
                "{attribute}\n#[should_panic(expected = \"fn\")]\npub async fn an_agent_lists_the_tools() {{ assert!(ok()); }}"
            );
            assert_eq!(test_names(&text), ["an_agent_lists_the_tools"], "{text}");
            assert_eq!(problems(&text), []);
        }
        assert_eq!(
            test_names("#[test_case]\nfn a_b_c_d() {}"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_test_name_is_a_sentence() {
        assert_eq!(
            problems("#[test]\nfn lists_the_tools() { assert!(ok()); }"),
            found(
                2,
                "test `lists_the_tools` is not a sentence of four words or more"
            )
        );
    }

    #[test]
    fn every_test_holds_its_own_assertion() {
        let silent = "test `an_agent_lists_the_tools` asserts nothing";

        assert_eq!(body("call();"), found(2, silent));
        assert_eq!(body("log(\"assert!(x)\");"), found(2, silent));
        assert_eq!(body("/* assert!(x) */ call();"), found(2, silent));
        assert_eq!(
            problems(
                "#[test]\nfn an_agent_lists_the_tools() { call(); }\n#[test]\nfn an_agent_calls_a_tool() { assert!(ok()); }"
            ),
            found(2, silent)
        );
        for assertion in [
            "assert!(ok());",
            "assert_eq!(a, b);",
            "prop_assert_ne!(a, b);",
            "trybuild::TestCases::new().pass(\"a.rs\");",
            "trybuild::TestCases::new().compile_fail(\"a.rs\");",
        ] {
            assert_eq!(body(assertion), [], "{assertion}");
        }
    }

    #[test]
    fn placeholders_are_rejected() {
        for (text, message) in [
            ("assert!(ok()); todo!()", "holds todo!"),
            ("assert!(ok()); unimplemented!()", "holds unimplemented!"),
            (
                "assert!(\n        true, \"later\");",
                "holds assert!(true), which can't fail",
            ),
        ] {
            assert_eq!(body(text), found(3, message));
        }
        assert_eq!(body("assert!(true_count() == 2);"), []);
        assert_eq!(
            problems(
                "#[test]\n#[ignore = \"slow\"]\nfn an_agent_lists_the_tools() { assert!(ok()); }"
            ),
            found(2, "holds #[ignore]")
        );
        assert_eq!(
            problems(
                "#[test]\n#[cfg_attr(test, ignore)]\nfn an_agent_lists_the_tools() { assert!(ok()); }"
            ),
            found(2, "holds #[ignore]")
        );
    }

    #[test]
    fn quotes_braces_and_lifetimes_do_not_end_a_test_early() {
        for text in [
            "let a = '}'; assert!(ok());",
            "let a = '\\''; let b = b'}'; assert!(ok());",
            "let a = \"\\\"}\"; assert!(ok());",
            "let a = r#\"\"}\"#; assert!(ok());",
            "let a: &'static str = r\"\\\"; assert!(ok());",
            "let r#fn = 1; assert!(ok());",
            "/* } /* } */ } */ assert!(ok());",
        ] {
            assert_eq!(body(text), [], "{text}");
        }
    }

    #[test]
    fn property_tests_inside_a_macro_are_found() {
        let text = "proptest! {\n    #[test]\n    fn a_page_is_never_negative(n in (0..9)) {\n        prop_assert!(n >= 0);\n    }\n}\n";

        assert_eq!(test_names(text), ["a_page_is_never_negative"]);
        assert_eq!(problems(text), []);
    }

    #[test]
    fn a_rustfmt_failure_is_a_finding_and_a_clean_run_is_not() {
        let done = |success, text: &str| {
            Run::Done(Output {
                success,
                stdout: String::new(),
                text: text.to_owned(),
            })
        };
        let messages = |run| {
            format_findings(run)
                .into_iter()
                .map(|diagnostic| diagnostic.message)
                .collect::<Vec<_>>()
        };

        assert_eq!(messages(done(true, "")), Vec::<String>::new());
        assert_eq!(
            messages(done(false, "Diff in a.rs:1:\n")),
            ["rustfmt rejects an accept file:\nDiff in a.rs:1:"]
        );
        assert_eq!(messages(Run::Missing), ["rustfmt is not installed"]);
        assert_eq!(
            messages(Run::Failed("denied".to_owned())),
            ["could not start rustfmt: denied"]
        );
    }
}
