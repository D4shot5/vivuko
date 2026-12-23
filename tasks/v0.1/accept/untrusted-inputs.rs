#[cfg(test)]
mod tests {
    use serde_json::json;
    use vivuko::types::{HttpsUrl, LocalPath, SqlName, Untrusted};
    use vivuko_testing::compile;

    fn function_with(line: &str) -> String {
        format!(
            "use vivuko::prelude::*;\nuse vivuko::types::{{HttpsUrl, LocalPath, SqlName, Untrusted}};\n\npub fn run(text: Untrusted<String>) -> Result<()> {{\n    {line}\n    Ok(())\n}}\n"
        )
    }

    fn tool_with(argument: &str) -> String {
        format!(
            "use vivuko::prelude::*;\nuse vivuko::types::Untrusted;\n\n/// Rename a post.\n#[server]\n#[tool(scope = \"posts:write\")]\nasync fn rename(id: u32, title: {argument}, _user: Auth) -> Result<u32> {{\n    let _ = title;\n    Ok(id)\n}}\n"
        )
    }

    fn refusal(line: &str) -> vivuko::Result<(Option<String>, Option<u32>)> {
        let compiled = compile(&function_with(line))?;
        Ok((compiled.code().map(str::to_owned), compiled.line()))
    }

    #[test]
    fn text_from_an_agent_cannot_be_a_redirect_target() -> vivuko::Result<()> {
        assert_eq!(
            refusal("let _ = vivuko::redirect(text);")?,
            (Some("S0311".to_owned()), Some(5))
        );
        assert_eq!(
            refusal("let _ = vivuko::redirect(text.parse::<LocalPath>()?);")?,
            (None, None)
        );
        Ok(())
    }

    #[test]
    fn text_from_an_agent_cannot_be_an_outgoing_url() -> vivuko::Result<()> {
        assert_eq!(
            refusal("let _ = vivuko::client::get(text);")?,
            (Some("S0311".to_owned()), Some(5))
        );
        assert_eq!(
            refusal("let _ = vivuko::client::get(text.parse::<HttpsUrl>()?);")?,
            (None, None)
        );
        Ok(())
    }

    #[test]
    fn text_from_an_agent_cannot_name_a_table_or_column() -> vivuko::Result<()> {
        assert_eq!(
            refusal("let _ = vivuko::db::identifier(text);")?,
            (Some("S0311".to_owned()), Some(5))
        );
        assert_eq!(
            refusal("let _ = vivuko::db::identifier(text.parse::<SqlName>()?);")?,
            (None, None)
        );
        Ok(())
    }

    #[test]
    fn text_from_an_agent_does_not_become_plain_text_without_parse() -> vivuko::Result<()> {
        for line in [
            "let _ = text.to_string();",
            "let _ = format!(\"{text}\");",
            "let _ = text.0;",
            "let _: String = text.into();",
            "let _: &str = text.as_ref();",
        ] {
            assert!(!compile(&function_with(line))?.passes(), "{line}");
        }
        Ok(())
    }

    #[test]
    fn a_debug_print_does_not_show_the_text_of_an_agent() {
        let text: Untrusted<String> = serde_json::from_value(json!("drop table posts")).unwrap();
        assert_eq!(format!("{text:?}"), "Untrusted(..)");
        assert_eq!(format!("{text:#?}"), "Untrusted(..)");
    }

    #[test]
    fn a_tool_cannot_take_plain_text_from_an_agent() -> vivuko::Result<()> {
        let refused = compile(&tool_with("String"))?;
        assert_eq!(refused.code(), Some("S0311"));
        assert_eq!(refused.line(), Some(7));

        let allowed = compile(&tool_with("Untrusted<String>"))?;
        assert!(allowed.passes(), "{}", allowed.message());
        Ok(())
    }

    #[test]
    fn hostile_text_does_not_parse() {
        for text in [
            "",
            "https://evil.example",
            "//evil.example",
            "/\\evil.example",
            "javascript:alert(1)",
            "/posts\r\nset-cookie: a=b",
        ] {
            assert!(text.parse::<LocalPath>().is_err(), "{text:?}");
        }
        for text in [
            "",
            "http://example.com/a",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "/posts",
        ] {
            assert!(text.parse::<HttpsUrl>().is_err(), "{text:?}");
        }
        for text in ["", "id; drop table posts", "title\"", "a b", "1st"] {
            assert!(text.parse::<SqlName>().is_err(), "{text:?}");
        }

        assert_eq!(
            "/posts?page=2".parse::<LocalPath>().unwrap().as_str(),
            "/posts?page=2"
        );
        assert_eq!(
            "created_at".parse::<SqlName>().unwrap().as_str(),
            "created_at"
        );
        assert_eq!(
            "https://example.com/a"
                .parse::<HttpsUrl>()
                .unwrap()
                .as_str(),
            "https://example.com/a"
        );
    }
}
