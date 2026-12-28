use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use remap::cargo::{self, Check};

use crate::Failure;
use crate::cases::Case;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spans {
    Careless,
    Good,
}

pub(crate) struct Run {
    pub(crate) check: Check,
    pub(crate) stderr: String,
}

pub(crate) fn prepare(spike: &Path, case: &Case) -> Result<PathBuf, Failure> {
    let app = spike.join("target").join("cases").join(&case.name);
    if app.exists() {
        fs::remove_dir_all(&app).map_err(|error| Failure::at(&app, &error))?;
    }
    copy(&spike.join("fixture"), &app)?;
    let manifest = app.join("Cargo.toml");
    let paths = format!(
        "path = \"{}/",
        spike.display().to_string().replace('\\', "/")
    );
    let text = fs::read_to_string(&manifest)
        .map_err(|error| Failure::at(&manifest, &error))?
        .replace("path = \"../", &paths)
        .replace("name = \"app\"", &format!("name = \"{}\"", case.name));
    fs::write(&manifest, text).map_err(|error| Failure::at(&manifest, &error))?;
    let lock = spike.join("Cargo.lock");
    fs::copy(&lock, app.join("Cargo.lock")).map_err(|error| Failure::at(&lock, &error))?;
    for (file, text) in &case.files {
        let path = file
            .split('/')
            .fold(app.clone(), |path, part| path.join(part));
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|error| Failure::at(folder, &error))?;
        }
        fs::write(&path, text).map_err(|error| Failure::at(&path, &error))?;
    }
    Ok(app)
}

fn copy(from: &Path, to: &Path) -> Result<(), Failure> {
    fs::create_dir_all(to).map_err(|error| Failure::at(to, &error))?;
    for entry in fs::read_dir(from).map_err(|error| Failure::at(from, &error))? {
        let source = entry.map_err(|error| Failure::at(from, &error))?.path();
        let Some(name) = source.file_name() else {
            continue;
        };
        if name == "target" || name == "Cargo.lock" {
            continue;
        }
        let target = to.join(name);
        if source.is_dir() {
            copy(&source, &target)?;
        } else {
            fs::copy(&source, &target).map_err(|error| Failure::at(&source, &error))?;
        }
    }
    Ok(())
}

pub(crate) fn check(spike: &Path, app: &Path, spans: Spans) -> Result<Run, Failure> {
    let program = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(program);
    command
        .current_dir(app)
        .args(["check", "--message-format=json"])
        .env("CARGO_TARGET_DIR", spike.join("target").join("apps"));
    if spans == Spans::Careless {
        command.args(["--features", "call-site"]);
    }
    let output = command.output().map_err(|error| Failure::at(app, &error))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let name = match spans {
        Spans::Careless => "careless.json",
        Spans::Good => "good.json",
    };
    let saved = app.join(name);
    fs::write(&saved, stdout.as_bytes()).map_err(|error| Failure::at(&saved, &error))?;
    Ok(Run {
        check: cargo::read(&stdout),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}
