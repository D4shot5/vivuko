#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};
    use vivuko_agent::Manifest;
    use vivuko_router::RouteTree;
    use vivuko_testing::FixtureApp;

    const SCHEMA: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schemas/manifest.v1.json"
    ));

    const FROZEN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schemas/frozen.sha256"
    ));

    const BY_ID: &str = "#[loader]
async fn load(id: PostId) -> Result<Post> {
    find(id).await
}
";

    const FILES: [(&str, &str); 5] = [
        ("__root.rs", ""),
        ("index.rs", ""),
        ("docs/{rest...}.rs", ""),
        ("posts/_layout.rs", ""),
        ("posts/{id}.rs", BY_ID),
    ];

    fn text(files: &[(&str, &str)]) -> String {
        let tree = RouteTree::from_files(files).unwrap();
        Manifest::from_routes(&tree).app("blog", "0.1.0").to_json()
    }

    fn assert_fits(value: &Map<String, Value>, schema: &Value) {
        for key in schema["required"].as_array().unwrap() {
            assert!(
                value.contains_key(key.as_str().unwrap()),
                "{key} is missing"
            );
        }
        for key in value.keys() {
            let known = schema["properties"].get(key).is_some();
            assert!(known, "the schema doesn't know {key}");
        }
    }

    #[test]
    fn the_manifest_lists_every_route_with_its_params_and_layouts() {
        let manifest: Value = serde_json::from_str(&text(&FILES)).unwrap();
        let routes: Vec<Value> = manifest["routes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|route| {
                json!([
                    route["id"],
                    route["path"],
                    route["file"],
                    route["kind"],
                    route["params"],
                    route["layouts"]
                ])
            })
            .collect();
        let rest = json!([{ "name": "rest", "type": "String" }]);
        let id = json!([{ "name": "id", "type": "PostId" }]);
        assert_eq!(
            routes,
            [
                json!(["__root", "/", "src/routes/__root.rs", "layout", [], []]),
                json!(["index", "/", "src/routes/index.rs", "page", [], ["__root"]]),
                json!([
                    "docs/{rest...}",
                    "/docs/{rest...}",
                    "src/routes/docs/{rest...}.rs",
                    "page",
                    rest,
                    ["__root"]
                ]),
                json!([
                    "posts/_layout",
                    "/posts",
                    "src/routes/posts/_layout.rs",
                    "layout",
                    [],
                    ["__root"]
                ]),
                json!([
                    "posts/{id}",
                    "/posts/{id}",
                    "src/routes/posts/{id}.rs",
                    "page",
                    id,
                    ["__root", "posts/_layout"]
                ]),
            ]
        );
    }

    #[test]
    fn the_same_app_gives_the_same_bytes_every_time() {
        let mut files = FILES;
        let first = text(&files);
        for _ in 0..20 {
            files.rotate_left(1);
            assert_eq!(text(&files), first);
        }
        let edited = [("index.rs", ""), ("about.rs", "")];
        assert_ne!(text(&edited), first);
    }

    #[test]
    fn an_app_without_routes_still_names_every_part_of_the_manifest() {
        let manifest: Value = serde_json::from_str(&text(&[])).unwrap();
        assert_eq!(
            manifest,
            json!({
                "schema": "vivuko.manifest/1",
                "app": { "name": "blog", "version": "0.1.0" },
                "routes": [],
                "fns": [],
                "tools": [],
                "components": [],
                "extensions": []
            })
        );
    }

    #[test]
    fn functions_tools_components_and_extensions_are_in_the_manifest() -> vivuko::Result<()> {
        let written = json!({
            "schema": "vivuko.manifest/1",
            "app": { "name": "blog", "version": "0.1.0" },
            "routes": [],
            "fns": [{
                "id": "posts-like-3f9a2c1e",
                "name": "posts::like",
                "file": "src/routes/posts/{id}.rs",
                "effect": "write",
                "public": false,
                "input": { "type": "object" },
                "output": { "type": "integer" }
            }],
            "tools": [{
                "name": "posts.like",
                "fn": "posts-like-3f9a2c1e",
                "description": "Like a post.",
                "scope": "posts:write",
                "input": { "type": "object" }
            }],
            "components": [{ "name": "PostCard", "file": "src/components/post_card.rs" }],
            "extensions": [{ "name": "motion", "version": "0.1.0" }]
        });

        let text = Manifest::from_json(&written.to_string())?.to_json();

        let kept: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(kept, written);
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        for (list, entry) in [
            ("fns", "fn"),
            ("tools", "tool"),
            ("components", "component"),
            ("extensions", "extension"),
        ] {
            assert_fits(kept[list][0].as_object().unwrap(), &schema["$defs"][entry]);
        }
        Ok(())
    }

    #[test]
    fn the_functions_and_tools_of_an_app_are_found_in_its_source() -> vivuko::Result<()> {
        let run = FixtureApp::copy("blog")?.run(&["manifest", "--json"])?;
        assert_eq!(run.exit_code(), 0, "{}", run.stderr());
        let manifest: Value = serde_json::from_str(run.stdout()).unwrap();

        let names = |list: &str| -> Vec<Value> {
            let entries = manifest[list].as_array().unwrap();
            entries.iter().map(|entry| entry["name"].clone()).collect()
        };
        assert_eq!(names("fns"), ["posts::delete", "posts::like"]);
        assert_eq!(names("tools"), ["posts.like"]);
        assert_eq!(manifest["tools"][0]["fn"], manifest["fns"][1]["id"]);
        assert_ne!(manifest["fns"][0]["id"], manifest["fns"][1]["id"]);
        Ok(())
    }

    #[test]
    fn the_manifest_holds_only_what_its_frozen_schema_names() {
        let frozen: Vec<&str> = FROZEN
            .lines()
            .filter_map(|line| line.split_once("  "))
            .map(|(_, file)| file)
            .collect();
        assert!(frozen.contains(&"manifest.v1.json"), "{frozen:?}");

        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let manifest: Value = serde_json::from_str(&text(&FILES)).unwrap();
        assert_fits(manifest.as_object().unwrap(), &schema);
        let routes = manifest["routes"].as_array().unwrap();
        assert_eq!(routes.len(), FILES.len());
        for route in routes {
            assert_fits(route.as_object().unwrap(), &schema["$defs"]["route"]);
        }
    }

    #[test]
    fn the_command_prints_the_manifest_of_the_app_as_it_is_now() -> vivuko::Result<()> {
        let blog = FixtureApp::copy("blog")?;
        let pages = || -> vivuko::Result<Vec<String>> {
            let run = blog.run(&["manifest", "--json"])?;
            assert_eq!(run.exit_code(), 0, "{}", run.stderr());
            let manifest: Value = serde_json::from_str(run.stdout()).unwrap();
            assert_eq!(manifest["app"]["name"], "blog");
            let routes = manifest["routes"].as_array().unwrap();
            Ok(routes
                .iter()
                .filter(|route| route["kind"] == "page")
                .map(|route| route["path"].as_str().unwrap().to_owned())
                .collect())
        };
        assert_eq!(pages()?, ["/", "/posts", "/posts/new", "/posts/{id}"]);

        blog.write("src/routes/about.rs", "")?;
        assert_eq!(
            pages()?,
            ["/", "/about", "/posts", "/posts/new", "/posts/{id}"]
        );
        Ok(())
    }
}
