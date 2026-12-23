#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;

    use tempfile::{Builder, NamedTempFile, TempDir};
    use vivuko_diag::Report;
    use vivuko_router::{Route, RouteKind, RouteTree};

    const FILES: [&str; 9] = [
        "posts/{id}/comments/{comment_id}.rs",
        "docs/{rest...}.rs",
        "posts/{id}.rs",
        "index.rs",
        "posts/_layout.rs",
        "docs/intro.rs",
        "posts/new.rs",
        "__root.rs",
        "posts/index.rs",
    ];

    fn tree(files: &[&str]) -> Result<RouteTree, Report> {
        let files: Vec<(&str, &str)> = files.iter().map(|file| (*file, "")).collect();
        RouteTree::from_files(&files)
    }

    fn summary(route: &Route) -> (&str, &str, RouteKind) {
        (route.id(), route.path(), route.kind())
    }

    fn place(app: &Path, file: &str) -> NamedTempFile {
        let path = app.join(file);
        let folder = path.parent().unwrap();
        std::fs::create_dir_all(folder).unwrap();
        let mut placed = Builder::new()
            .prefix(path.file_name().unwrap())
            .rand_bytes(0)
            .tempfile_in(folder)
            .unwrap();
        placed.write_all(b"pub struct Page;\n").unwrap();
        placed
    }

    #[test]
    fn the_files_become_one_tree_whose_order_does_not_depend_on_the_disk() {
        let expected = [
            ("__root", "/", RouteKind::Layout),
            ("index", "/", RouteKind::Page),
            ("docs/intro", "/docs/intro", RouteKind::Page),
            ("docs/{rest...}", "/docs/{rest...}", RouteKind::Page),
            ("posts/_layout", "/posts", RouteKind::Layout),
            ("posts/index", "/posts", RouteKind::Page),
            ("posts/new", "/posts/new", RouteKind::Page),
            ("posts/{id}", "/posts/{id}", RouteKind::Page),
            (
                "posts/{id}/comments/{comment_id}",
                "/posts/{id}/comments/{comment_id}",
                RouteKind::Page,
            ),
        ];
        let mut files = FILES;
        for _ in 0..files.len() {
            files.rotate_left(1);
            let tree = tree(&files).unwrap();
            let found: Vec<_> = tree.routes().iter().map(summary).collect();
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn a_route_lists_its_params_in_the_order_of_the_url() {
        let tree = tree(&FILES).unwrap();
        let params = |id: &str| -> Vec<(String, bool)> {
            let route = tree.routes().iter().find(|route| route.id() == id);
            route
                .unwrap()
                .params()
                .iter()
                .map(|param| (param.name().to_owned(), param.is_rest()))
                .collect()
        };
        assert_eq!(
            params("posts/{id}/comments/{comment_id}"),
            [("id".to_owned(), false), ("comment_id".to_owned(), false)]
        );
        assert_eq!(params("docs/{rest...}"), [("rest".to_owned(), true)]);
        assert_eq!(params("posts/new"), []);
    }

    #[test]
    fn every_wrong_file_name_is_reported_with_a_name_that_works() {
        for (wrong, right) in [
            ("posts/[id].rs", "posts/{id}.rs"),
            ("posts/:id.rs", "posts/{id}.rs"),
            ("posts/{post-id}.rs", "posts/{post_id}.rs"),
            ("posts/{...rest}.rs", "posts/{rest...}.rs"),
            ("posts/New Post.rs", "posts/new-post.rs"),
            ("posts/_Layout.rs", "posts/_layout.rs"),
        ] {
            let report = tree(&["index.rs", wrong]).unwrap_err();
            assert_eq!(report.diagnostics.len(), 1, "{wrong}");
            let found = &report.diagnostics[0];
            assert_eq!(found.code, "S0101", "{wrong}");
            assert_eq!(
                found.location.as_ref().unwrap().file,
                format!("src/routes/{wrong}")
            );
            let fix = found.fix.as_ref().unwrap().summary.as_deref().unwrap();
            assert!(fix.contains(right), "{wrong}: {fix}");
        }
    }

    #[test]
    fn a_param_without_a_name_twice_in_one_url_or_after_a_catch_all_is_refused() {
        let wrong = [
            "posts/{}.rs",
            "posts/{id}/{id}.rs",
            "docs/{rest...}/edit.rs",
        ];
        let report = tree(&wrong).unwrap_err();
        let found: Vec<(&str, &str)> = report
            .diagnostics
            .iter()
            .map(|found| {
                let file = found.location.as_ref().unwrap().file.as_str();
                (found.code.as_str(), file)
            })
            .collect();
        assert_eq!(
            found,
            [
                ("S0101", "src/routes/docs/{rest...}/edit.rs"),
                ("S0101", "src/routes/posts/{id}/{id}.rs"),
                ("S0101", "src/routes/posts/{}.rs"),
            ]
        );
    }

    #[test]
    fn two_files_that_answer_the_same_url_are_refused_and_both_are_named() {
        for (first, second) in [
            ("posts/{id}.rs", "posts/{slug}.rs"),
            ("posts.rs", "posts/index.rs"),
            ("docs/{path...}.rs", "docs/{rest...}.rs"),
        ] {
            let report = tree(&[first, second]).unwrap_err();
            assert_eq!(report.diagnostics.len(), 1, "{first}");
            let found = &report.diagnostics[0];
            assert_eq!(found.code, "S0102", "{first}");
            for file in [first, second] {
                assert!(found.message.contains(file), "{}", found.message);
            }
            assert!(found.fix.is_some(), "{first}");
        }
    }

    #[test]
    fn only_the_rust_files_below_src_routes_are_routes() {
        let app = TempDir::new().unwrap();
        assert_eq!(RouteTree::scan(app.path()).unwrap().routes().len(), 0);

        let _files = [
            "src/main.rs",
            "src/routes/notes.md",
            "src/routes/posts/{id}.rs",
            "src/routes/index.rs",
        ]
        .map(|file| place(app.path(), file));

        let tree = RouteTree::scan(app.path()).unwrap();
        let files: Vec<&str> = tree.routes().iter().map(Route::file).collect();
        assert_eq!(files, ["src/routes/index.rs", "src/routes/posts/{id}.rs"]);
    }
}
