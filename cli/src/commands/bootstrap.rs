use anyhow::Result;
use colored::Colorize;

use crate::core::assets::{assets_are_cached, ensure_assets_cached};

pub fn run(refresh: bool) -> Result<()> {
    if !refresh && assets_are_cached() {
        let count = ensure_assets_cached(false)?;
        println!(
            "{} {} icons already cached",
            "✓".green(),
            count
        );
        return Ok(());
    }

    let count = ensure_assets_cached(refresh)?;
    println!(
        "{} Bootstrap complete — {} Material Symbols ready",
        "✓".green().bold(),
        count
    );
    Ok(())
}