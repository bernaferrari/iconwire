use anyhow::Result;
use colored::Colorize;
use regex::Regex;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::Config;

pub fn run(project: PathBuf, apply: bool) -> Result<()> {
    let config = Config::load(&project)?;
    println!("{}", "Scanning for unused ic_* drawables...".cyan().bold());
    println!(
        "{}",
        "Tip: font-mode projects use res/font/ — this only cleans legacy XML drawables.".dimmed()
    );

    let scan_root = module_root(&project, config.module.as_deref());
    let drawable_dirs: Vec<PathBuf> = WalkDir::new(&scan_root)
        .max_depth(6)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().ends_with("src/main/res/drawable") && e.file_type().is_dir())
        .map(|e| e.path().to_path_buf())
        .collect();

    let ic_regex = Regex::new(r"ic_[a-z0-9_]+")?;
    let mut referenced: HashSet<String> = HashSet::new();

    for entry in WalkDir::new(&scan_root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "kt" | "kts" | "java" | "xml") {
            continue;
        }
        if let Ok(content) = fs::read_to_string(path) {
            for cap in ic_regex.find_iter(&content) {
                referenced.insert(cap.as_str().to_string());
            }
        }
    }

    let mut unused = Vec::new();
    for dir in &drawable_dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("xml") {
                    continue;
                }
                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if name.starts_with("ic_") && !referenced.contains(name) {
                    unused.push(path);
                }
            }
        }
    }

    if unused.is_empty() {
        println!("{}", "No unused ic_* drawables found.".green());
        return Ok(());
    }

    println!("\n{} unused drawables:", unused.len().to_string().yellow().bold());
    for path in &unused {
        println!("  {}", path.display());
    }

    if apply {
        for path in &unused {
            fs::remove_file(path)?;
        }
        println!("\n{} Deleted {} files.", "✓".green(), unused.len());
    } else {
        println!(
            "\n{}",
            "Dry-run. Pass --apply to delete.".dimmed()
        );
    }

    Ok(())
}

fn module_root(project: &Path, module: Option<&str>) -> PathBuf {
    if let Some(m) = module {
        return project.join(m.trim_start_matches(':'));
    }
    project.to_path_buf()
}