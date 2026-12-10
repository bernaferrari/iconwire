//! Directory traversal rules shared by every command that searches a project.

use std::path::Path;
use walkdir::{DirEntry, WalkDir};

/// Files whose presence marks a directory as a build root, so a sibling `build/` or
/// `target/` folder holds generated output rather than source.
const BUILD_ROOT_MARKERS: &[&str] = &[
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pubspec.yaml",
    "Cargo.toml",
    "pom.xml",
];

/// Whether a directory under the walk root holds tool state or build output.
///
/// Only names below the project root are considered, so a project checked out
/// at `~/build/app` is still scanned. `build` and `target` are skipped only next to
/// a build file, so a Kotlin package such as `com.example.build` is still source.
pub fn is_generated_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    match name {
        ".git" | ".gradle" | ".dart_tool" | ".idea" | "node_modules" => true,
        "build" | "target" => entry.path().parent().is_some_and(|parent| {
            BUILD_ROOT_MARKERS
                .iter()
                .any(|marker| parent.join(marker).is_file())
        }),
        _ => false,
    }
}

/// Walk `root`, pruning generated directories and skipping unreadable entries.
pub fn project_entries(root: &Path) -> impl Iterator<Item = DirEntry> {
    WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| !is_generated_dir(entry))
        .filter_map(Result::ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn files(root: &Path) -> Vec<String> {
        project_entries(root)
            .filter(|entry| entry.file_type().is_file())
            .map(|entry| {
                entry
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .display()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn skips_build_output_but_not_source_packages_or_parent_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("build").join("app");
        for file in [
            "build.gradle.kts",
            "build/generated/Out.kt",
            "node_modules/lib/android/build.gradle",
            "src/main/kotlin/com/example/build/Screen.kt",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        assert_eq!(
            files(&root),
            [
                "build.gradle.kts",
                "src/main/kotlin/com/example/build/Screen.kt"
            ]
        );
    }
}
