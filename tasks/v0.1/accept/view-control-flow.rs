#[cfg(test)]
mod tests {
    use vivuko_macros::view;
    use vivuko_render::View;
    use vivuko_testing::compile;

    const SOURCE: &str = r#"use vivuko_macros::view;
use vivuko_render::View;

pub enum Status {
    Draft,
    Live(u32),
}

pub fn page(titles: &[String], status: Status, likes: u32) -> View {
    view! {
        <ul>
            @for title in titles {
                <li>{title}</li>
            }
        </ul>
        @if likes > 2 {
            <b>"many"</b>
        }
        @match status {
            Status::Draft => { "draft" }
            Status::Live(days) => { {days} }
        }
    }
}
"#;

    enum Status {
        Draft,
        Live(u32),
        Gone { reason: String },
    }

    fn amount(likes: u32) -> View {
        view! { @if likes > 2 { <b>"many"</b> } else if likes == 2 { "two" } else { "few" } }
    }

    fn summary(text: Option<&str>) -> View {
        view! { @if let Some(text) = text { <p>{text}</p> } }
    }

    fn list(titles: &[&str]) -> View {
        view! {
            <ol>
                @for (index, title) in titles.iter().enumerate() {
                    <li>{index + 1} ": " {title}</li>
                }
            </ol>
        }
    }

    fn status(status: Status) -> View {
        view! {
            @match status {
                Status::Draft => { "draft" }
                Status::Live(days) if days > 9 => { <b>"old"</b> }
                Status::Live(days) => { {days} " days" }
                Status::Gone { reason } => { <i>{reason}</i> }
            }
        }
    }

    #[test]
    fn a_condition_shows_the_first_branch_that_is_true() {
        let shown = [0, 1, 2, 3].map(|likes| amount(likes).to_html());
        assert_eq!(shown, ["few", "few", "two", "<b>many</b>"]);

        assert_eq!(summary(Some("a < b")).to_html(), "<p>a &lt; b</p>");
        assert_eq!(summary(None).to_html(), "");
    }

    #[test]
    fn a_loop_shows_every_item_once_and_in_order() {
        assert_eq!(
            list(&["Zebra", "<b>", "Zebra"]).to_html(),
            "<ol><li>1: Zebra</li><li>2: &lt;b&gt;</li><li>3: Zebra</li></ol>"
        );
        assert_eq!(list(&[]).to_html(), "<ol></ol>");
    }

    #[test]
    fn a_match_takes_guards_and_the_values_inside_a_variant() {
        let gone = Status::Gone {
            reason: "sold & sent".to_owned(),
        };
        assert_eq!(status(Status::Draft).to_html(), "draft");
        assert_eq!(status(Status::Live(9)).to_html(), "9 days");
        assert_eq!(status(Status::Live(10)).to_html(), "<b>old</b>");
        assert_eq!(status(gone).to_html(), "<i>sold &amp; sent</i>");
    }

    #[test]
    fn a_mistake_in_the_rust_part_gets_the_error_of_rust_on_its_line() -> vivuko::Result<()> {
        let complete = compile(SOURCE)?;
        assert!(complete.passes(), "{}", complete.message());

        for (right, wrong, code, line) in [
            ("<li>{title}</li>", "<li>{other}</li>", "E0425", 13),
            ("in titles", "in likes", "E0277", 12),
            ("@if likes > 2", "@if likes", "E0308", 16),
            (
                "            Status::Draft => { \"draft\" }\n",
                "",
                "E0004",
                19,
            ),
            ("Status::Live(days)", "Status::Life(days)", "E0599", 21),
        ] {
            let refused = compile(&SOURCE.replace(right, wrong))?;
            assert!(!refused.passes(), "{wrong}");
            assert_eq!(refused.code(), Some(code), "{wrong}");
            assert_eq!(refused.line(), Some(line), "{wrong}");
        }
        Ok(())
    }

    #[test]
    fn an_unknown_or_broken_at_word_is_an_error_on_its_line() -> vivuko::Result<()> {
        for (right, wrong, line) in [
            ("@if likes > 2", "@while likes > 2", 16),
            ("@if likes > 2", "@If likes > 2", 16),
            ("@if likes > 2", "@unless likes > 2", 16),
            ("@for title in titles", "@for title of titles", 12),
            (
                "Status::Draft => { \"draft\" }",
                "Status::Draft => \"draft\"",
                20,
            ),
        ] {
            let refused = compile(&SOURCE.replace(right, wrong))?;
            assert!(!refused.passes(), "{wrong}");
            assert_eq!(refused.code(), Some("S0203"), "{wrong}");
            assert_eq!(refused.line(), Some(line), "{wrong}");
        }
        Ok(())
    }
}
