use anyhow::{bail, Context, Result};
use colored::Colorize;
use regex::Regex;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

use crate::cli::Backend;
use crate::config::Config;
use crate::core::apply::{preflight_apply, ApplyOptions};
use crate::core::assets::{hydrate_library_fallbacks, hydrate_vector_sources};
use crate::core::fetcher::Fetcher;
use crate::core::icon_files::{
    generate_icon_files, generated_call_names, managed_backend, merge_icon_entries, IconEntry,
};
use crate::core::package_detect::{detect_namespace, detect_package};
use crate::core::symbols::OutputMode;

pub fn run(
    backend: Backend,
    project: PathBuf,
    dry_run: bool,
    force: bool,
    auto_yes: bool,
    cleanup_source: bool,
) -> Result<()> {
    let target = backend.into();
    let mut config = Config::load(&project)?;
    if !config.generate_icon_files {
        bail!("Backend switching requires generate_icon_files = true in iconwire.toml");
    }
    let icons_dir = config.resolve_icons_dir(&project);
    let Some(current) = managed_backend(&icons_dir)? else {
        bail!(
            "No IconWire icon files found in {}. Run `iconwire migrate` or `iconwire import <icon>` first.",
            icons_dir.display()
        );
    };
    if current == OutputMode::Font {
        bail!(
            "Switching from the legacy font backend is not automatic. Migrate it to XML or vector calls first."
        );
    }
    if current == target && config.output_mode == target {
        println!("{} Icons already use the requested backend.", "✓".green());
        return Ok(());
    }

    let mut entries = merge_icon_entries(&icons_dir, &[]);
    if entries.is_empty() {
        bail!(
            "No IconWire icon metadata found in {}.",
            icons_dir.display()
        );
    }

    let options = ApplyOptions {
        dry_run,
        interactive: false,
        force,
        auto_yes,
    };
    preflight_apply(&project, options)?;
    if !dry_run && !force && !auto_yes && !confirm_switch(entries.len(), current, target)? {
        println!("{}", "Aborted.".yellow());
        return Ok(());
    }

    println!(
        "{} {} icon(s): {} → {}",
        if dry_run {
            "Previewing".yellow().bold()
        } else {
            "Switching".cyan().bold()
        },
        entries.len(),
        backend_name(current),
        backend_name(target),
    );

    let old_drawables: Vec<PathBuf> = entries
        .iter()
        .filter_map(|entry| entry.drawable_name.as_ref())
        .map(|name| {
            config
                .resolve_drawable_dir(&project)
                .join(format!("{name}.xml"))
        })
        .collect();

    if !dry_run {
        crate::core::gradle::sync_compose_icons_dependencies(
            &project,
            &config,
            &entries,
            target == OutputMode::Library,
            true,
        )?;
    }
    let package = detect_package(&project, &config);
    let source_changes = if (current == OutputMode::Xml) != (target == OutputMode::Xml) {
        plan_icon_arguments(
            &project,
            &icons_dir,
            package.as_deref(),
            &generated_call_names(&icons_dir),
            target,
        )?
    } else {
        Vec::new()
    };
    prepare_entries(&mut entries, &config, &project, target, dry_run)?;
    let generation = generate_icon_files(
        &icons_dir,
        package.as_deref(),
        detect_namespace(&project, &config).as_deref(),
        &entries,
        target,
        dry_run,
    )?;
    generation.print(dry_run);

    for (path, updated) in &source_changes {
        if !dry_run {
            fs::write(path, updated)?;
        }
        println!(
            "  {} {}",
            if dry_run { "→".cyan() } else { "✓".green() },
            path.display()
        );
    }

    config.output_mode = target;
    let gradle_changes = crate::core::gradle::sync_compose_icons_dependencies(
        &project,
        &config,
        &entries,
        target == OutputMode::Library,
        dry_run,
    )?;
    for path in gradle_changes {
        println!(
            "  {} {}",
            if dry_run { "→".cyan() } else { "✓".green() },
            path.display()
        );
    }

    update_config_mode(&project, target, dry_run)?;
    println!(
        "  {} {}",
        if dry_run { "→".cyan() } else { "✓".green() },
        project.join("iconwire.toml").display()
    );

    if cleanup_source && current == OutputMode::Xml && target != OutputMode::Xml {
        let projected: Vec<_> = generation
            .files
            .iter()
            .map(|file| (file.path.clone(), file.content.clone()))
            .chain(
                generation
                    .removed
                    .iter()
                    .map(|path| (path.clone(), String::new())),
            )
            .collect();
        for path in super::cleanup::unreferenced_drawables(&project, old_drawables, &projected)? {
            if path.is_file() {
                if !dry_run {
                    fs::remove_file(&path)
                        .with_context(|| format!("Failed to delete {}", path.display()))?;
                }
                println!("  {} {}", "−".yellow(), path.display());
            }
        }
    }

    println!(
        "\n{} Backend {}.",
        "✓".green().bold(),
        if dry_run {
            "preview complete"
        } else {
            "switch complete"
        }
    );
    Ok(())
}

