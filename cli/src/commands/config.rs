use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

use crate::config::Config;

pub fn run(project: PathBuf, export: Option<PathBuf>) -> Result<()> {
    let config = Config::load(&project)?;

    if let Some(path) = export {
        let json = serde_json::to_string_pretty(&config)?;
        std::fs::write(&path, json)?;
        println!("{} {}", "Exported config to".green(), path.display());
    } else {
        let json = serde_json::to_string_pretty(&config)?;
        println!("{json}");
    }

    Ok(())
}
