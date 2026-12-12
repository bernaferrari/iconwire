use anyhow::Result;
use colored::Colorize;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use crate::cli::{Backend, IconSource};
use crate::config::Config;
use crate::core::apply::{
    finish_wiring, plan_wiring, preflight_apply, select_usages, ApplyOptions,
};
use crate::core::assets::install_for_usages;
use crate::core::fetcher::Fetcher;
use crate::core::gradle;
use crate::core::icon_files::update_project_icons;
use crate::core::symbols::{IconStyle, OutputMode};
use crate::core::{
    scanner::{ScanReport, Scanner},
    wiring::FileChange,
};

pub fn run(
    project: PathBuf,
    options: ApplyOptions,
    default_style: Option<IconStyle>,
    backend: Option<Backend>,
    source: IconSource,
    json: bool,
) -> Result<()> {
    let ApplyOptions {
        dry_run,
        interactive,
        ..
    } = options;

    if dry_run && !json {
        println!("{}", "DRY RUN — no files will be modified".yellow().bold());
    }
    if interactive && !json {
        println!(
            "{}",
            "INTERACTIVE — approve each icon replacement".cyan().bold()
        );
    }

    if !json {
        println!("{}", "🚀 Starting iconwire migration...".cyan().bold());
    }

    let mut config = Config::load(&project)?;
    let previous_mode = config.output_mode;
    let from_symbols = source == IconSource::Symbols;
    if let Some(backend) = backend {
        config.output_mode = backend.into();
    } else if from_symbols {
        config.output_mode = OutputMode::Vector;
    }
    anyhow::ensure!(
        !from_symbols || matches!(config.output_mode, OutputMode::Vector | OutputMode::Xml),
        "Choose `--to vector` or `--to xml` to convert direct compose-icons Material Symbols."
    );
    if let Some(style) = default_style {
        config.default_style = style;
    }
    let scanner = Scanner::new()?;
    let mut report = if from_symbols {
        scanner.scan_compose_symbols(&project, &config)?
    } else {
        scanner.scan(&project, &config)?
    };
    report.print_warnings();
    // The scanner also reports other icon libraries. Compose migration has no
    // replacement plan for those libraries, even when no Material usages remain.
    report.deprecated_deps.retain(|dep| {
        matches!(
            dep.coordinate.as_str(),
            "androidx.compose.material:material-icons-core"
                | "androidx.compose.material:material-icons-extended"
        )
    });

    if !dry_run {
        anyhow::ensure!(
            report.warnings.is_empty(),
            "Incomplete scan. Resolve the warnings before applying."
        );
    }
    if report.usages.is_empty() {
        let remove = should_remove(&project, &config, &report, from_symbols, &[])?;
        if json {
            return preview(&project, &config, &report, &[], remove, false);
        }
        if !remove {
            println!(
                "{}",
                if from_symbols {
                    "No direct compose-icons Material Symbols found."
                } else if !report.deprecated_deps.is_empty() {
                    "No replacements. Deprecated dependencies retained."
                } else {
                    "No deprecated Icons.* usages found. Nothing to migrate."
                }
            );
            return Ok(());
        }
        preflight_apply(&project, options)?;
        dependencies(&project, &config, &report, true)?;
        if !dry_run {
            if !options.force && !options.auto_yes {
                use std::io::Write;
                print!("Remove the listed deprecated dependencies? [y/N] ");
                std::io::stdout().flush()?;
                let mut answer = String::new();
                std::io::stdin().read_line(&mut answer)?;
                if !answer.trim().eq_ignore_ascii_case("y") {
                    return Ok(());
                }
            }
            dependencies(&project, &config, &report, false)?;
        }
        return Ok(());
    }
    if !json {
        println!(
            "  Found {} usages of {} unique icons",
            report.usages.len(),
            report.unique_icons.len()
        );
    }

    if config.generate_icon_files {
        crate::core::icon_files::check_generation_target(
            &config.resolve_icons_dir(&project),
            config.output_mode,
        )?;
    }

    preflight_apply(&project, options)?;
    report.usages = select_usages(report.usages, &config, options)?;
    if report.usages.is_empty() {
        println!("Aborted: no icons approved.");
        return Ok(());
    }

    if !dry_run {
        crate::core::assets::ensure_assets_cached(false)?;
        let fetcher = Fetcher::new()?;
        crate::core::fetcher::build_symbol_index(fetcher.client(), false)?;
    }

    let mut changes = plan_wiring(
        &project,
        &config,
        &report.usages,
        config.generate_icon_files,
        config.output_mode,
        None,
    )?;
    if from_symbols {
        for change in &mut changes {
            change.new_content =
                crate::core::compose_icons::remove_unused_symbol_imports(&change.new_content)?;
        }
    }
    if config.output_mode == OutputMode::Library {
        crate::core::gradle::sync_compose_icons_dependencies(&project, &config, &[], true, true)?;
    }
    let remove = should_remove(&project, &config, &report, from_symbols, &changes)?;
    if json {
        return preview(
            &project,
            &config,
            &report,
            &changes,
            remove,
            config.output_mode != previous_mode,
        );
    }
    let step1 = match config.output_mode {
        OutputMode::Vector => "Downloading Compose ImageVectors",
        OutputMode::Font => "Installing Material Symbols font",
        OutputMode::Xml => "Downloading VectorDrawable XMLs",
        OutputMode::Library => "Selecting compose-icons libraries",
    };
    println!("\n{}: {step1}...", "Step 1".bold());
    let icon_entries = install_for_usages(&config, &project, &report.usages, dry_run)?;

    if config.generate_icon_files && !icon_entries.is_empty() {
        println!("\n{}", "Step 2: Generating icon files...".bold());
    }
    let merged = update_project_icons(
        &project,
        &config,
        &icon_entries,
        config.default_size,
        dry_run,
    )?;

    let compose_gradle_files = gradle::sync_compose_icons_dependencies(
        &project,
        &config,
        &merged,
        config.output_mode == OutputMode::Library,
        dry_run,
    )?;
    for file in compose_gradle_files {
        println!(
            "  {} {}",
            if dry_run { "→".cyan() } else { "✓".green() },
            file.display()
        );
    }

    println!("\n{}", "Step 3: Wiring code replacements...".bold());
    finish_wiring(&changes, dry_run)?;

    if config.output_mode != previous_mode {
        super::switch::update_config_mode(&project, config.output_mode, dry_run)?;
        println!(
            "  {} {}",
            if dry_run { "→" } else { "✓" },
            project.join("iconwire.toml").display()
        );
    }

    if remove {
        dependencies(&project, &config, &report, dry_run)?;
    } else if !from_symbols && config.remove_deprecated_deps && !report.deprecated_deps.is_empty() {
        println!(
            "{} deprecated dependencies because legacy icon references remain.",
            if dry_run { "Would retain" } else { "Retained" }
        );
    }
    println!(
        "\n🎉 Migration {}.",
        if dry_run {
            "preview complete (dry-run)".yellow().to_string()
        } else {
            "complete".green().bold().to_string()
        }
    );

    if !dry_run {
        println!("\n{}", "Next: Review changes and run your build.".dimmed());
    }

    Ok(())
}

