use anyhow::Result;
use colored::Colorize;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::config::Config;
use crate::core::app_icons::IconEntry;
use crate::core::fetcher::Fetcher;
use crate::core::font::{self, install_font_to_project, CodepointIndex};
use crate::core::scanner::IconUsage;
use crate::core::symbols::{IconStyle, OutputMode, SymbolIndex};

pub fn load_codepoints() -> Result<CodepointIndex> {
    let path = font::codepoints_cache_path()?;
    if path.exists() {
        return Ok(CodepointIndex::from_codepoints_content(&fs::read_to_string(&path)?));
    }
    let index_path = crate::core::symbols::SymbolIndex::cache_path()?;
    if index_path.exists() {
        let index: SymbolIndex = serde_json::from_str(&fs::read_to_string(&index_path)?)?;
        let mut icons = std::collections::HashMap::new();
        for icon in index.icons {
            if !icon.codepoint.is_empty() {
                icons.insert(icon.name.clone(), icon.codepoint);
            }
        }
        return Ok(CodepointIndex { icons });
    }
    Ok(CodepointIndex::default())
}

pub fn install_for_usages(
    config: &Config,
    project: &Path,
    usages: &[IconUsage],
    default_style: IconStyle,
    dry_run: bool,
) -> Result<Vec<IconEntry>> {
    let codepoints = load_codepoints()?;
    let mut entries = Vec::new();
    let mut styles_needed: HashSet<IconStyle> = HashSet::new();
    let mut seen: HashSet<(String, IconStyle, bool)> = HashSet::new();

    for usage in usages {
        if config.ignore_icons.contains(&usage.symbol_name) {
            continue;
        }
        let style = if usage.style == "Default" {
            default_style
        } else {
            usage.icon_style
        };

        let key = (usage.compose_name.clone(), style, usage.filled);
        if !seen.insert(key) {
            continue;
        }

        styles_needed.insert(style);

        let codepoint = codepoints
            .icons
            .get(&usage.symbol_name)
            .cloned()
            .unwrap_or_default();
        let drawable_name = if config.output_mode == OutputMode::Xml {
            Some(config.format_drawable_name(
                &usage.symbol_name,
                style,
                usage.filled,
                config.default_size,
            ))
        } else {
            None
        };

        entries.push(IconEntry {
            compose_name: usage.compose_name.clone(),
            symbol_name: usage.symbol_name.clone(),
            codepoint,
            drawable_name,
            filled: usage.filled,
            style,
        });
    }

    match config.output_mode {
        OutputMode::Font => {
            if dry_run {
                println!(
                    "  {} Would install {} font file(s) to {}",
                    "→".cyan(),
                    styles_needed.len(),
                    config.resolve_font_dir(project).display()
                );
                return Ok(entries);
            }

            let fetcher = Fetcher::new()?;
            let client = fetcher.client();
            font::ensure_all_fonts_cached(client, false)?;

            for style in styles_needed {
                let name = font::project_font_filename(style);
                print!("  {} {} ... ", "→".cyan(), name);
                match install_font_to_project(
                    project,
                    style,
                    config.module.as_deref(),
                    Some(&config.resolve_font_dir(project)),
                ) {
                    Ok(path) => println!("{} {}", "✓".green(), path.display()),
                    Err(e) => println!("{} {}", "✗".red(), e),
                }
            }
        }
        OutputMode::Xml => {
            let fetcher = Fetcher::new()?;
            let drawable_dir = config.resolve_drawable_dir(project);
            for entry in &entries {
                let Some(drawable_name) = &entry.drawable_name else {
                    continue;
                };
                print!("  {} {} ... ", "→".cyan(), drawable_name);
                if dry_run {
                    println!("{}", "(dry-run)".dimmed());
                    continue;
                }
                match fetcher.write_drawable(
                    &drawable_dir,
                    drawable_name,
                    &entry.symbol_name,
                    entry.style,
                    entry.filled,
                    config.default_size,
                ) {
                    Ok(_) => println!("{}", "✓".green()),
                    Err(e) => println!("{} {}", "✗".red(), e),
                }
            }
        }
    }

    Ok(entries)
}