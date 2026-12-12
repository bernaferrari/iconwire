//! Writes to files in the user's project.

use anyhow::{Context, Result};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
};

struct Edit {
    path: PathBuf,
    before: Option<Vec<u8>>,
    permissions: Option<fs::Permissions>,
    after: Option<Vec<u8>>,
}

// Compose commands perform project writes synchronously. Keep the undo log
// scoped to this invocation, never to downloads or other callers on other threads.
thread_local! {
    static JOURNAL: RefCell<Option<Vec<Edit>>> = const { RefCell::new(None) };
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Reading {}", path.display())),
    }
}

pub fn transaction(run: impl FnOnce() -> Result<()>) -> Result<()> {
    anyhow::ensure!(
        JOURNAL.with_borrow(Option::is_none),
        "Nested project transaction"
    );
    JOURNAL.set(Some(Vec::new()));
    let result = run();
    let edits = JOURNAL.take().unwrap_or_default();
    if let Err(error) = result {
        let mut failures = Vec::new();
        for edit in edits.into_iter().rev() {
            if let Err(problem) = restore(&edit) {
                failures.push(format!("{}: {problem:#}", edit.path.display()));
            }
        }
        if !failures.is_empty() {
            return Err(error.context(format!(
                "Rollback incomplete. Check these files: {}",
                failures.join(", ")
            )));
        }
        return Err(error);
    }
    Ok(())
}

fn restore(edit: &Edit) -> Result<()> {
    anyhow::ensure!(
        !edit.path.is_symlink() && read_optional(&edit.path)? == edit.after,
        "changed outside IconWire during migration"
    );
    match &edit.before {
        Some(bytes) => {
            write_project_file(&edit.path, bytes)?;
            if let Some(mode) = &edit.permissions {
                fs::set_permissions(&edit.path, mode.clone())?;
            }
            Ok(())
        }
        None => Ok(fs::remove_file(&edit.path)?),
    }
}

fn record_change(
    path: &Path,
    after: Option<&[u8]>,
    apply: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if JOURNAL.with_borrow(Option::is_none) {
        return apply();
    }
    let before = read_optional(path)?;
    let permissions = before
        .as_ref()
        .map(|_| fs::metadata(path).map(|m| m.permissions()))
        .transpose()?;
    apply()?;
    JOURNAL.with_borrow_mut(|log| {
        if let Some(log) = log {
            log.push(Edit {
                path: path.to_owned(),
                before,
                permissions,
                after: after.map(Vec::from),
            });
        }
    });
    Ok(())
}

pub fn remove_project_file(path: &Path) -> Result<()> {
    anyhow::ensure!(
        !path.is_symlink(),
        "Refusing to delete a symbolic link: {}",
        path.display()
    );
    record_change(path, None, || Ok(fs::remove_file(path)?))
}

/// Replace a project file without leaving it half-written if IconWire is interrupted.
///
/// Writes go through symlinks to their target, and an existing file keeps its
/// permissions, so the only visible change is the new content.
pub fn write_project_file(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    let target = if path.is_symlink() {
        path.canonicalize()
            .with_context(|| format!("Failed to resolve {}", path.display()))?
    } else {
        path.to_path_buf()
    };
    let permissions = std::fs::metadata(&target)
        .ok()
        .map(|meta| meta.permissions());
    let bytes = bytes.as_ref();
    record_change(&target, Some(bytes), || {
        crate::core::network::write_atomic(&target, bytes)
    })?;
    if let Some(permissions) = permissions {
        std::fs::set_permissions(&target, permissions)
            .with_context(|| format!("Failed to restore permissions on {}", target.display()))?;
    }
    Ok(())
}

/// Read a project file for reference searches. Identifiers are ASCII, so a file in
/// another encoding (such as Latin-1 Java) is still searched instead of failing the run.
pub fn read_lossy(path: &Path) -> Result<String> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    Ok(String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_non_utf8_files_for_reference_searches() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Legacy.java");
        std::fs::write(&path, b"// caf\xe9\nint id = R.drawable.ic_home;").unwrap();
        assert!(read_lossy(&path).unwrap().contains("R.drawable.ic_home"));
    }

    #[test]
    fn rollback_restores_overwrites_deletions_and_creations() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        let new = dir.path().join("new");
        fs::write(&old, "original").unwrap();
        transaction(|| {
            write_project_file(&old, "updated")?;
            remove_project_file(&old)?;
            write_project_file(&new, "new")?;
            anyhow::bail!("late failure")
        })
        .unwrap_err();
        assert_eq!(fs::read_to_string(old).unwrap(), "original");
        assert!(!new.exists());
    }

    #[cfg(unix)]
    #[test]
    fn keeps_symlinks_and_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("Real.kt");
        let link = dir.path().join("Link.kt");
        std::fs::write(&real, "old").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        write_project_file(&link, "new").unwrap();

        assert!(link.is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new");
        let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
    }
}