fn prepare_entries(
    entries: &mut [IconEntry],
    config: &Config,
    project: &Path,
    target: OutputMode,
    dry_run: bool,
) -> Result<()> {
    match target {
        OutputMode::Vector => {
            for entry in entries.iter_mut() {
                entry.drawable_name = None;
            }
            if !dry_run {
                hydrate_vector_sources(entries, config.default_size)?;
            }
        }
        OutputMode::Xml => {
            let drawable_dir = config.resolve_drawable_dir(project);
            let fetcher = Fetcher::new()?;
            for entry in entries.iter_mut() {
                let name = config.format_drawable_name(
                    &entry.symbol_name,
                    entry.style,
                    entry.filled,
                    entry.auto_mirrored,
                    config.default_size,
                );
                entry.drawable_name = Some(name.clone());
                entry.vector_source = None;
                if dry_run {
                    println!("  → {}", drawable_dir.join(format!("{name}.xml")).display());
                } else {
                    let path = fetcher.write_drawable(
                        &drawable_dir,
                        &name,
                        &entry.symbol_name,
                        entry.style,
                        entry.filled,
                        config.default_size,
                    )?;
                    if entry.auto_mirrored {
                        crate::core::fetcher::enable_vector_auto_mirroring(&path)?;
                    }
                }
            }
        }
        OutputMode::Library => {
            for entry in entries.iter_mut() {
                entry.drawable_name = None;
                if !entry.auto_mirrored {
                    entry.vector_source = None;
                }
            }
            if !dry_run {
                hydrate_library_fallbacks(entries, config.default_size)?;
            }
        }
        OutputMode::Font => unreachable!("font is not a switch target"),
    }
    Ok(())
}

fn backend_name(mode: OutputMode) -> &'static str {
    match mode {
        OutputMode::Vector => "vector",
        OutputMode::Xml => "xml",
        OutputMode::Library => "library",
        OutputMode::Font => "font",
    }
}

/// Swap `painter =` and `imageVector =` on Icon arguments that reference a
/// generated icon, since XML icons are Painters and the others ImageVectors.
fn plan_icon_arguments(
    project: &Path,
    icons_dir: &Path,
    package: Option<&str>,
    names: &std::collections::BTreeSet<String>,
    target: OutputMode,
) -> Result<Vec<(PathBuf, String)>> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let (from, to) = if target == OutputMode::Xml {
        ("imageVector", "painter")
    } else {
        ("painter", "imageVector")
    };
    let alternatives = names
        .iter()
        .map(|name| regex::escape(name))
        .collect::<Vec<_>>()
        .join("|");
    let qualifier = package
        .map(|package| format!("(?:{}\\.)?", regex::escape(package)))
        .unwrap_or_default();
    let pattern = Regex::new(&format!(r"\b{from}\s*=\s*({qualifier})({alternatives})\b"))?;
    let config = Config::load(project)?;
    let root = config
        .module
        .as_ref()
        .map(|module| project.join(crate::config::module_path(module)))
        .unwrap_or_else(|| project.to_path_buf());
    let mut changed = Vec::new();
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(is_source_entry)
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        if path.parent() == Some(icons_dir)
            || path.extension().and_then(|ext| ext.to_str()) != Some("kt")
        {
            continue;
        }
        let content = fs::read_to_string(path)?;
        let masked = crate::core::scanner::mask_kotlin_non_code(&content);
        let imports: Vec<_> = masked
            .lines()
            .filter_map(|line| line.trim().strip_prefix("import "))
            .map(str::trim)
            .collect();
        let custom_icon = imports.iter().any(|import| {
            import.ends_with(".Icon")
                && !matches!(
                    *import,
                    "androidx.compose.material3.Icon" | "androidx.compose.material.Icon"
                )
        });
        if custom_icon {
            continue;
        }
        let same_package = package.is_some_and(|package| {
            masked
                .lines()
                .find_map(|line| line.trim().strip_prefix("package "))
                .is_some_and(|owner| owner.trim() == package)
        });
        let mut updated = content.clone();
        let matches: Vec<_> = pattern
            .captures_iter(&masked)
            .filter(|found| {
                let whole = found.get(0).expect("match");
                let qualified = found.get(1).is_some_and(|q| !q.as_str().is_empty());
                let imported = package.is_some_and(|package| {
                    imports.contains(&format!("{package}.{}", &found[2]).as_str())
                });
                (qualified || imported || same_package || package.is_none())
                    && crate::core::wiring::is_icon_argument(&masked[..whole.start()])
            })
            .map(|found| found.get(0).expect("match").start())
            .collect();
        if matches.is_empty() {
            continue;
        }
        for start in matches.into_iter().rev() {
            updated.replace_range(start..start + from.len(), to);
        }
        changed.push((path.to_path_buf(), updated));
    }
    Ok(changed)
}

