#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use toml::{Table, Value};
    use vivuko::axum::body::{Body, to_bytes};
    use vivuko::axum::{Router, routing::get};
    use vivuko::http::Request;
    use vivuko::tower::ServiceExt;
    use vivuko::tower_http::request_id::PropagateRequestIdLayer;

    const FOUNDATION: [(&str, &str); 15] = [
        ("axum", "0.8."),
        ("http", "1."),
        ("hyper", "1."),
        ("jiff", "1."),
        ("proc-macro2", "1."),
        ("proptest", "1."),
        ("quote", "1."),
        ("rand", "0.10."),
        ("sqlx", "0.9."),
        ("syn", "3."),
        ("tempfile", "3."),
        ("tokio", "1."),
        ("tower", "0.5."),
        ("tower-http", "0.7."),
        ("tracing", "0.1."),
    ];

    const EXEMPT_SINCE_V0_0: [&str; 33] = [
        "aho-corasick",
        "bstr",
        "crossbeam-deque",
        "crossbeam-epoch",
        "crossbeam-utils",
        "equivalent",
        "globset",
        "hashbrown",
        "ignore",
        "indexmap",
        "itoa",
        "log",
        "memchr",
        "proc-macro2",
        "regex-automata",
        "regex-syntax",
        "serde",
        "serde_core",
        "serde_derive",
        "serde_json",
        "serde_spanned",
        "syn",
        "toml",
        "toml_datetime",
        "toml_parser",
        "toml_writer",
        "unicode-ident",
        "walkdir",
        "winapi-util",
        "windows-link",
        "windows-sys",
        "winnow",
        "zmij",
    ];

    fn text(path: &str) -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join(path)).unwrap()
    }

    fn locked(name: &str) -> Vec<String> {
        let lock: Table = text("Cargo.lock").parse().unwrap();
        lock["package"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|package| package["name"].as_str() == Some(name))
            .map(|package| package["version"].as_str().unwrap().to_owned())
            .collect()
    }

    #[tokio::test]
    async fn a_request_goes_through_the_foundation_crates_that_vivuko_passes_on() {
        let app = Router::new()
            .route("/posts", get(|| async { "two posts" }))
            .layer(PropagateRequestIdLayer::x_request_id());
        let request = Request::get("/posts")
            .header("x-request-id", "r-1")
            .body(Body::empty())
            .unwrap();

        let answer = app.oneshot(request).await.unwrap();

        assert_eq!(answer.status().as_u16(), 200);
        assert_eq!(answer.headers()["x-request-id"], "r-1");
        let body = to_bytes(answer.into_body(), 1024).await.unwrap();
        assert_eq!(body, "two posts");
    }

    #[test]
    fn every_foundation_crate_is_pinned_in_the_version_line_of_the_plan() {
        let manifest: Table = text("Cargo.toml").parse().unwrap();
        let admitted = manifest["workspace"]["dependencies"].as_table().unwrap();
        for (name, line) in FOUNDATION {
            let entry = &admitted[name];
            let version = entry
                .as_str()
                .or_else(|| entry.get("version").and_then(Value::as_str))
                .unwrap();
            assert!(version.starts_with(line), "{name} asks for {version}");
            assert!(
                locked(name).iter().any(|found| found.starts_with(line)),
                "{name} is locked at {:?}",
                locked(name)
            );
        }
    }

    #[test]
    fn no_crate_added_after_v0_0_is_exempt_from_its_audit() {
        let config: Table = text("supply-chain/config.toml").parse().unwrap();
        let exempt: BTreeSet<&str> = config["exemptions"]
            .as_table()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let allowed = BTreeSet::from(EXEMPT_SINCE_V0_0);
        let added: Vec<&&str> = exempt.difference(&allowed).collect();
        assert_eq!(added, Vec::<&&str>::new());
    }

    #[test]
    fn every_foundation_crate_is_logged_with_its_version_and_a_reason() {
        let log = text("docs/development/dependencies.md");
        for (name, _) in FOUNDATION {
            let first = format!("`{name}`");
            let row: Vec<&str> = log
                .lines()
                .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
                .find(|cells| cells.get(1) == Some(&first.as_str()))
                .unwrap_or_else(|| panic!("{name} has no row"));
            let version = row[2].split(' ').next().unwrap();
            assert!(
                locked(name).iter().any(|found| found == version),
                "{name} is logged at {version} and locked at {:?}",
                locked(name)
            );
            assert!(row[4].split(' ').count() >= 3, "{name} has no reason");
        }
    }
}
