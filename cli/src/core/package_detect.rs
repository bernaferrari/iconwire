use regex::Regex;
use std::path::{Path, PathBuf};

use crate::config::Config;

/// Package of the generated icon files: `package` from iconwire.toml, or the
/// Android namespace followed by the icons directory's path under `kotlin/` or
/// `java/` (`com.example` + `ui/icons` → `com.example.ui.icons`).
pub fn detect_package(project: &Path, config: &Config) -> Option<String> {
    if let Some(pkg) = config.package.as_ref().filter(|pkg| !pkg.is_empty()) {
        return Some(pkg.clone());
    }
    let dir = config.resolve_icons_dir(project);
    let namespace = detect_namespace(project, config);
    let source_path = source_relative_package(&dir);
    match (namespace, source_path) {
        (Some(namespace), Some(path))
            if path == namespace || path.starts_with(&format!("{namespace}.")) =>
        {
            Some(path)
        }
        (Some(namespace), Some(path)) => Some(format!("{namespace}.{path}")),
        (Some(namespace), None) => Some(namespace),
        (None, Some(path)) => Some(path),
        (None, None) => infer_from_kotlin_tree(&dir),
    }
}

/// The Android namespace, which owns the module's `R` class.
pub fn detect_namespace(project: &Path, config: &Config) -> Option<String> {
    module_roots(project, config.module.as_deref())
        .iter()
        .find_map(|root| find_in_gradle(root).or_else(|| find_in_manifest(root)))
}

fn source_relative_package(dir: &Path) -> Option<String> {
    let parts: Vec<_> = dir
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    let root = parts
        .iter()
        .rposition(|part| part == "kotlin" || part == "java")?;
    let segments = &parts[root + 1..];
    let valid = !segments.is_empty()
        && segments.iter().all(|segment| {
            segment.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
                && segment
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        });
    valid.then(|| segments.join("."))
}

fn module_roots(project: &Path, module: Option<&str>) -> Vec<PathBuf> {
    if let Some(m) = module {
        return vec![project.join(crate::config::module_path(m))];
    }
    vec![project.join("app"), project.to_path_buf()]
}

fn find_in_gradle(dir: &Path) -> Option<String> {
    for name in ["build.gradle.kts", "build.gradle"] {
        let path = dir.join(name);
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(pkg) = capture_first(
            &content,
            &[
                r#"namespace\s*=\s*["']([^"']+)["']"#,
                r#"namespace\s+["']([^"']+)["']"#,
                r#"applicationId\s*=\s*["']([^"']+)["']"#,
                r#"applicationId\s+["']([^"']+)["']"#,
            ],
        ) {
            return Some(pkg);
        }
    }
    None
}

fn find_in_manifest(dir: &Path) -> Option<String> {
    let path = dir.join("src/main/AndroidManifest.xml");
    let content = std::fs::read_to_string(&path).ok()?;
    capture_first(&content, &[r#"package\s*=\s*"([^"]+)""#])
}

fn infer_from_kotlin_tree(icons_dir: &Path) -> Option<String> {
    let mut dir = icons_dir;
    for _ in 0..8 {
        if let Some(pkg) = find_package_in_dir(dir) {
            return Some(pkg);
        }
        dir = dir.parent()?;
    }
    None
}

fn find_package_in_dir(dir: &Path) -> Option<String> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("kt") {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(pkg) = capture_first(&content, &[r"^package\s+([a-zA-Z0-9_.]+)"]) {
            return Some(pkg);
        }
    }
    None
}

fn capture_first(content: &str, patterns: &[&str]) -> Option<String> {
    for pattern in patterns {
        let re = Regex::new(pattern).ok()?;
        if let Some(cap) = re.captures(content) {
            return cap.get(1).map(|m| m.as_str().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_package_follows_the_namespace_and_source_path() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("app")).unwrap();
        std::fs::write(
            temp.path().join("app/build.gradle.kts"),
            "android { namespace = \"com.example\" }",
        )
        .unwrap();
        let mut config = Config {
            module: Some(":app".into()),
            ..Config::default()
        };
        assert_eq!(
            detect_package(temp.path(), &config).as_deref(),
            Some("com.example.ui.icons")
        );
        assert_eq!(
            detect_namespace(temp.path(), &config).as_deref(),
            Some("com.example")
        );
        config.icons_dir = Some("src/main/kotlin/com/example/icons".into());
        assert_eq!(
            detect_package(temp.path(), &config).as_deref(),
            Some("com.example.icons")
        );
        config.package = Some("custom".into());
        assert_eq!(
            detect_package(temp.path(), &config).as_deref(),
            Some("custom")
        );
    }

    #[test]
    fn falls_back_to_groovy_gradle_file() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join("build.gradle"),
            "android { namespace 'com.example.groovy' }",
        )
        .unwrap();
        assert_eq!(
            find_in_gradle(temp.path()).as_deref(),
            Some("com.example.groovy")
        );
    }

    #[test]
    fn skips_unreadable_or_invalid_kotlin_files() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("Broken.kt")).unwrap();
        std::fs::write(temp.path().join("Valid.kt"), "package com.example.valid\n").unwrap();
        assert_eq!(
            find_package_in_dir(temp.path()).as_deref(),
            Some("com.example.valid")
        );
    }
}
