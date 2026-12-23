#[cfg(test)]
mod tests {
    use std::io::Write;

    use tempfile::{Builder, TempDir};
    use vivuko_router::{RouteTree, generate};
    use vivuko_testing::{compile, run};

    const BY_ID: &str = "#[loader]
async fn load(id: u64) -> vivuko::Result<u64> {
    Ok(id)
}
";

    const BLOG: [(&str, &str); 6] = [
        ("__root.rs", ""),
        ("index.rs", ""),
        ("posts/_layout.rs", ""),
        ("posts/index.rs", ""),
        ("posts/{id}.rs", BY_ID),
        ("posts/{id}/edit.rs", BY_ID),
    ];

    fn printed(files: &[(&str, &str)], links: &[&str]) -> vivuko::Result<Vec<String>> {
        let tree = RouteTree::from_files(files).unwrap();
        let generated = generate(&tree).unwrap();
        let prints: String = links
            .iter()
            .map(|link| format!("    println!(\"{{}}\", {link});\n"))
            .collect();
        let program = format!("fn main() {{\n{prints}}}\n\n{}", generated.links());
        Ok(run(&program)?.lines().map(ToOwned::to_owned).collect())
    }

    #[test]
    fn a_typed_route_builds_its_url() -> vivuko::Result<()> {
        let urls = printed(
            &BLOG,
            &[
                "routes::index()",
                "routes::posts::index()",
                "routes::posts::by_id(42_u64)",
                "routes::posts::by_id::edit(42_u64)",
            ],
        )?;
        assert_eq!(urls, ["/", "/posts", "/posts/42", "/posts/42/edit"]);
        Ok(())
    }

    #[test]
    fn text_in_a_param_can_not_change_the_rest_of_the_url() -> vivuko::Result<()> {
        let urls = printed(
            &[("tags/{name}.rs", ""), ("docs/{rest...}.rs", "")],
            &[
                r#"routes::tags::by_name("a/b?c=d#e")"#,
                r#"routes::tags::by_name("50% \u{e9}t\u{e9}")"#,
                r#"routes::docs::by_rest("guide/first page?")"#,
            ],
        )?;
        assert_eq!(
            urls,
            [
                "/tags/a%2Fb%3Fc%3Dd%23e",
                "/tags/50%25%20%C3%A9t%C3%A9",
                "/docs/guide/first%20page%3F",
            ]
        );
        Ok(())
    }

    #[test]
    fn each_route_file_becomes_a_module_of_the_app() -> vivuko::Result<()> {
        let app = TempDir::new().unwrap();
        let folder = app.path().join("src/routes/posts");
        std::fs::create_dir_all(&folder).unwrap();
        let _files = ["{id}", "new"].map(|name| {
            let mut file = Builder::new()
                .prefix(name)
                .suffix(".rs")
                .rand_bytes(0)
                .tempfile_in(&folder)
                .unwrap();
            writeln!(file, "pub const NAME: &str = \"the file {name}\";").unwrap();
            file
        });

        let tree = RouteTree::scan(app.path()).unwrap();
        let generated = generate(&tree).unwrap();
        let program = format!(
            "{}\nfn main() {{\n    println!(\"{{}}, {{}}\", posts_by_id::NAME, posts_new::NAME);\n}}\n",
            generated.modules()
        );
        assert_eq!(run(&program)?, "the file {id}, the file new\n");
        Ok(())
    }

    #[test]
    fn no_generated_name_holds_a_double_underscore() -> vivuko::Result<()> {
        let tree = RouteTree::from_files(&BLOG).unwrap();
        assert_eq!(
            generate(&tree).unwrap().module_names(),
            [
                "root",
                "index",
                "posts_layout",
                "posts_index",
                "posts_by_id",
                "posts_by_id_edit"
            ]
        );

        let odd = [
            ("sign-in.rs", ""),
            ("match.rs", ""),
            ("user_/{_id}.rs", ""),
            ("a--b.rs", ""),
        ];
        let generated = generate(&RouteTree::from_files(&odd).unwrap()).unwrap();
        assert_eq!(generated.module_names().len(), odd.len());
        for name in generated.module_names() {
            assert!(!name.contains("__"), "{name}");
        }
        let strict = format!("#![deny(nonstandard_style)]\n{}", generated.links());
        let compiled = compile(&strict)?;
        assert!(compiled.passes(), "{}", compiled.message());
        Ok(())
    }

    #[test]
    fn two_files_with_the_same_generated_name_are_refused_and_both_are_named() {
        for (first, second) in [
            ("posts/by_id.rs", "posts/{id}.rs"),
            ("sign-in.rs", "sign_in.rs"),
            ("posts_new.rs", "posts/new.rs"),
        ] {
            let tree = RouteTree::from_files(&[(first, ""), (second, "")]).unwrap();
            let report = generate(&tree).unwrap_err();
            assert_eq!(report.diagnostics.len(), 1, "{first}");
            let found = &report.diagnostics[0];
            assert_eq!(found.code, "S0103", "{first}");
            for file in [first, second] {
                assert!(found.message.contains(file), "{}", found.message);
            }
            assert!(found.fix.is_some(), "{first}");
        }
    }

    #[test]
    fn the_same_files_in_another_order_generate_the_same_code() {
        let mut files = BLOG;
        let first = generate(&RouteTree::from_files(&files).unwrap()).unwrap();
        files.reverse();
        let second = generate(&RouteTree::from_files(&files).unwrap()).unwrap();
        assert_eq!(first.modules(), second.modules());
        assert_eq!(first.links(), second.links());
    }
}
