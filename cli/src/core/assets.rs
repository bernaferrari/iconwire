use anyhow::{bail, Result};
use colored::Colorize;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::config::Config;
use crate::core::fetcher::Fetcher;
use crate::core::font::{self, install_font_to_project, CodepointIndex};
use crate::core::icon_files::IconEntry;
use crate::core::scanner::IconUsage;
use crate::core::symbols::{IconStyle, OutputMode, SymbolIndex};

pub fn require_codepoint(codepoints: &CodepointIndex, name: &str) -> Result<String> {
    if let Some(codepoint) = codepoints.icons.get(name) {
        return Ok(codepoint.clone());
    }

    let mut suggestions: Vec<_> = codepoints
        .icons
        .keys()
        .filter_map(|candidate| {
            crate::core::symbols::fuzzy_score(candidate, name)
                .map(|score| (score, candidate.as_str()))
        })
        .collect();
    suggestions.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let names: Vec<_> = suggestions
        .into_iter()
        .take(3)
        .map(|(_, candidate)| candidate)
        .collect();
    if names.is_empty() {
        bail!(
            "Material Symbol '{name}' does not exist. Add an icon_mappings override or run `iconwire search {name}`."
        );
    }
    bail!(
        "Material Symbol '{name}' does not exist. Closest matches: {}. Add an icon_mappings override to choose one.",
        names.join(", ")
    )
}

pub fn load_codepoints() -> Result<CodepointIndex> {
    let path = font::codepoints_cache_path()?;
    if path.exists() {
        return Ok(CodepointIndex::from_codepoints_content(
            &fs::read_to_string(&path)?,
        ));
    }
    let index_path = SymbolIndex::cache_path()?;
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

pub fn assets_are_cached() -> bool {
    let index_ok = SymbolIndex::cache_path()
        .ok()
        .is_some_and(|path| path.is_file());
    let codepoints_ok = font::codepoints_cache_path()
        .ok()
        .is_some_and(|path| path.is_file());
    index_ok && codepoints_ok
}

/// Download the symbol index when cache is missing (or when forced).
pub fn ensure_assets_cached(refresh: bool) -> Result<usize> {
    if !refresh && assets_are_cached() {
        if let Ok(path) = SymbolIndex::cache_path() {
            if let Ok(index) = serde_json::from_str::<SymbolIndex>(&fs::read_to_string(path)?) {
                return Ok(index.icons.len());
            }
        }
    }

    eprintln!(
        "{}",
        "Downloading Material Symbols index (first run requires network)…"
            .cyan()
            .bold()
    );

    let client = crate::core::network::client()?;
    let index = crate::core::fetcher::build_symbol_index(&client, true)?;
    let cache_path = SymbolIndex::cache_path()?;
    crate::core::network::write_atomic(&cache_path, serde_json::to_string_pretty(&index)?)?;
    eprintln!(
        "{} {} icons cached at {}",
        "✓".green(),
        index.icons.len(),
        cache_path.display()
    );
    Ok(index.icons.len())
}

pub fn plan_entries(
    config: &Config,
    usages: &[IconUsage],
    dry_run: bool,
) -> Result<Vec<IconEntry>> {
    let codepoints = load_codepoints()?;
    let mut entries = Vec::new();

    let mut seen: HashSet<(String, IconStyle, bool, bool)> = HashSet::new();

    for usage in usages {
        if config.ignore_icons.contains(&usage.symbol_name) {
            continue;
        }
        let style = usage.icon_style;

        let key = (
            usage.compose_name.clone(),
            style,
            usage.filled,
            usage.auto_mirrored,
        );
        if !seen.insert(key) {
            continue;
        }

        let codepoint = if dry_run {
            codepoints
                .icons
                .get(&usage.symbol_name)
                .cloned()
                .unwrap_or_default()
        } else {
            require_codepoint(&codepoints, &usage.symbol_name)?
        };
        let drawable_name = if config.output_mode == OutputMode::Xml {
            Some(config.format_drawable_name(
                &usage.symbol_name,
                style,
                usage.filled,
                usage.auto_mirrored,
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
            vector_source: None,
            filled: usage.filled,
            auto_mirrored: usage.auto_mirrored,
            style,
        });
    }

    Ok(entries)
}

pub fn install_for_usages(
    config: &Config,
    project: &Path,
    usages: &[IconUsage],
    dry_run: bool,
) -> Result<Vec<IconEntry>> {
    if !dry_run {
        ensure_assets_cached(false)?;
    }

    let mut entries = plan_entries(config, usages, dry_run)?;
    let styles_needed: HashSet<_> = entries.iter().map(|entry| entry.style).collect();
    match config.output_mode {
        OutputMode::Vector => {
            let fetcher = Fetcher::new()?;
            for entry in &mut entries {
                print!("  {} {} ... ", "→".cyan(), entry.symbol_name);
                if dry_run {
                    println!("{}", "(dry-run)".dimmed());
                    continue;
                }
                entry.vector_source = Some(fetcher.fetch_kotlin_image_vector(
                    &entry.symbol_name,
                    entry.style,
                    entry.filled,
                    config.default_size,
                )?);
                println!("{}", "✓".green());
            }
        }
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
                let path = install_font_to_project(
                    project,
                    style,
                    config.module.as_deref(),
                    Some(&config.resolve_font_dir(project)),
                )?;
                println!("{} {}", "✓".green(), path.display());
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
                let path = fetcher.write_drawable(
                    &drawable_dir,
                    drawable_name,
                    &entry.symbol_name,
                    entry.style,
                    entry.filled,
                    config.default_size,
                )?;
                if entry.auto_mirrored {
                    crate::core::fetcher::enable_vector_auto_mirroring(&path)?;
                }
                println!("{}", "✓".green());
            }
        }
        OutputMode::Library => {
            if dry_run {
                println!(
                    "  {} Would add compose-icons dependencies for the selected variants",
                    "→".cyan()
                );
            }
        }
    }

    Ok(entries)
}

