use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use vivuko_diag::Result;

use crate::failure::cannot;

static NEXT: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug)]
pub(crate) struct Folder {
    path: PathBuf,
}

impl Folder {
    pub(crate) fn new() -> Result<Self> {
        let parent = std::env::temp_dir();
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!("vivuko-testing-{}-{number}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(cannot("create", &path, &error)),
            }
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.path));
    }
}

pub(crate) fn copy_files(from: &Path, to: &Path) -> Result<()> {
    let entries = fs::read_dir(from).map_err(|error| cannot("read", from, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| cannot("read", from, &error))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry
            .file_type()
            .map_err(|error| cannot("read", &source, &error))?;
        if kind.is_dir() {
            copy_files(&source, &target)?;
        } else {
            let contents = fs::read(&source).map_err(|error| cannot("read", &source, &error))?;
            write_file(&target, &contents)?;
        }
    }
    Ok(())
}

#[expect(clippy::disallowed_methods, reason = "EXC-0003")]
pub(crate) fn write_file(path: &Path, contents: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| cannot("create", folder, &error))?;
    }
    fs::write(path, contents).map_err(|error| cannot("write", path, &error))
}

#[cfg(test)]
mod tests {
    use super::{Folder, write_file};

    #[test]
    fn a_folder_is_new_and_goes_away_with_everything_in_it() {
        let (first, second) = (Folder::new().unwrap(), Folder::new().unwrap());
        assert_ne!(first.path(), second.path());

        let path = first.path().to_path_buf();
        write_file(&path.join("a/b.txt"), b"text").unwrap();
        assert_eq!(std::fs::read(path.join("a/b.txt")).unwrap(), b"text");

        drop(first);
        assert!(!path.exists());
        assert!(second.path().is_dir());
    }
}
