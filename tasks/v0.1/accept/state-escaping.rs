#[cfg(test)]
mod tests {
    use proptest::prelude::{any, prop_assert, prop_assert_eq, proptest};
    use serde_json::{Value, json};
    use vivuko_macros::view;
    use vivuko_render::{PageState, sanitize};
    use vivuko_testing::compile;

    const FORBIDDEN: [char; 5] = ['<', '>', '&', '\u{2028}', '\u{2029}'];

    fn inside(script: &str) -> &str {
        script
            .strip_prefix(r#"<script type="vivuko/state;v=1">"#)
            .and_then(|rest| rest.strip_suffix("</script>"))
            .unwrap()
    }

    #[test]
    fn a_closing_script_tag_in_a_value_stays_inside_the_state() -> vivuko::Result<()> {
        let state = PageState::new().signal("title", "</script><!--&\u{2028}\u{2029}")?;
        assert_eq!(
            inside(&state.to_script()),
            r#"{"ext":{},"signals":{"title":"\u003c/script\u003e\u003c!--\u0026\u2028\u2029"}}"#
        );
        Ok(())
    }

    #[test]
    fn raw_html_keeps_its_formatting_and_loses_everything_that_runs() {
        for (dirty, clean) in [
            (
                "<p>Hi <b>you</b></p><script>alert(1)</script>",
                "<p>Hi <b>you</b></p>",
            ),
            (
                r#"<img src="/a.png" onerror="alert(1)">"#,
                r#"<img src="/a.png">"#,
            ),
            ("<b onclick=alert(1)>x</b>", "<b>x</b>"),
            ("<iframe src=\"https://evil.test\"></iframe>y", "y"),
            ("a < b", "a &lt; b"),
        ] {
            assert_eq!(sanitize(dirty).as_str(), clean, "{dirty}");
        }
        let link = sanitize(r#"<a href="javascript:alert(1)">x</a>"#);
        assert!(!link.as_str().contains("javascript"), "{}", link.as_str());
    }

    #[test]
    fn only_sanitized_html_is_shown_as_html() {
        let text = "<b>bold</b><script>alert(1)</script>";
        let page = view! { <p>{text}</p><div>{sanitize(text)}</div> };
        assert_eq!(
            page.to_html(),
            concat!(
                "<p>&lt;b&gt;bold&lt;/b&gt;&lt;script&gt;alert(1)&lt;/script&gt;</p>",
                "<div><b>bold</b></div>",
            )
        );
    }

    #[test]
    fn text_can_not_be_called_trusted_html_by_hand() -> vivuko::Result<()> {
        let source = "use vivuko_render::{TrustedHtml, sanitize};

pub fn trust(text: String) -> TrustedHtml {
    sanitize(&text)
}
";
        let complete = compile(source)?;
        assert!(complete.passes(), "{}", complete.message());

        for (by_hand, code) in [
            ("TrustedHtml(text)", "E0423"),
            ("text.into()", "E0277"),
            ("text.parse().unwrap()", "E0277"),
            ("text", "E0308"),
        ] {
            let refused = compile(&source.replace("sanitize(&text)", by_hand))?;
            assert!(!refused.passes(), "{by_hand} compiled");
            assert_eq!(refused.code(), Some(code), "{by_hand}");
            assert_eq!(refused.line(), Some(4), "{by_hand}");
        }
        Ok(())
    }

    proptest! {
        #[test]
        fn no_text_in_the_state_can_end_its_tag_and_all_of_it_comes_back(
            text in any::<String>(),
            tricky in "(</script>|<!--|<script|&|\u{2028}|\u{2029}|\"|\\\\){1,8}",
        ) {
            let nested = json!({ text.clone(): tricky.clone(), "list": [text.clone()] });
            let script = PageState::new()
                .signal("title", format!("{text}{tricky}"))
                .and_then(|state| state.extension("motion", nested.clone()))
                .unwrap()
                .to_script();
            let inside = inside(&script);
            prop_assert!(!inside.contains(FORBIDDEN), "{inside}");
            let read: Value = serde_json::from_str(inside).unwrap();
            prop_assert_eq!(&read["signals"]["title"], &json!(format!("{text}{tricky}")));
            prop_assert_eq!(&read["ext"]["motion"], &nested);
        }
    }
}
