use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

use crate::config::Config;
use crate::core::app_icons::{generate_app_icons, merge_icon_entries};
use crate::core::apply::{apply_wiring, ApplyOptions};
use crate::core::assets::install_for_usages;
use crate::core::fetcher::Fetcher;
use crate::core::gradle;
use crate::core::package_detect::detect_package;
use crate::core::scanner::Scanner;
use crate::core::symbols::{IconStyle, OutputMode};

pub fn run(
    project: PathBuf,
    dry_run: bool,
    interactive: bool,
    force: bool,
    auto_yes: bool,
    default_style: IconStyle,
) -> Result<()> {
    let options = ApplyOptions {
        dry_run,
        interactive,
        force,
        auto_yes,
    };

    if dry_run {
        println!("{}", "DRY RUN — no files will be modified".yellow().bold());
    }
    if interactive {
        println!("{}", "INTERACTIVE — approve each icon replacement".cyan().bold());
    }

    crate::core::assets::ensure_assets_cached(false)?;
    println!("{}", "🚀 Starting iconwire migration...".cyan().bold());

    let config = Config::load(&project)?;
    let scanner = Scanner::new()?;
    let report = scanner.scan(&project, &config)?;

    if report.usages.is_empty() {
        println!("{}", "No deprecated Icons.* usages found. Nothing to migrate.".green());
        return Ok(());
    }

    println!(
        "  Found {} usages of {} unique icons",
        report.usages.len(),
        report.unique_icons.len()
    );

    let fetcher = Fetcher::new()?;
    crate::core::fetcher::build_symbol_index(fetcher.client(), false)?;

    let step1 = if config.output_mode == OutputMode::Font {
        "Installing Material Symbols font"
    } else {
        "Downloading VectorDrawable XMLs"
    };
    println!("\n{}: {step1}...", "Step 1".bold());
    let icon_entries = install_for_usages(&config, &project, &report.usages, default_style, dry_run)?;

    if config.generate_app_icons && !icon_entries.is_empty() {
        println!("\n{}", "Step 2: Generating AppIcons.kt...".bold());
        let app_icons_path = config.resolve_app_icons_path(&project);
        let package = detect_package(&project, &config);
        let merged = merge_icon_entries(&app_icons_path, &icon_entries);
        let use_font = config.output_mode == OutputMode::Font;
        generate_app_icons(
            &app_icons_path,
            package.as_deref(),
            &merged,
            use_font,
            dry_run,
        )?;
        println!("  {} {}", "✓".green(), app_icons_path.display());
    }

    println!("\n{}", "Step 3: Wiring code replacements...".bold());
    let font_mode = config.output_mode == OutputMode::Font;
    apply_wiring(
        &project,
        &config,
        &report.usages,
        config.generate_app_icons,
        font_mode,
        options,
        None,
    )?;

    if config.remove_deprecated_deps && !report.deprecated_deps.is_empty() && !dry_run {
        println!("\n{}", "Step 4: Removing deprecated dependencies...".bold());
        for dep in &report.deprecated_deps {
            let modified_files = gradle::remove_deprecated_dep(&project, &dep.coordinate, false)?;
            for f in modified_files {
                println!("  {} {}", "✓".green(), f.display());
            }
        }
    } else if config.remove_deprecated_deps && !report.deprecated_deps.is_empty() && dry_run {
        println!("\n{}", "Step 4: Would remove deprecated dependencies:".bold());
        for dep in &report.deprecated_deps {
            println!("  {} {}:{}", "→".cyan(), dep.file.display(), dep.line);
        }
    }

    println!(
        "\n🎉 Migration {}.",
        if dry_run {
            "preview complete (dry-run)".yellow().to_string()
        } else {
            "complete!".green().bold().to_string()
        }
    );

    if !dry_run {
        println!(
            "\n{}",
            "Next: Review changes and run your build.".dimmed()
        );
    }

    Ok(())
}