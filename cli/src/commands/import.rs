use anyhow::{bail, Result};
use colored::Colorize;
use std::path::PathBuf;

use crate::config::Config;
use crate::core::app_icons::{generate_app_icons, merge_icon_entries, IconEntry};
use crate::core::assets::{
    hydrate_library_fallbacks, hydrate_vector_sources, load_codepoints, require_codepoint,
};
use crate::core::fetcher::Fetcher;
use crate::core::font::{self, install_font_to_project};
use crate::core::package_detect::detect_package;
use crate::core::symbols::{validate_icon_name, IconStyle, OutputMode};

pub struct ImportOptions {
    pub style: IconStyle,
    pub filled: bool,
    pub size: u32,
    pub drawable_dir: Option<PathBuf>,
    pub xml_mode: bool,
    pub font_mode: bool,
    pub vector_mode: bool,
    pub library_mode: bool,
    pub no_app_icons: bool,
    pub dry_run: bool,
    pub auto_yes: bool,
    pub force: bool,
}

pub fn run(icons: Vec<String>, project: PathBuf, options: ImportOptions) -> Result<()> {
    let mut config = Config::load(&project)?;
    if options.library_mode {
        config.output_mode = OutputMode::Library;
    } else if options.vector_mode {
        config.output_mode = OutputMode::Vector;
    } else if options.xml_mode {
        config.output_mode = OutputMode::Xml;
    } else if options.font_mode {
        config.output_mode = OutputMode::Font;
    }
    if icons.is_empty() && config.output_mode != OutputMode::Font {
        bail!("Specify at least one icon name to import in vector or XML mode");
    }
    if options.no_app_icons {
        config.generate_app_icons = false;
    }
    if matches!(config.output_mode, OutputMode::Vector | OutputMode::Library)
        && !config.generate_app_icons
    {
        bail!("Vector and library modes require AppIcons.kt generation; remove --no-app-icons or choose --xml/--font");
    }

    if config.generate_app_icons && !icons.is_empty() {
        crate::core::app_icons::check_generation_target(
            &config.resolve_app_icons_path(&project),
            config.output_mode,
        )?;
    }

    if config.output_mode == OutputMode::Library {
        crate::core::gradle::sync_compose_icons_dependencies(&project, &config, &[], true, true)?;
    }

    let apply_options = crate::core::apply::ApplyOptions {
        dry_run: options.dry_run,
        auto_yes: options.auto_yes,
        force: options.force,
        interactive: false,
    };
    crate::core::apply::preflight_apply(&project, apply_options)?;
    if !crate::core::apply::confirm_bulk(icons.len(), apply_options)? {
        println!("Aborted.");
        return Ok(());
    }
    let fetcher = Fetcher::new()?;
    if !options.dry_run {
        crate::core::fetcher::build_symbol_index(fetcher.client(), false)?;
    }
    let codepoints = load_codepoints()?;
    for icon_input in &icons {
        let symbol_name = config.resolve_symbol_name(icon_input);
        validate_icon_name(&symbol_name)?;
        if !options.dry_run {
            require_codepoint(&codepoints, &symbol_name)?;
        }
    }
    let drawable_dir = options
        .drawable_dir
        .unwrap_or_else(|| config.resolve_drawable_dir(&project));

    match config.output_mode {
        OutputMode::Vector => println!(
            "{} {} Compose ImageVector(s)",
            "Importing".cyan().bold(),
            icons.len()
        ),
        OutputMode::Font => {
            println!(
                "{} Material Symbols font → {}",
                "Installing".cyan().bold(),
                config.resolve_font_dir(&project).display()
            );
            if options.dry_run {
                println!("Would install font");
            } else {
                font::ensure_all_fonts_cached(fetcher.client(), false)?;
                print!(
                    "  {} {} ... ",
                    "→".cyan(),
                    crate::core::font::project_font_filename(options.style)
                );
                install_font_to_project(
                    &project,
                    options.style,
                    config.module.as_deref(),
                    Some(&config.resolve_font_dir(&project)),
                )?;
                println!("{}", "✓".green());
            }
        }
        OutputMode::Xml => println!(
            "{} {} icon(s) → {}",
            "Importing XML".cyan().bold(),
            icons.len(),
            drawable_dir.display()
        ),
        OutputMode::Library => println!(
            "{} {} icon(s) from compose-icons",
            "Selecting".cyan().bold(),
            icons.len()
        ),
    }

    let mut icon_entries = Vec::new();
    for icon_input in &icons {
        let symbol_name = config.resolve_symbol_name(icon_input);
        validate_icon_name(&symbol_name)?;
        let compose_name = symbol_name
            .split('_')
            .map(|p| {
                let mut c = p.chars();
                match c.next() {
                    None => String::new(),
                    Some(ch) => ch.to_uppercase().chain(c).collect(),
                }
            })
            .collect::<String>();
        let codepoint = if options.dry_run {
            codepoints
                .icons
                .get(&symbol_name)
                .cloned()
                .unwrap_or_default()
        } else {
            require_codepoint(&codepoints, &symbol_name)?
        };

        let (drawable_name, vector_source) = match config.output_mode {
            OutputMode::Vector => {
                print!("  {} {} ... ", "→".cyan(), symbol_name);
                let source = if options.dry_run {
                    None
                } else {
                    Some(fetcher.fetch_kotlin_image_vector(
                        &symbol_name,
                        options.style,
                        options.filled,
                        options.size,
                    )?)
                };
                println!("{}", "✓".green());
                (None, source)
            }
            OutputMode::Font => (None, None),
            OutputMode::Xml => {
                let drawable_name = config.format_drawable_name(
                    &symbol_name,
                    options.style,
                    options.filled,
                    false,
                    options.size,
                );
                print!("  {} {} ... ", "→".cyan(), drawable_name);
                if !options.dry_run {
                    fetcher.write_drawable(
                        &drawable_dir,
                        &drawable_name,
                        &symbol_name,
                        options.style,
                        options.filled,
                        options.size,
                    )?;
                }
                println!("{}", "✓".green());
                (Some(drawable_name), None)
            }
            OutputMode::Library => (None, None),
        };
        icon_entries.push(IconEntry {
            compose_name,
            symbol_name,
            codepoint,
            drawable_name,
            vector_source,
            filled: options.filled,
            auto_mirrored: false,
            style: options.style,
        });
    }

    let mut merged = merge_icon_entries(&config.resolve_app_icons_path(&project), &icon_entries);
    if config.generate_app_icons && !icon_entries.is_empty() {
        let app_icons_path = config.resolve_app_icons_path(&project);
        let package = detect_package(&project, &config);
        if config.output_mode == OutputMode::Vector && !options.dry_run {
            hydrate_vector_sources(&mut merged, options.size)?;
        } else if config.output_mode == OutputMode::Library && !options.dry_run {
            hydrate_library_fallbacks(&mut merged, options.size)?;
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

    if !config.generate_app_icons || icon_entries.is_empty() {
        return Ok(());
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

    println!("\n{} Done.", "✓".green().bold());
    Ok(())
}