fn is_source_entry(entry: &DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    !entry.file_type().is_dir()
        || !matches!(
            name.as_ref(),
            ".git" | ".gradle" | "build" | "target" | "node_modules"
        )
}

pub(super) fn update_config_mode(project: &Path, mode: OutputMode, dry_run: bool) -> Result<()> {
    let path = project.join("iconwire.toml");
    let mode = backend_name(mode);
    let content = if path.is_file() {
        fs::read_to_string(&path)?
    } else {
        String::new()
    };
    let mut document = content.parse::<toml_edit::DocumentMut>()?;
    let mut value = toml_edit::Value::from(mode);
    if let Some(previous) = document
        .get("output_mode")
        .and_then(toml_edit::Item::as_value)
    {
        *value.decor_mut() = previous.decor().clone();
    }
    document["output_mode"] = toml_edit::Item::Value(value);
    let updated = document.to_string();
    if !dry_run && updated != content {
        fs::write(path, updated)?;
    }
    Ok(())
}

fn confirm_switch(count: usize, current: OutputMode, target: OutputMode) -> Result<bool> {
    print!(
        "Switch {count} managed icon(s) from {} to {}? [y/N] ",
        backend_name(current),
        backend_name(target)
    );
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().eq_ignore_ascii_case("y"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn detects_all_managed_backends() {
        assert_eq!(
            crate::core::icon_files::detect_backend(
                "Material Symbols via compose-icons Compose Multiplatform libraries"
            ),
            Some(OutputMode::Library)
        );
        assert_eq!(
            crate::core::icon_files::detect_backend(
                "Material Symbols as local VectorDrawable resources"
            ),
            Some(OutputMode::Xml)
        );
    }

    #[test]
    fn updates_config_without_reformatting_other_keys() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("iconwire.toml"),
            "module = \":app\"\noutput_mode = \"xml\"\n",
        )
        .unwrap();
        update_config_mode(dir.path(), OutputMode::Library, false).unwrap();
        let value = fs::read_to_string(dir.path().join("iconwire.toml")).unwrap();
        assert!(value.contains("module = \":app\""));
        assert!(value.contains("output_mode = \"library\""));
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn config_update_preserves_comments_and_root_table() {
        for input in [
            "output_mode = \"xml\" # preferred\n[icon_mappings]\nHome = \"home\"\n",
            "[icon_mappings]\nHome = \"home\"\n",
        ] {
            let dir = tempdir().unwrap();
            let path = dir.path().join("iconwire.toml");
            fs::write(&path, input).unwrap();
            update_config_mode(dir.path(), OutputMode::Library, false).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            let config = Config::load(dir.path()).unwrap();
            assert_eq!(config.output_mode, OutputMode::Library);
            assert_eq!(config.icon_mappings.get("Home").unwrap(), "home");
            if input.contains("# preferred") {
                assert!(text.contains("# preferred"));
            }
        }
    }

    #[test]
    fn switch_rewrites_code_with_any_whitespace_in_target_module_only() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("app/icons")).unwrap();
        fs::create_dir(root.join("feature")).unwrap();
        fs::write(root.join("iconwire.toml"), "module = \":app\"\n").unwrap();
        let source = "package example\nimport example.icons.Home\nIcon(painter=Home)\nIcon(painter\n =\n Home)\n// painter = Home\nval painter = Home\nCustom(painter = Home)\nval text = \"painter = Home\"\nIcon(painter = HomeScreen)\n";
        let path = root.join("app/Screen.kt");
        fs::write(&path, source).unwrap();
        fs::write(root.join("feature/Screen.kt"), source).unwrap();
        fs::write(
            root.join("app/Qualified.kt"),
            "package other\nIcon(painter = example.icons.Home)\n",
        )
        .unwrap();
        fs::write(
            root.join("app/Unrelated.kt"),
            "package other\nimport other.Home\nIcon(painter = Home)\n",
        )
        .unwrap();
        let names = ["Home".to_owned()].into_iter().collect();
        let changes = plan_icon_arguments(
            root,
            &root.join("app/icons"),
            Some("example.icons"),
            &names,
            OutputMode::Vector,
        )
        .unwrap();
        let mut paths: Vec<_> = changes.iter().map(|change| change.0.clone()).collect();
        paths.sort();
        assert_eq!(paths, [root.join("app/Qualified.kt"), path.clone()]);
        let updated = &changes.iter().find(|change| change.0 == path).unwrap().1;
        assert!(updated.contains("Icon(imageVector=Home)"));
        assert!(updated.contains("imageVector\n =\n Home)"));
        assert!(updated.contains("// painter = Home"));
        assert!(updated.contains("val painter = Home"));
        assert!(updated.contains("Custom(painter = Home)"));
        assert!(updated.contains("\"painter = Home\""));
        assert!(updated.contains("Icon(painter = HomeScreen)"));
        assert_eq!(
            fs::read_to_string(root.join("feature/Screen.kt")).unwrap(),
            source
        );
    }
}
