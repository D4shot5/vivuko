#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde::{Deserialize, Serialize};
    use vivuko_router::{RouteTree, Search, generate};
    use vivuko_testing::{compile, run};

    const TYPES: &str = r#"
pub struct PostId(pub u64);

impl std::fmt::Display for PostId {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}", self.0)
    }
}

pub struct UserId(pub u64);

#[derive(vivuko::Search, vivuko::serde::Serialize, vivuko::serde::Deserialize)]
#[serde(crate = "vivuko::serde")]
pub struct PostSearch {
    pub tab: Option<String>,
    pub page: Option<u32>,
}

#[derive(vivuko::Search, vivuko::serde::Serialize, vivuko::serde::Deserialize)]
#[serde(crate = "vivuko::serde")]
pub struct TagSearch {
    pub tag: Option<String>,
}
"#;

    const INDEX: &str = "#[page(search = PostSearch)]
fn page() -> View {
    view! { <h1>\"Posts\"</h1> }
}
";

    const BY_ID: &str = "#[loader]
async fn load(id: PostId) -> Result<Post> {
    find(id).await
}
";

    #[derive(Debug, Clone, PartialEq, Eq, Search, Serialize, Deserialize)]
    struct Filter {
        text: Option<String>,
        page: Option<u32>,
        drafts: bool,
    }

    fn program(statement: &str) -> String {
        let files = [("posts/index.rs", INDEX), ("posts/{id}.rs", BY_ID)];
        let tree = RouteTree::from_files(&files).unwrap();
        let links = generate(&tree).unwrap().links().to_owned();
        format!("fn main() {{\n    {statement}\n}}\n{TYPES}\n{links}")
    }

    fn refusal(right: &str, wrong: &str) -> vivuko::Result<(Option<String>, Option<u32>)> {
        let compiled = compile(&program(right))?;
        assert!(compiled.passes(), "{right}: {}", compiled.message());

        let refused = compile(&program(wrong))?;
        assert!(!refused.passes(), "{wrong} compiled");
        Ok((refused.code().map(ToOwned::to_owned), refused.line()))
    }

    fn on_line_2(code: &str) -> (Option<String>, Option<u32>) {
        (Some(code.to_owned()), Some(2))
    }

    #[test]
    fn a_link_to_a_route_that_does_not_exist_does_not_compile() -> vivuko::Result<()> {
        let right = "drop(routes::posts::index());";
        for (wrong, code) in [
            ("drop(routes::posts::archive());", "E0425"),
            ("drop(routes::users::index());", "E0433"),
        ] {
            assert_eq!(refusal(right, wrong)?, on_line_2(code), "{wrong}");
        }
        Ok(())
    }

    #[test]
    fn a_link_with_a_param_of_the_wrong_type_does_not_compile() -> vivuko::Result<()> {
        let right = "drop(routes::posts::by_id(PostId(7)));";
        for wrong in [
            "drop(routes::posts::by_id(UserId(7)));",
            "drop(routes::posts::by_id(\"7\"));",
        ] {
            assert_eq!(refusal(right, wrong)?, on_line_2("S0107"), "{wrong}");
        }
        Ok(())
    }

    #[test]
    fn a_search_param_that_the_route_does_not_declare_does_not_compile() -> vivuko::Result<()> {
        let right = "drop(routes::posts::index().search(PostSearch { tab: None, page: None }));";
        for (wrong, code) in [
            (
                "drop(routes::posts::index().search(TagSearch { tag: None }));",
                "S0108",
            ),
            (
                "drop(routes::posts::by_id(PostId(7)).search(TagSearch { tag: None }));",
                "S0108",
            ),
            (
                "drop(routes::posts::index().search(PostSearch { tab: None, page: None, tag: None }));",
                "E0560",
            ),
        ] {
            assert_eq!(refusal(right, wrong)?, on_line_2(code), "{wrong}");
        }
        Ok(())
    }

    #[test]
    fn one_param_with_two_types_along_a_route_is_refused_where_it_differs() {
        let layout =
            "#[loader]\nasync fn load(id: Uuid) -> Result<Site> {\n    site(id).await\n}\n";
        let page = "use vivuko::prelude::*;\n\n#[loader]\nasync fn load(id: String) -> Result<Post> {\n    find(id).await\n}\n";
        let same = page.replace("id: String", "id: Uuid");
        let tree = |page: &str| {
            RouteTree::from_files(&[
                ("posts/{id}/_layout.rs", layout),
                ("posts/{id}/edit.rs", page),
            ])
            .unwrap()
        };
        assert!(generate(&tree(&same)).is_ok());

        let report = generate(&tree(page)).unwrap_err();
        assert_eq!(report.diagnostics.len(), 1);
        let found = &report.diagnostics[0];
        assert_eq!(found.code, "S0107");
        let location = found.location.as_ref().unwrap();
        assert_eq!(
            (location.file.as_str(), location.line),
            ("src/routes/posts/{id}/edit.rs", 4)
        );
        assert_eq!(found.evidence["expected"], "Uuid");
        assert_eq!(found.evidence["found"], "String");
    }

    #[test]
    fn a_link_carries_its_search_params_and_leaves_out_empty_ones() -> vivuko::Result<()> {
        let statement = r#"let tab = Some("a&b=c".to_owned());
    println!("{}", routes::posts::index().search(PostSearch { tab, page: Some(2) }));
    println!("{}", routes::posts::index().search(PostSearch { tab: None, page: None }));"#;
        assert_eq!(
            run(&program(statement))?,
            "/posts?tab=a%26b%3Dc&page=2\n/posts\n"
        );
        Ok(())
    }

    proptest! {
        #[test]
        fn any_search_survives_the_way_into_a_url_and_back(
            text in proptest::option::of(".{1,40}"),
            page in proptest::option::of(any::<u32>()),
            drafts in any::<bool>(),
        ) {
            let filter = Filter { text, page, drafts };
            let query = filter.to_query();
            prop_assert!(query.is_ascii() && !query.contains([' ', '#', '?']), "{query}");
            prop_assert_eq!(Filter::from_query(&query).unwrap(), filter);
        }
    }
}
