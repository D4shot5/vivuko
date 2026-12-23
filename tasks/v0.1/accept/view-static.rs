#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use proptest::prelude::{any, prop_assert_eq, proptest};
    use toml::Table;
    use vivuko_macros::view;
    use vivuko_testing::compile;

    const SOURCE: &str = r#"use vivuko_macros::view;
use vivuko_render::View;

pub fn page(title: &str) -> View {
    view! {
        <main>
            <h1>{title}</h1>
            <p>"Hello"</p>
        </main>
    }
}
"#;

    struct Post {
        title: String,
        url: String,
        likes: u32,
    }

    fn unescape(text: &str) -> String {
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
    }

    #[test]
    fn markup_becomes_exactly_the_html_it_looks_like() {
        let post = Post {
            title: "First".to_owned(),
            url: "/posts/7".to_owned(),
            likes: 3,
        };
        let page = view! {
            <article class="post wide" data-likes=post.likes>
                <a href=&post.url>{&post.title}</a>
                <br>
                <button disabled=true hidden={post.likes > 5}>"Like " {post.likes + 1}</button>
            </article>
        };
        let expected = concat!(
            r#"<article class="post wide" data-likes="3">"#,
            r#"<a href="/posts/7">First</a><br>"#,
            "<button disabled>Like 4</button></article>",
        );
        assert_eq!(page.to_html(), expected);
    }

    #[test]
    fn a_value_can_not_leave_its_text_or_its_attribute() {
        let title = r#""><script>alert('1')</script>&amp;"#;
        let page = view! { <p title=title>{title}</p> };
        let html = page.to_html();

        let inner = html
            .strip_prefix("<p title=\"")
            .and_then(|rest| rest.strip_suffix("</p>"))
            .unwrap();
        let (attribute, text) = inner.split_once("\">").unwrap();
        for part in [attribute, text] {
            assert!(!part.contains(['<', '>', '"']), "{html}");
            assert_eq!(unescape(part), title);
        }
    }

    #[test]
    fn the_macro_crate_needs_only_four_crates_from_outside() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vivuko-macros/Cargo.toml");
        let manifest: Table = std::fs::read_to_string(path).unwrap().parse().unwrap();

        let needed: BTreeSet<&str> = manifest["dependencies"]
            .as_table()
            .unwrap()
            .keys()
            .map(String::as_str)
            .filter(|name| *name != "vivuko-diag")
            .collect();

        assert_eq!(
            needed,
            BTreeSet::from(["proc-macro2", "quote", "rstml", "syn"])
        );
        for hidden in ["build-dependencies", "target"] {
            assert!(!manifest.contains_key(hidden), "{hidden}");
        }
    }

    #[test]
    fn a_tag_that_is_not_closed_is_reported_on_its_own_line() -> vivuko::Result<()> {
        let complete = compile(SOURCE)?;
        assert!(complete.passes(), "{}", complete.message());

        for (right, wrong, tag, line) in [
            ("</h1>", "</h2>", "h2", 7),
            ("\"Hello\"</p>", "\"Hello\"", "p", 8),
            ("        </main>\n", "", "main", 6),
            ("<h1>", "", "h1", 7),
        ] {
            let refused = compile(&SOURCE.replace(right, wrong))?;
            assert!(!refused.passes(), "{tag}");
            assert_eq!(refused.code(), Some("S0201"), "{tag}");
            assert_eq!(refused.line(), Some(line), "{tag}");
            assert!(refused.message().contains(tag), "{}", refused.message());
        }
        Ok(())
    }

    #[test]
    fn text_without_quotes_is_an_error_on_its_line() -> vivuko::Result<()> {
        for text in ["Hello", "Hello world", "if", "42"] {
            let refused = compile(&SOURCE.replace("\"Hello\"", text))?;
            assert!(!refused.passes(), "{text}");
            assert_eq!(refused.code(), Some("S0202"), "{text}");
            assert_eq!(refused.line(), Some(8), "{text}");
        }
        Ok(())
    }

    #[test]
    fn a_page_with_two_thousand_tags_compiles_and_a_typo_in_it_is_found() -> vivuko::Result<()> {
        let rows = "            <p>{title}</p>\n".repeat(2000);
        let long = SOURCE.replace("            <p>\"Hello\"</p>\n", &rows);
        let complete = compile(&long)?;
        assert!(complete.passes(), "{}", complete.message());

        let typo = long.replace(
            "        </main>",
            "            <p>{other}</p>\n        </main>",
        );
        let refused = compile(&typo)?;
        assert!(!refused.passes());
        assert_eq!(refused.code(), Some("E0425"));
        assert_eq!(refused.line(), Some(2008));
        Ok(())
    }

    proptest! {
        #[test]
        fn any_text_at_all_comes_back_as_the_same_text(text in any::<String>()) {
            let html = view! { <p>{&text}</p> }.to_html();
            let inner = html
                .strip_prefix("<p>")
                .and_then(|rest| rest.strip_suffix("</p>"))
                .unwrap();
            prop_assert_eq!(inner.matches(['<', '>']).count(), 0);
            prop_assert_eq!(unescape(inner), text);
        }
    }
}
