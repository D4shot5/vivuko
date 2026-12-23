#[cfg(test)]
mod tests {
    use vivuko_router::RouteTree;

    fn layouts(files: &[&str], id: &str) -> Vec<String> {
        let files: Vec<(&str, &str)> = files.iter().map(|file| (*file, "")).collect();
        let tree = RouteTree::from_files(&files).unwrap();
        let route = tree.routes().iter().find(|route| route.id() == id);
        route.unwrap().layouts().to_vec()
    }

    #[test]
    fn a_page_lists_every_layout_around_it_from_the_root_inwards() {
        let mut files = [
            "posts/{id}/_layout.rs",
            "posts/{id}/comments/{comment_id}.rs",
            "__root.rs",
            "posts/_layout.rs",
            "posts/index.rs",
        ];
        for _ in 0..files.len() {
            files.rotate_left(1);
            assert_eq!(
                layouts(&files, "posts/{id}/comments/{comment_id}"),
                ["__root", "posts/_layout", "posts/{id}/_layout"]
            );
            assert_eq!(layouts(&files, "posts/index"), ["__root", "posts/_layout"]);
        }
    }

    #[test]
    fn a_layout_lists_the_ones_above_it_and_never_itself() {
        let files = ["__root.rs", "posts/_layout.rs", "posts/{id}/_layout.rs"];
        assert_eq!(layouts(&files, "__root"), Vec::<String>::new());
        assert_eq!(layouts(&files, "posts/_layout"), ["__root"]);
        assert_eq!(
            layouts(&files, "posts/{id}/_layout"),
            ["__root", "posts/_layout"]
        );
    }

    #[test]
    fn a_layout_of_a_folder_beside_the_route_is_not_in_its_chain() {
        let files = [
            "post/_layout.rs",
            "posts/{id}/_layout.rs",
            "posts/new.rs",
            "posts/{id}.rs",
            "posts-archive/_layout.rs",
            "posts-archive/index.rs",
        ];
        assert_eq!(layouts(&files, "posts/new"), Vec::<String>::new());
        assert_eq!(layouts(&files, "posts/{id}"), Vec::<String>::new());
        assert_eq!(
            layouts(&files, "posts-archive/index"),
            ["posts-archive/_layout"]
        );
    }
}
