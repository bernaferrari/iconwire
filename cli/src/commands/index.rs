use anyhow::Result;
use colored::Colorize;
use std::fs;
use std::path::PathBuf;

use crate::core::fetcher::build_symbol_index;
use crate::core::symbols::{SymbolIndex, USER_AGENT};

pub fn run(refresh: bool, output: Option<PathBuf>) -> Result<()> {
    let cache_path = SymbolIndex::cache_path()?;

    if !refresh && cache_path.exists() {
        let content = fs::read_to_string(&cache_path)?;
        let index: SymbolIndex = serde_json::from_str(&content)?;
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .build()?;
        crate::core::font::ensure_all_fonts_cached(&client, false)?;
        println!(
            "{} {} icons from cached font codepoints",
            "Index:".cyan().bold(),
            index.icons.len()
        );
        if let Some(out) = output {
            fs::copy(&cache_path, &out)?;
            println!("{} {}", "Copied to".green(), out.display());
        }
        return Ok(());
    }

    println!(
        "{}",
        "Downloading Material Symbols codepoints + preview fonts..."
            .cyan()
            .bold()
    );

    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .build()?;

    let index = build_symbol_index(&client, true)?;
    crate::core::font::ensure_all_fonts_cached(&client, true)?;

    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&index)?;
    fs::write(&cache_path, &json)?;

    println!(
        "{} {} icons indexed from 1 codepoints file → {}",
        "✓".green(),
        index.icons.len(),
        cache_path.display()
    );
    println!(
        "{} Preview fonts cached in {} (3 styles)",
        "✓".green(),
        crate::core::font::cache_dir()?.display()
    );
    if let Some(out) = output {
        fs::write(&out, &json)?;
        println!("{} {}", "Also written to".green(), out.display());
    }

    Ok(())
}
