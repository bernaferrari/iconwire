use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

use crate::cli::{Backend, IconSource};
use crate::config::Config;
use crate::core::apply::{
    finish_wiring, plan_wiring, preflight_apply, select_usages, ApplyOptions,
};
use crate::core::assets::install_for_usages;
use crate::core::fetcher::Fetcher;
use crate::core::gradle;
use crate::core::icon_files::update_project_icons;
use crate::core::scanner::Scanner;
use crate::core::symbols::{IconStyle, OutputMode};

pub fn run(
    project: PathBuf,
    options: ApplyOptions,
    default_style: Option<IconStyle>,
    backend: Option<Backend>,
    source: IconSource,
) -> Result<()> {
    let ApplyOptions {
        dry_run,
        interactive,
        ..
    } = options;

    if dry_run {
        println!("{}", "DRY RUN — no files will be modified".yellow().bold());
    }
    if interactive {
        println!(
            "{}",
            "INTERACTIVE — approve each icon replacement".cyan().bold()
        );
    }

    println!("{}", "🚀 Starting iconwire migration...".cyan().bold());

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

    if report.usages.is_empty() {
        println!(
            "{}",
            if from_symbols {
                "No direct compose-icons Material Symbols found."
            } else {
                "No deprecated Icons.* usages found. Nothing to migrate."
            }
            .green()
        );
        return Ok(());
    }

    println!(
        "  Found {} usages of {} unique icons",
        report.usages.len(),
        report.unique_icons.len()
    );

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
    }

    if !dry_run {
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

    let remaining = from_symbols || gradle::has_legacy_icon_imports(&project, &config, &changes)?;
    if config.remove_deprecated_deps && !report.deprecated_deps.is_empty() && !dry_run && !remaining
    {
        println!("\n{}", "Step 4: Removing deprecated dependencies...".bold());
        // A file that declares both core and extended is edited once per coordinate.
        let mut modified = std::collections::BTreeSet::new();
        for dep in &report.deprecated_deps {
            modified.extend(gradle::remove_deprecated_dep_scoped(
                &project,
                &dep.coordinate,
                config.module.as_deref(),
                false,
            )?);
        }
        for f in modified {
            println!("  {} {}", "✓".green(), f.display());
        }
    } else if config.remove_deprecated_deps
        && !report.deprecated_deps.is_empty()
        && dry_run
        && !remaining
    {
        println!(
            "\n{}",
            "Step 4: Would remove deprecated dependencies:".bold()
        );
        for dep in &report.deprecated_deps {
            println!("  {} {}:{}", "→".cyan(), dep.file.display(), dep.line);
        }
    }

    if remaining && !from_symbols && config.remove_deprecated_deps {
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
