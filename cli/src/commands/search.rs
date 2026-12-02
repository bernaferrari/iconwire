use anyhow::Result;
use colored::Colorize;

use crate::core::symbols::SymbolIndex;

pub fn run(query: String, limit: usize, json: bool) -> Result<()> {
    crate::core::assets::ensure_assets_cached(false)?;
    let path = SymbolIndex::cache_path()?;
    let index: SymbolIndex = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let results = index.search(&query, limit);

    if json {
        println!("{}", serde_json::to_string_pretty(&results)?);
        return Ok(());
    }

    if results.is_empty() {
        println!(
            "{} No close Material Symbol matches for '{query}'.",
            "×".yellow()
        );
        return Ok(());
    }

    println!("{}", format!("Matches for '{query}':").cyan().bold());
    for result in results {
        println!(
            "  {:<32} {:<12} {}",
            result.icon.name,
            result.match_kind.dimmed(),
            result.score
        );
    }
    Ok(())
}