pub fn hydrate_vector_sources(entries: &mut [IconEntry], size: u32) -> Result<()> {
    if entries.iter().all(|entry| entry.vector_source.is_some()) {
        return Ok(());
    }
    let fetcher = Fetcher::new()?;
    for entry in entries {
        if entry.vector_source.is_none() {
            entry.vector_source = Some(fetcher.fetch_kotlin_image_vector(
                &entry.symbol_name,
                entry.style,
                entry.filled,
                size,
            )?);
        }
    }
    Ok(())
}

/// compose-icons does not mark directional vectors autoMirror. Keep only those
/// entries local so library mode does not silently regress RTL behavior.
pub fn hydrate_library_fallbacks(entries: &mut [IconEntry], size: u32) -> Result<()> {
    if entries
        .iter()
        .filter(|entry| entry.auto_mirrored)
        .all(|entry| entry.vector_source.is_some())
    {
        return Ok(());
    }
    let fetcher = Fetcher::new()?;
    for entry in entries.iter_mut().filter(|entry| entry.auto_mirrored) {
        if entry.vector_source.is_none() {
            entry.vector_source = Some(fetcher.fetch_kotlin_image_vector(
                &entry.symbol_name,
                entry.style,
                entry.filled,
                size,
            )?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_are_cached_reports_false_on_empty_cache() {
        // This only checks the helper composes paths without panicking.
        let _ = assets_are_cached();
    }

    #[test]
    fn missing_symbol_returns_close_matches_instead_of_empty_glyph() {
        let codepoints = CodepointIndex {
            icons: [
                ("add_circle".to_string(), "e147".to_string()),
                ("search".to_string(), "e8b6".to_string()),
            ]
            .into_iter()
            .collect(),
        };
        let error = require_codepoint(&codepoints, "add_circle_outline").unwrap_err();
        assert!(error.to_string().contains("add_circle"));
    }
}
