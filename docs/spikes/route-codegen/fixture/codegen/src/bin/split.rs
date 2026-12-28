use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::{env, io};

use codegen::{group_source, links, scan, write_if_changed};

const PACKAGE: &str = "version = \"0.0.0\"\nedition = \"2024\"\n";

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn main() -> io::Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [app, dev, flags @ ..] = arguments.as_slice() else {
        return Err(io::Error::other("usage: split <app> <dev> [--scan]"));
    };
    let scans = flags.iter().any(|flag| flag == "--scan");
    let app = std::path::absolute(app)?;
    let dev = std::path::absolute(dev)?;
    let root = slashes(app.parent().unwrap_or(&app));
    let routes = app.join("src").join("routes");
    let found = scan(&routes, None)?;
    let groups: BTreeSet<&str> = found.iter().map(|route| route.group()).collect();
    let shared = format!(
        "fw = {{ path = \"{root}/fw\" }}\napp = {{ path = \"{}\" }}\n",
        slashes(&app)
    );

    if !scans {
        write_if_changed(&dev.join("links.rs"), &links(&found))?;
    }

    let mut merges = String::new();
    let mut members = String::new();
    for group in &groups {
        let folder = dev.join("crates").join(format!("g_{group}"));
        let _ = writeln!(merges, "            .merge(g_{group}::router())");
        let _ = writeln!(members, "g_{group} = {{ path = \"../g_{group}\" }}");
        let mut manifest =
            format!("[package]\nname = \"g_{group}\"\n{PACKAGE}\n[dependencies]\n{shared}");
        if scans {
            let _ = write!(
                manifest,
                "\n[build-dependencies]\ncodegen = {{ path = \"{root}/codegen\" }}\n"
            );
            write_if_changed(
                &folder.join("build.rs"),
                &format!(
                    "fn main() -> std::io::Result<()> {{\n    codegen::build_group(std::path::Path::new(\"{}\"), \"{group}\")\n}}\n",
                    slashes(&routes)
                ),
            )?;
            write_if_changed(
                &folder.join("src").join("lib.rs"),
                "include!(concat!(env!(\"OUT_DIR\"), \"/routes.rs\"));\n",
            )?;
        } else {
            write_if_changed(
                &folder.join("src").join("lib.rs"),
                &group_source(&scan(&routes, Some(group))?),
            )?;
        }
        write_if_changed(&folder.join("Cargo.toml"), &manifest)?;
    }

    let bin = dev.join("crates").join("bin");
    write_if_changed(
        &bin.join("Cargo.toml"),
        &format!(
            "[package]\nname = \"dev\"\n{PACKAGE}\n[features]\ndynamic = [\"dep:fw-dylib\"]\n\n[dependencies]\n{shared}fw-dylib = {{ path = \"{root}/fw-dylib\", optional = true }}\n{members}"
        ),
    )?;
    write_if_changed(
        &bin.join("src").join("main.rs"),
        &format!(
            "#[cfg(feature = \"dynamic\")]\nextern crate fw_dylib as _;\n\nfn main() {{\n    fw::tokio::runtime::Runtime::new().unwrap().block_on(async {{\n        let router = fw::axum::Router::new()\n{merges}            .with_state(app::db::connect());\n        fw::serve(router).await;\n    }});\n}}\n"
        ),
    )
}
