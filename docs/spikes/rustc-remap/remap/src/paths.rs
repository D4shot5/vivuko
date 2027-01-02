pub fn relative(root: &str, file: &str) -> String {
    let file = plain(file);
    let root = plain(root);
    match inside(&file, root.trim_end_matches('/')) {
        Some(rest) => rest.to_owned(),
        None => file,
    }
}

fn plain(path: &str) -> String {
    let forward = path.replace('\\', "/");
    match forward.strip_prefix("//?/") {
        Some(rest) => rest.to_owned(),
        None => forward,
    }
}

fn inside<'a>(file: &'a str, root: &str) -> Option<&'a str> {
    let head = file.get(..root.len())?;
    let same = if has_drive(root) {
        head.eq_ignore_ascii_case(root)
    } else {
        head == root
    };
    if same {
        file.get(root.len()..)?.strip_prefix('/')
    } else {
        None
    }
}

fn has_drive(path: &str) -> bool {
    let mut characters = path.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.next() == Some(':')
}

#[cfg(test)]
mod tests {
    use super::relative;

    #[test]
    fn a_relative_windows_path_gets_forward_slashes() {
        assert_eq!(
            relative(r"E:\apps\blog", r"src\routes\users\{id}.rs"),
            "src/routes/users/{id}.rs"
        );
    }

    #[test]
    fn an_absolute_windows_path_loses_the_app_root_whatever_the_case_of_the_drive() {
        assert_eq!(
            relative(r"E:\apps\blog", r"e:\apps\blog\src\routes\about.rs"),
            "src/routes/about.rs"
        );
    }

    #[test]
    fn mixed_separators_and_the_verbatim_prefix_are_accepted() {
        assert_eq!(
            relative(r"\\?\E:\apps\blog", r"E:\apps\blog\src/routes/about.rs"),
            "src/routes/about.rs"
        );
    }

    #[test]
    fn a_unix_path_loses_the_app_root_and_keeps_its_case() {
        assert_eq!(
            relative("/home/dev/blog", "/home/dev/blog/src/routes/about.rs"),
            "src/routes/about.rs"
        );
        assert_eq!(
            relative("/home/dev/blog", "/home/DEV/blog/src/main.rs"),
            "/home/DEV/blog/src/main.rs"
        );
    }

    #[test]
    fn a_file_outside_the_app_keeps_its_whole_path() {
        assert_eq!(
            relative(r"E:\apps\blog", r"E:\apps\blogger\src\main.rs"),
            "E:/apps/blogger/src/main.rs"
        );
    }
}
