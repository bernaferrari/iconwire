use anyhow::{bail, Context, Result};
use colored::Colorize;
use regex::Regex;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

use crate::cli::Backend;
use crate::config::Config;
use crate::core::app_icons::{generate_app_icons, managed_backend, merge_icon_entries, IconEntry};
use crate::core::apply::{preflight_apply, ApplyOptions};
use crate::core::assets::{hydrate_library_fallbacks, hydrate_vector_sources};
use crate::core::fetcher::Fetcher;
use crate::core::package_detect::detect_package;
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
    if !config.generate_app_icons {
        bail!("Backend switching requires generate_app_icons = true in iconwire.toml");
    }
    let app_icons_path = config.resolve_app_icons_path(&project);
    if !app_icons_path.is_file() {
        bail!(
            "No managed AppIcons file found at {}. Run `iconwire migrate` or `iconwire import <icon>` first.",
            app_icons_path.display()
        );
    }
    let current = managed_backend(&app_icons_path)?.context("Missing managed AppIcons file")?;
    if current == OutputMode::Font {
        bail!(
            "Switching from the legacy font backend is not automatic. Migrate it to XML or vector calls first."
        );
    }
    if current == target && config.output_mode == target {
        println!(
            "{} AppIcons already uses the requested backend.",
            "✓".green()
        );
        return Ok(());
    }

    let mut entries = merge_icon_entries(&app_icons_path, &[]);
    if entries.is_empty() {
        bail!(
            "AppIcons does not contain IconWire metadata. Import the drawable names once with `iconwire import ... --xml`, then rerun this command."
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
    let source_changes = if (current == OutputMode::Xml) != (target == OutputMode::Xml) {
        plan_app_icon_arguments(&project, &app_icons_path, target)?
    } else {
        Vec::new()
    };
    prepare_entries(&mut entries, &config, &project, target, dry_run)?;
    let package = detect_package(&project, &config);
    let generated = generate_app_icons(
        &app_icons_path,
        package.as_deref(),
        &entries,
        target,
        dry_run,
    )?;
    println!(
        "  {} {}",
        if dry_run { "→".cyan() } else { "✓".green() },
        app_icons_path.display()
    );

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
        for path in super::cleanup::unreferenced_drawables(
            &project,
            old_drawables,
            Some((&app_icons_path, &generated)),
        )? {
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

fn plan_app_icon_arguments(
    project: &Path,
    app_icons_path: &Path,
    target: OutputMode,
) -> Result<Vec<(PathBuf, String)>> {
    let (from, to) = if target == OutputMode::Xml {
        ("imageVector", "painter")
    } else {
        ("painter", "imageVector")
    };
    let pattern = Regex::new(&format!(r"\b{from}\s*=\s*AppIcons\."))?;
    let config = Config::load(project)?;
    let root = config
        .module
        .as_ref()
        .map(|module| project.join(crate::config::module_path(module)))
        .unwrap_or_else(|| project.to_path_buf());
    let package = fs::read_to_string(app_icons_path)?
        .lines()
        .find_map(|line| line.strip_prefix("package ").map(str::trim))
        .map(str::to_owned);
    let mut changed = Vec::new();
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(is_source_entry)
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        if path == app_icons_path || path.extension().and_then(|ext| ext.to_str()) != Some("kt") {
            continue;
        }
        let content = fs::read_to_string(path)?;
        let masked = crate::core::scanner::mask_kotlin_non_code(&content);
        let unrelated_import = masked
            .lines()
            .filter_map(|line| line.trim().strip_prefix("import "))
            .any(|import| {
                if let Some(owner) = import.strip_suffix(".AppIcons") {
                    return package.as_deref().is_some_and(|package| package != owner);
                }
                import.ends_with(".Icon")
                    && !matches!(
                        import,
                        "androidx.compose.material3.Icon" | "androidx.compose.material.Icon"
                    )
            });
        if unrelated_import {
            continue;
        }
        let mut updated = content.clone();
        let matches: Vec<_> = pattern
            .find_iter(&masked)
            .filter(|found| crate::core::wiring::is_icon_argument(&masked[..found.start()]))
            .collect();
        if matches.is_empty() {
            continue;
        }
        for found in matches.into_iter().rev() {
            updated.replace_range(found.start()..found.start() + from.len(), to);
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
            crate::core::app_icons::detect_backend(
                "Material Symbols via compose-icons Compose Multiplatform libraries"
            ),
            Some(OutputMode::Library)
        );
        assert_eq!(
            crate::core::app_icons::detect_backend(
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
        fs::create_dir(root.join("app")).unwrap();
        fs::create_dir(root.join("feature")).unwrap();
        fs::write(root.join("iconwire.toml"), "module = \":app\"\n").unwrap();
        let source = "Icon(painter=AppIcons.Home)\nIcon(painter\n =\n AppIcons.Home)\n// painter = AppIcons.Home\nval painter = AppIcons.Home\nCustom(painter = AppIcons.Home)\nval text = \"painter = AppIcons.Home\"\n";
        let path = root.join("app/Screen.kt");
        fs::write(&path, source).unwrap();
        fs::write(root.join("feature/Screen.kt"), source).unwrap();
        let facade = root.join("app/AppIcons.kt");
        fs::write(&facade, "package example\n").unwrap();
        fs::write(
            root.join("app/Other.kt"),
            "package example\nimport other.AppIcons\nIcon(painter = AppIcons.Home)\n",
        )
        .unwrap();
        let changes = plan_app_icon_arguments(root, &facade, OutputMode::Vector).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].0, path);
        let updated = &changes[0].1;
        assert!(updated.contains("imageVector=AppIcons.Home"));
        assert!(updated.contains("imageVector\n =\n AppIcons.Home"));
        assert!(updated.contains("// painter = AppIcons.Home"));
        assert!(updated.contains("val painter = AppIcons.Home"));
        assert!(updated.contains("Custom(painter = AppIcons.Home)"));
        assert!(updated.contains("\"painter = AppIcons.Home\""));
        assert_eq!(
            fs::read_to_string(root.join("feature/Screen.kt")).unwrap(),
            source
        );
    }
}
