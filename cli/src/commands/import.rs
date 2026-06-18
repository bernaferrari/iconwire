use anyhow::{bail, Result};
use colored::Colorize;
use std::path::PathBuf;

use crate::config::Config;
use crate::core::app_icons::{generate_app_icons, IconEntry};
use crate::core::assets::load_codepoints;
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
    pub no_app_icons: bool,
}

pub fn run(icons: Vec<String>, project: PathBuf, options: ImportOptions) -> Result<()> {
    let mut config = Config::load(&project)?;
    if options.xml_mode {
        config.output_mode = OutputMode::Xml;
    }
    if icons.is_empty() && config.output_mode == OutputMode::Xml {
        bail!("Specify at least one icon name to import in XML mode");
    }
    if options.no_app_icons {
        config.generate_app_icons = false;
    }

    let fetcher = Fetcher::new()?;
    crate::core::fetcher::build_symbol_index(fetcher.client(), false)?;
    let codepoints = load_codepoints()?;
    let drawable_dir = options
        .drawable_dir
        .unwrap_or_else(|| config.resolve_drawable_dir(&project));

    if config.output_mode == OutputMode::Font {
        println!(
            "{} Material Symbols font → {}",
            "Installing".cyan().bold(),
            config.resolve_font_dir(&project).display()
        );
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
    } else {
        println!(
            "{} {} icon(s) → {}",
            "Importing XML".cyan().bold(),
            icons.len(),
            drawable_dir.display()
        );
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
        let codepoint = codepoints.icons.get(&symbol_name).cloned().unwrap_or_default();

        if config.output_mode == OutputMode::Xml {
            let drawable_name = config.format_drawable_name(
                &symbol_name,
                options.style,
                options.filled,
                options.size,
            );
            print!("  {} {} ... ", "→".cyan(), drawable_name);
            fetcher.write_drawable(
                &drawable_dir,
                &drawable_name,
                &symbol_name,
                options.style,
                options.filled,
                options.size,
            )?;
            println!("{}", "✓".green());
            icon_entries.push(IconEntry {
                compose_name,
                symbol_name,
                codepoint,
                drawable_name: Some(drawable_name),
                filled: options.filled,
                style: options.style,
            });
        } else {
            icon_entries.push(IconEntry {
                compose_name,
                symbol_name,
                codepoint,
                drawable_name: None,
                filled: options.filled,
                style: options.style,
            });
        }
    }

    if config.generate_app_icons && !icon_entries.is_empty() {
        let app_icons_path = config.resolve_app_icons_path(&project);
        let package = detect_package(&project, &config);
        generate_app_icons(
            &app_icons_path,
            package.as_deref(),
            &icon_entries,
            config.output_mode == OutputMode::Font,
            false,
        )?;
        println!("  {} {}", "✓".green(), app_icons_path.display());
    }

    println!("\n{} Done.", "✓".green().bold());
    Ok(())
}