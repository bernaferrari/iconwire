use anyhow::Result;
use colored::Colorize;
use regex::Regex;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::Config;

pub fn run(project: PathBuf, apply: bool, force: bool, auto_yes: bool) -> Result<()> {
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

    let mut candidates = Vec::new();
    for dir in &drawable_dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("xml") {
                    continue;
                }
                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if name.starts_with("ic_") {
                    candidates.push(path);
                }
            }
        }
    }

    let unused = unreferenced_drawables(&project, candidates, &[])?;
    if unused.is_empty() {
        println!("{}", "No unused ic_* drawables found.".green());
        return Ok(());
    }

    println!(
        "\n{} unused drawables:",
        unused.len().to_string().yellow().bold()
    );
    for path in &unused {
        println!("  {}", path.display());
    }

    if apply {
        crate::core::git::ensure_git_clean(&project, force, false, auto_yes)?;
        if !force && !auto_yes {
            print!("Delete these {} drawable file(s)? [y/N] ", unused.len());
            io::stdout().flush()?;
            let mut answer = String::new();
            io::stdin().read_line(&mut answer)?;
            if !answer.trim().eq_ignore_ascii_case("y") {
                println!("{}", "Aborted.".yellow());
                return Ok(());
            }
        }
        for path in &unused {
            fs::remove_file(path)?;
        }
        println!("\n{} Deleted {} files.", "✓".green(), unused.len());
    } else {
        println!("\n{}", "Dry-run. Pass --apply to delete.".dimmed());
    }

    Ok(())
}

fn module_root(project: &Path, module: Option<&str>) -> PathBuf {
    if let Some(m) = module {
        return project.join(crate::config::module_path(m));
    }
    project.to_path_buf()
}

/// Check candidate names against project sources, including consumers in sibling modules.
/// During a switch the projected icon files replace the on-disk versions for preview parity.
pub(super) fn unreferenced_drawables(
    project: &Path,
    candidates: Vec<PathBuf>,
    projected: &[(PathBuf, String)],
) -> Result<Vec<PathBuf>> {
    let mut unused: HashSet<_> = candidates
        .iter()
        .filter_map(|p| p.file_stem()?.to_str())
        .collect();
    let identifier = Regex::new(r"\b[a-z_][a-z0-9_]*\b")?;
    for entry in WalkDir::new(project).into_iter().filter_entry(|entry| {
        !entry.file_type().is_dir()
            || !matches!(
                entry.file_name().to_str(),
                Some("build" | ".gradle" | ".git" | "target" | "node_modules")
            )
    }) {
        if unused.is_empty() {
            break;
        }
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type().is_file()
            || !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("kt" | "kts" | "java" | "xml")
            )
        {
            continue;
        }
        let disk;
        let text = match projected.iter().find(|(file, _)| file == path) {
            Some((_, text)) => text,
            None => {
                disk = fs::read_to_string(path)?;
                &disk
            }
        };
        for token in identifier.find_iter(text) {
            unused.remove(token.as_str());
        }
    }
    let mut result: Vec<_> = candidates
        .iter()
        .filter(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|name| unused.contains(name))
        })
        .cloned()
        .collect();
    result.sort();
    result.dedup();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switch_cleanup_keeps_external_references_and_uses_projected_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let icon = root.join("OutlinedHome.kt");
        fs::write(&icon, "R.drawable.ic_home; R.drawable.ic_search").unwrap();
        fs::write(
            root.join("menu.xml"),
            "<item android:icon=\"@drawable/ic_search\" />",
        )
        .unwrap();
        let names = vec![root.join("ic_home.xml"), root.join("ic_search.xml")];
        assert_eq!(
            unreferenced_drawables(
                root,
                names,
                &[(icon, "val OutlinedHome: ImageVector".into())]
            )
            .unwrap(),
            [root.join("ic_home.xml")]
        );
    }
}
