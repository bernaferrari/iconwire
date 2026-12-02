use anyhow::{bail, Result};
use colored::Colorize;
use std::collections::HashSet;
use std::path::PathBuf;

use crate::config::Config;
use crate::core::app_icons::{generate_app_icons, merge_icon_entries};
use crate::core::apply::{
    finish_wiring, plan_wiring, preflight_apply, select_usages, ApplyOptions,
};
use crate::core::assets::{hydrate_library_fallbacks, hydrate_vector_sources, install_for_usages};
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
    pub default_style: Option<IconStyle>,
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
        println!(
            "{}",
            "INTERACTIVE — approve each icon replacement".cyan().bold()
        );
    }

    let mut config = Config::load(&project)?;
    if let Some(style) = options.default_style {
        config.default_style = style;
    }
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

    if options.import && config.generate_app_icons {
        crate::core::app_icons::check_generation_target(
            &config.resolve_app_icons_path(&project),
            config.output_mode,
        )?;
    }

    let unique: HashSet<_> = usages.iter().map(|u| u.match_text.clone()).collect();
    println!(
        "  {} occurrence(s) across {} icon reference(s) in {} file(s)",
        usages.len(),
        unique.len(),
        usages.iter().map(|u| &u.file).collect::<HashSet<_>>().len()
    );

    preflight_apply(&project, apply_options)?;
    let usages = select_usages(usages, &config, apply_options)?;
    if usages.is_empty() {
        println!("Aborted: no icons approved.");
        return Ok(());
    }

    if options.import && !options.dry_run {
        let fetcher = Fetcher::new()?;
        crate::core::fetcher::build_symbol_index(fetcher.client(), false)?;
    }
    let changes = plan_wiring(
        &project,
        &config,
        &usages,
        config.generate_app_icons,
        config.output_mode,
        None,
    )?;
    if options.import {
        let label = match config.output_mode {
            OutputMode::Vector => "Downloading Compose ImageVectors",
            OutputMode::Font => "Installing Material Symbols font",
            OutputMode::Xml => "Downloading VectorDrawable XMLs",
            OutputMode::Library => "Selecting compose-icons libraries",
        };
        println!("\n{}...", label.bold());
        if config.output_mode == OutputMode::Library {
            crate::core::gradle::sync_compose_icons_dependencies(
                &project,
                &config,
                &[],
                true,
                true,
            )?;
        }
        let entries = install_for_usages(&config, &project, &usages, options.dry_run)?;
        let mut merged = merge_icon_entries(&config.resolve_app_icons_path(&project), &entries);
        if config.generate_app_icons && !entries.is_empty() {
            let app_icons_path = config.resolve_app_icons_path(&project);
            let package = detect_package(&project, &config);
            if config.output_mode == OutputMode::Vector && !options.dry_run {
                hydrate_vector_sources(&mut merged, config.default_size)?;
            } else if config.output_mode == OutputMode::Library && !options.dry_run {
                hydrate_library_fallbacks(&mut merged, config.default_size)?;
            }
            generate_app_icons(
                &app_icons_path,
                package.as_deref(),
                &merged,
                config.output_mode,
                options.dry_run,
            )?;
            println!("  {} {}", "✓".green(), app_icons_path.display());
        }
        let compose_gradle_files = crate::core::gradle::sync_compose_icons_dependencies(
            &project,
            &config,
            &merged,
            config.output_mode == OutputMode::Library,
            options.dry_run,
        )?;
        for file in compose_gradle_files {
            println!("  {} {}", "✓".green(), file.display());
        }
    }

    println!("\n{}", "Code replacements:".bold());
    finish_wiring(&changes, options.dry_run)?;

    let summary = if options.dry_run {
        "preview complete (dry-run)".yellow().to_string()
    } else if changes.is_empty() {
        "nothing applied".yellow().to_string()
    } else {
        format!("{} file(s) updated", changes.len())
            .green()
            .to_string()
    };

    println!("\n{} Replace {}.", "Done.".bold(), summary);
    Ok(())
}
