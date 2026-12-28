#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use toml::{Table, Value};
    use vivuko::axum::body::{Body, to_bytes};
    use vivuko::axum::response::Response;
    use vivuko::axum::{Router, routing::get};
    use vivuko::http::{HeaderValue, Request, StatusCode};
    use vivuko::tokio::runtime::Builder;
    use vivuko::tower::ServiceExt;
    use vivuko::tower::util::MapResponseLayer;

    const WEB: [(&str, &str); 8] = [
        ("axum", "0.8."),
        ("http", "1."),
        ("proc-macro2", "1."),
        ("quote", "1."),
        ("syn", "3."),
        ("tokio", "1."),
        ("tower", "0.5."),
        ("tracing", "0.1."),
    ];

    const RUN: &str = "safe-to-run";
    const DEPLOY: &str = "safe-to-deploy";

    const EXEMPT: [(&str, &str, &str); 75] = [
        ("aho-corasick", "1.1.5", RUN),
        ("atomic-waker", "1.1.2", DEPLOY),
        ("axum", "0.8.9", DEPLOY),
        ("axum-core", "0.5.6", DEPLOY),
        ("bstr", "1.14.0", RUN),
        ("bytes", "1.12.2", DEPLOY),
        ("crossbeam-deque", "0.8.8", RUN),
        ("crossbeam-epoch", "0.9.21", RUN),
        ("crossbeam-utils", "0.8.23", RUN),
        ("equivalent", "1.0.3", RUN),
        ("errno", "0.3.15", DEPLOY),
        ("form_urlencoded", "1.2.3", DEPLOY),
        ("futures-core", "0.3.34", DEPLOY),
        ("futures-sink", "0.3.34", DEPLOY),
        ("futures-task", "0.3.34", DEPLOY),
        ("futures-util", "0.3.34", DEPLOY),
        ("globset", "0.4.22", RUN),
        ("hashbrown", "0.17.2", RUN),
        ("http", "1.6.0", DEPLOY),
        ("http-body", "1.1.0", DEPLOY),
        ("http-body-util", "0.1.5", DEPLOY),
        ("httparse", "1.10.1", DEPLOY),
        ("httpdate", "1.0.4", DEPLOY),
        ("hyper", "1.13.1", DEPLOY),
        ("hyper-util", "0.1.22", DEPLOY),
        ("ignore", "0.4.35", RUN),
        ("indexmap", "2.15.0", RUN),
        ("itoa", "1.0.19", DEPLOY),
        ("libc", "0.2.192", DEPLOY),
        ("log", "0.4.35", RUN),
        ("matchit", "0.8.4", DEPLOY),
        ("memchr", "2.8.4", DEPLOY),
        ("mime", "0.3.18", DEPLOY),
        ("mio", "1.2.6", DEPLOY),
        ("percent-encoding", "2.3.2", DEPLOY),
        ("pin-project-lite", "0.2.19", DEPLOY),
        ("proc-macro2", "1.0.107", DEPLOY),
        ("regex-automata", "0.4.19", RUN),
        ("regex-syntax", "0.8.12", RUN),
        ("ryu", "1.0.23", DEPLOY),
        ("serde", "1.0.230", DEPLOY),
        ("serde_core", "1.0.230", DEPLOY),
        ("serde_derive", "1.0.230", DEPLOY),
        ("serde_json", "1.0.157", DEPLOY),
        ("serde_path_to_error", "0.1.20", DEPLOY),
        ("serde_spanned", "1.1.3", RUN),
        ("serde_urlencoded", "0.7.1", DEPLOY),
        ("signal-hook-registry", "1.4.9", DEPLOY),
        ("slab", "0.4.12", DEPLOY),
        ("smallvec", "1.16.7", DEPLOY),
        ("socket2", "0.6.7", DEPLOY),
        ("syn", "3.0.10", DEPLOY),
        ("sync_wrapper", "1.0.3", DEPLOY),
        ("tokio", "1.55.0", DEPLOY),
        ("tokio-macros", "2.7.2", DEPLOY),
        ("tokio-util", "0.7.20", DEPLOY),
        ("toml", "1.2.3+spec-1.1.0", RUN),
        ("toml_datetime", "1.1.3+spec-1.1.0", RUN),
        ("toml_parser", "1.1.7+spec-1.1.0", RUN),
        ("toml_writer", "1.2.0+spec-1.1.0", RUN),
        ("tower", "0.5.3", DEPLOY),
        ("tower-layer", "0.3.3", DEPLOY),
        ("tower-service", "0.3.3", DEPLOY),
        ("tracing", "0.1.45", DEPLOY),
        ("tracing-attributes", "0.1.32", DEPLOY),
        ("tracing-core", "0.1.37", DEPLOY),
        ("unicode-ident", "1.0.27", DEPLOY),
        ("walkdir", "2.5.1", RUN),
        ("wasi", "0.11.1+wasi-snapshot-preview1", DEPLOY),
        ("winapi-util", "0.1.11", RUN),
        ("windows-link", "0.2.1", DEPLOY),
        ("windows-link", "0.101.0", DEPLOY),
        ("windows-sys", "0.61.2", DEPLOY),
        ("winnow", "1.0.5", RUN),
        ("zmij", "1.0.23", DEPLOY),
    ];

    const APPROVED_UNSAFE: [(&str, u64); 37] = [
        ("atomic-waker", 34),
        ("bytes", 881),
        ("errno", 35),
        ("form_urlencoded", 2),
        ("futures-core", 38),
        ("futures-sink", 2),
        ("futures-task", 112),
        ("futures-util", 401),
        ("http", 181),
        ("http-body", 4),
        ("http-body-util", 6),
        ("httparse", 275),
        ("hyper", 95),
        ("hyper-util", 46),
        ("itoa", 149),
        ("libc", 99),
        ("matchit", 18),
        ("memchr", 2138),
        ("mio", 181),
        ("percent-encoding", 8),
        ("pin-project-lite", 15),
        ("proc-macro2", 17),
        ("ryu", 569),
        ("serde_core", 5),
        ("serde_json", 81),
        ("signal-hook-registry", 12),
        ("slab", 32),
        ("smallvec", 697),
        ("socket2", 694),
        ("syn", 93),
        ("sync_wrapper", 13),
        ("tokio", 2597),
        ("tokio-util", 32),
        ("tracing", 18),
        ("tracing-core", 80),
        ("unicode-ident", 4),
        ("zmij", 629),
    ];

    const UNSAFE_REVIEWED: &str = "unsafe-reviewed";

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

    fn exemptions() -> BTreeSet<(String, String, String)> {
        let config: Table = text("supply-chain/config.toml").parse().unwrap();
        config
            .get("exemptions")
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
            .flat_map(|(name, entries)| {
                entries.as_array().unwrap().iter().map(move |entry| {
                    let version = entry["version"].as_str().unwrap();
                    let criteria = entry["criteria"].as_str().unwrap();
                    (name.clone(), version.to_owned(), criteria.to_owned())
                })
            })
            .collect()
    }

    fn unsafe_reviewed(audits: &Table, name: &str) -> bool {
        audits
            .get("audits")
            .and_then(|all| all.get(name))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|audit| {
                let criteria = &audit["criteria"];
                criteria.as_str() == Some(UNSAFE_REVIEWED)
                    || criteria.as_array().is_some_and(|many| {
                        many.iter().any(|one| one.as_str() == Some(UNSAFE_REVIEWED))
                    })
            })
    }

    #[test]
    fn a_request_goes_through_axum_http_and_tower_on_the_tokio_runtime_that_vivuko_passes_on() {
        let app = Router::new()
            .route("/posts", get(|| async { "two posts" }))
            .layer(MapResponseLayer::new(|mut answer: Response| {
                answer
                    .headers_mut()
                    .insert("x-layer", HeaderValue::from_static("tower"));
                answer
            }));
        let request = Request::get("/posts").body(Body::empty()).unwrap();
        let runtime = Builder::new_current_thread().build().unwrap();

        let (status, layer, body) = runtime.block_on(async {
            let answer = app.oneshot(request).await.unwrap();
            let status = answer.status();
            let layer = answer.headers().get("x-layer").cloned();
            let body = to_bytes(answer.into_body(), 1024).await.unwrap();
            (status, layer, body)
        });

        assert_eq!(status, StatusCode::OK);
        assert_eq!(layer, Some(HeaderValue::from_static("tower")));
        assert_eq!(body, "two posts");
    }

    #[test]
    fn every_web_crate_is_pinned_to_its_version_line_and_locked_in_it() {
        let manifest: Table = text("Cargo.toml").parse().unwrap();
        let admitted = manifest["workspace"]["dependencies"].as_table().unwrap();
        for (name, line) in WEB {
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
    fn every_web_crate_is_logged_with_its_locked_version_and_a_reason() {
        let log = text("docs/development/dependencies.md");
        for (name, _) in WEB {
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

    #[test]
    fn no_crate_no_other_version_and_no_wider_criteria_join_the_cargo_vet_exemptions() {
        let approved: BTreeSet<(String, String, String)> = EXEMPT
            .iter()
            .map(|&(name, version, criteria)| (name.into(), version.into(), criteria.into()))
            .collect();

        let added: Vec<_> = exemptions().difference(&approved).cloned().collect();

        assert_eq!(added, Vec::new());
    }

    #[test]
    fn a_crate_with_more_unsafe_uses_than_approved_has_a_review_or_an_exemption_for_its_version() {
        let approved = BTreeMap::from(APPROVED_UNSAFE);
        let baseline: serde_json::Value =
            serde_json::from_str(&text("supply-chain/unsafe.json")).unwrap();
        let audits: Table = text("supply-chain/audits.toml").parse().unwrap();
        let exempt = exemptions();

        let unreviewed: Vec<String> = baseline["crates"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, entry)| {
                let version = entry["version"].as_str().unwrap();
                (
                    name.as_str(),
                    version,
                    entry["used_unsafe"].as_u64().unwrap(),
                )
            })
            .filter(|(name, _, uses)| *uses > approved.get(name).copied().unwrap_or(0))
            .filter(|(name, version, _)| {
                !unsafe_reviewed(&audits, name)
                    && !exempt
                        .iter()
                        .any(|(crate_name, exact, _)| crate_name == name && exact == version)
            })
            .map(|(name, version, uses)| format!("{name} {version}: {uses}"))
            .collect();

        assert_eq!(unreviewed, Vec::<String>::new());
    }
}
