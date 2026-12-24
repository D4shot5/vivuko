use std::collections::{BTreeMap, BTreeSet};
use std::env::consts::DLL_EXTENSION;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use serde::Deserialize;
use vivuko_diag::Result;

use crate::failure::failed;

static PROGRAM: LazyLock<Result<PathBuf, String>> = LazyLock::new(|| {
    let artifacts = build(&["--package", "vivuko-cli", "--bin", "vivuko"])?;
    artifacts
        .into_iter()
        .find_map(|artifact| artifact.executable)
        .ok_or_else(|| "cargo built no program for the bin `vivuko` of vivuko-cli".to_owned())
});

static LIBRARIES: LazyLock<Result<Libraries, String>> =
    LazyLock::new(|| build(&["--lib"]).map(Libraries::from_artifacts));

#[derive(Debug, Deserialize)]
struct Artifact {
    package_id: String,
    target: Target,
    filenames: Vec<PathBuf>,
    executable: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct Target {
    name: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Libraries {
    pub(crate) ours: BTreeMap<String, PathBuf>,
    pub(crate) folders: BTreeSet<PathBuf>,
}

impl Libraries {
    fn from_artifacts(artifacts: Vec<Artifact>) -> Self {
        let mut ours = BTreeMap::new();
        let mut folders = BTreeSet::new();
        for artifact in artifacts {
            let is_ours = artifact.package_id.starts_with("path+");
            folders.extend(
                artifact
                    .filenames
                    .iter()
                    .filter_map(|file| file.parent().map(Path::to_path_buf)),
            );
            let library = artifact.filenames.into_iter().find(|file| is_library(file));
            if let Some(library) = library.filter(|_| is_ours) {
                ours.insert(artifact.target.name.replace('-', "_"), library);
            }
        }
        Self { ours, folders }
    }
}

fn is_library(file: &Path) -> bool {
    file.extension()
        .is_some_and(|extension| extension == "rlib" || extension == DLL_EXTENSION)
}

pub(crate) fn root() -> &'static Path {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    package.ancestors().nth(2).unwrap_or(package)
}

pub(crate) fn program() -> Result<&'static Path> {
    match &*PROGRAM {
        Ok(program) => Ok(program),
        Err(reason) => Err(failed(reason.as_str())),
    }
}

pub(crate) fn libraries() -> Result<&'static Libraries> {
    LIBRARIES.as_ref().map_err(|reason| failed(reason.as_str()))
}

fn build(what: &[&str]) -> Result<Vec<Artifact>, String> {
    let command = format!("cargo build {}", what.join(" "));
    let output = Command::new("cargo")
        .args(["build", "--quiet", "--locked"])
        .arg("--message-format=json-render-diagnostics")
        .args(what)
        .current_dir(root())
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot start `{command}`: {error}"))?;
    if output.status.success() {
        Ok(artifacts(&String::from_utf8_lossy(&output.stdout)))
    } else {
        let reason = String::from_utf8_lossy(&output.stderr);
        Err(format!("`{command}` failed:\n{}", reason.trim_end()))
    }
}

fn artifacts(messages: &str) -> Vec<Artifact> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::env::consts::{DLL_EXTENSION, EXE_EXTENSION};

    use serde_json::json;

    use super::{Libraries, artifacts, program};

    fn message(package_id: &str, name: &str, filenames: &[&str]) -> String {
        json!({
            "reason": "compiler-artifact",
            "package_id": package_id,
            "target": { "name": name, "kind": ["lib"] },
            "filenames": filenames,
            "executable": null,
        })
        .to_string()
    }

    #[test]
    fn a_probe_names_our_crates_and_finds_the_outside_ones_through_their_folder() {
        let macros = format!("out/deps/vivuko_macros-3.{DLL_EXTENSION}");
        let messages = [
            message(
                "path+file:///repo/crates/vivuko#0.0.0",
                "vivuko",
                &["out/libvivuko.rlib", "out/deps/libvivuko-1.rmeta"],
            ),
            message(
                "path+file:///repo/crates/vivuko-macros#0.0.0",
                "vivuko-macros",
                &["out/deps/vivuko_macros-3.lib", &macros],
            ),
            message(
                "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.230",
                "serde",
                &["other/libserde-2.rlib"],
            ),
            json!({ "reason": "build-finished", "success": true }).to_string(),
        ]
        .join("\n");

        let libraries = Libraries::from_artifacts(artifacts(&messages));

        assert_eq!(
            libraries.ours,
            [
                ("vivuko".to_owned(), "out/libvivuko.rlib".into()),
                ("vivuko_macros".to_owned(), macros.into()),
            ]
            .into()
        );
        assert_eq!(
            libraries.folders,
            ["other".into(), "out".into(), "out/deps".into()].into()
        );
    }

    #[test]
    fn the_program_is_the_vivuko_binary_cargo_names() {
        let program = program().unwrap();

        assert!(program.is_file(), "{}", program.display());
        assert_eq!(program.file_stem().unwrap(), "vivuko");
        assert_eq!(
            program.extension().unwrap_or_default().to_str(),
            Some(EXE_EXTENSION)
        );
    }
}
