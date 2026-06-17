use anyhow::{bail, Result};
use colored::Colorize;
use std::collections::HashSet;
use std::path::PathBuf;

use crate::config::Config;
use crate::core::app_icons::{generate_app_icons, merge_icon_entries};
use crate::core::apply::{apply_wiring, ApplyOptions};
use crate::core::assets::install_for_usages;
use crate::core::fetcher::Fetcher;
use crate::core::package_detect::detect_package;
use crate::core::scanner::{filter_usages, Scanner};
use crate::core::symbols::{IconStyle, OutputMode};

pub struct ReplaceOptions {
    pub dry_run: bool,
    pub interactive: bool,
    pub force: bool,
    pub auto_yes: bool,
    pub import: bool,
    pub default_style: IconStyle,
}

pub fn run(icons: Vec<String>, all: bool, project: PathBuf, options: ReplaceOptions) -> Result<()> {
    let apply_options = ApplyOptions {
        dry_run: options.dry_run,
        interactive: options.interactive,
        force: options.force,
        auto_yes: options.auto_yes,
    };

    if options.dry_run {
        println!("{}", "DRY RUN — no files will be modified".yellow().bold());
    }
    if options.interactive {
        println!("{}", "INTERACTIVE — approve each icon replacement".cyan().bold());
    }

    let config = Config::load(&project)?;
    let scanner = Scanner::new()?;
    let report = scanner.scan(&project, &config)?;

    let usages = if all {
        report.usages.clone()
    } else if icons.is_empty() {
        bail!("Specify icon name(s) or pass --all to replace every deprecated icon usage")
    } else {
        filter_usages(&report.usages, &icons)
    };

    if usages.is_empty() {
        println!("{}", "No matching Icons.* usages found.".yellow());
        return Ok(());
    }

    let unique: HashSet<_> = usages.iter().map(|u| u.match_text.clone()).collect();
    println!(
        "  {} occurrence(s) across {} icon reference(s) in {} file(s)",
        usages.len(),
        unique.len(),
        usages.iter().map(|u| &u.file).collect::<HashSet<_>>().len()
    );

    if options.import {
        let fetcher = Fetcher::new()?;
        crate::core::fetcher::build_symbol_index(fetcher.client(), false)?;
        let label = if config.output_mode == OutputMode::Font {
            "Installing Material Symbols font"
        } else {
            "Downloading VectorDrawable XMLs"
        };
        println!("\n{}...", label.bold());
        let entries = install_for_usages(
            &config,
            &project,
            &usages,
            options.default_style,
            options.dry_run,
        )?;
        if config.generate_app_icons && !entries.is_empty() && !options.dry_run {
            let app_icons_path = config.resolve_app_icons_path(&project);
            let package = detect_package(&project, &config);
            let merged = merge_icon_entries(&app_icons_path, &entries);
            generate_app_icons(
                &app_icons_path,
                package.as_deref(),
                &merged,
                config.output_mode == OutputMode::Font,
                false,
            )?;
            println!("  {} {}", "✓".green(), app_icons_path.display());
        }
    }

    println!("\n{}", "Code replacements:".bold());
    let font_mode = config.output_mode == OutputMode::Font;
    let changes = apply_wiring(
        &project,
        &config,
        &usages,
        config.generate_app_icons,
        font_mode,
        apply_options,
        None,
    )?;

    let summary = if options.dry_run {
        "preview complete (dry-run)".yellow().to_string()
    } else if changes.is_empty() {
        "nothing applied".yellow().to_string()
    } else {
        format!("{} file(s) updated", changes.len()).green().to_string()
    };

    println!("\n{} Replace {}.", "Done.".bold(), summary);
    Ok(())
}