fn should_remove(
    project: &Path,
    config: &Config,
    report: &ScanReport,
    from_symbols: bool,
    changes: &[FileChange],
) -> Result<bool> {
    Ok(!from_symbols
        && config.remove_deprecated_deps
        && report.warnings.is_empty()
        && !report.deprecated_deps.is_empty()
        && !gradle::has_legacy_icon_imports(project, config, changes)?)
}

fn dependencies(project: &Path, config: &Config, report: &ScanReport, dry_run: bool) -> Result<()> {
    let mut files = BTreeSet::new();
    for coordinate in report
        .deprecated_deps
        .iter()
        .map(|d| &d.coordinate)
        .collect::<BTreeSet<_>>()
    {
        files.extend(gradle::remove_deprecated_dep_scoped(
            project,
            coordinate,
            config.module.as_deref(),
            dry_run,
        )?);
    }
    println!(
        "{}",
        if dry_run {
            "Would remove deprecated dependencies:"
        } else {
            "Removed deprecated dependencies:"
        }
    );
    for dep in &report.deprecated_deps {
        if files.contains(&dep.file) {
            println!("  {}:{} {}", dep.file.display(), dep.line, dep.coordinate);
        }
    }
    Ok(())
}

fn preview(
    project: &Path,
    config: &Config,
    report: &ScanReport,
    changes: &[FileChange],
    remove: bool,
    change_mode: bool,
) -> Result<()> {
    use crate::core::{assets, font, icon_files, package_detect};
    use serde_json::json;
    let mut writes = BTreeSet::new();
    let mut deletes = Vec::new();
    let mut edits = changes
        .iter()
        .map(|change| {
            writes.insert(change.path.clone());
            json!({"path":change.path,"replacements":change.occurrences,"after":change.new_content})
        })
        .collect::<Vec<_>>();
    edits.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    if change_mode {
        writes.insert(project.join("iconwire.toml"));
    }
    if !report.usages.is_empty() {
        let entries = assets::plan_entries(config, &report.usages, true)?;
        for entry in &entries {
            if let Some(name) = &entry.drawable_name {
                writes.insert(
                    config
                        .resolve_drawable_dir(project)
                        .join(format!("{name}.xml")),
                );
            }
            if config.output_mode == OutputMode::Font {
                writes.insert(
                    config
                        .resolve_font_dir(project)
                        .join(font::project_font_filename(entry.style)),
                );
            }
        }
        let dir = config.resolve_icons_dir(project);
        let merged = icon_files::merge_icon_entries(&dir, &entries);
        if config.generate_icon_files && !entries.is_empty() {
            let generation = icon_files::generate_icon_files(
                &dir,
                package_detect::detect_package(project, config).as_deref(),
                package_detect::detect_namespace(project, config).as_deref(),
                &merged,
                config.output_mode,
                true,
            )?;
            writes.extend(
                generation
                    .files
                    .into_iter()
                    .filter(|f| f.changed)
                    .map(|f| f.path),
            );
            deletes = generation.removed;
        }
        writes.extend(gradle::sync_compose_icons_dependencies(
            project,
            config,
            &merged,
            config.output_mode == OutputMode::Library,
            true,
        )?);
    }
    let mut removals = Vec::new();
    if remove {
        for dep in &report.deprecated_deps {
            let files = gradle::remove_deprecated_dep_scoped(
                project,
                &dep.coordinate,
                config.module.as_deref(),
                true,
            )?;
            if files.contains(&dep.file) {
                removals.push(dep);
            }
            writes.extend(files);
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "project": project,
            "output_mode": config.output_mode,
            "warnings": report.warnings,
            "usages": report.usages,
            "changes": edits,
            "writes": writes,
            "deletes": deletes,
            "dependency_removals": removals,
            "out_of_scope_deprecated_deps": report.out_of_scope_deprecated_deps
        }))?
    );
    Ok(())
}
