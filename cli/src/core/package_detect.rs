use regex::Regex;
use std::path::{Path, PathBuf};

use crate::config::Config;

pub fn detect_package(project: &Path, config: &Config) -> Option<String> {
    if let Some(pkg) = &config.package {
        if !pkg.is_empty() {
            return Some(pkg.clone());
        }
    }

    for root in module_roots(project, config.module.as_deref()) {
        if let Some(pkg) = find_in_gradle(&root) {
            return Some(pkg);
        }
        if let Some(pkg) = find_in_manifest(&root) {
            return Some(pkg);
        }
    }

    infer_from_kotlin_tree(&config.resolve_app_icons_path(project))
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

fn infer_from_kotlin_tree(app_icons_path: &Path) -> Option<String> {
    let mut dir = app_icons_path.parent()?;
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
