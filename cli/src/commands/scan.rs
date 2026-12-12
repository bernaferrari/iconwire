use anyhow::Result;
use colored::Colorize;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::config::Config;
use crate::core::scanner::{group_usages_by_icon, Scanner};

pub fn run(
    project: PathBuf,
    module: Option<String>,
    export: Option<PathBuf>,
    json: bool,
) -> Result<()> {
    let mut config = Config::load(&project)?;
    if let Some(m) = module {
        config.module = Some(m);
    }

    let scanner = Scanner::new()?;
    let report = scanner.scan(&project, &config)?;
    report.print_warnings();

    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        if let Some(export_path) = export {
            std::fs::write(&export_path, serde_json::to_string_pretty(&report)?)?;
        }
        return Ok(());
    }

    println!(
        "{}",
        "🔍 Scanning project for deprecated icon usage..."
            .cyan()
            .bold()
    );

    if !report.deprecated_deps.is_empty() {
        println!("\n{}", "Deprecated dependencies found:".yellow().bold());
        for dep in &report.deprecated_deps {
            println!("  {} {}:{}", "⚠".yellow(), dep.file.display(), dep.line);
            println!("    {}", dep.coordinate.dimmed());
        }
    } else {
        println!("{}", "  No deprecated icon dependencies found.".green());
    }

    if !report.out_of_scope_deprecated_deps.is_empty() {
        println!(
            "
Elsewhere in the project (outside this module's migration):"
        );
        for dep in &report.out_of_scope_deprecated_deps {
            println!("  {}:{} {}", dep.file.display(), dep.line, dep.detail);
        }
    }

    let two_tone_count = report
        .usages
        .iter()
        .filter(|u| u.style == "TwoTone")
        .count();
    if two_tone_count > 0 {
        println!(
            "\n{} {} TwoTone icon(s) will migrate as outlined (no two-tone font variant).",
            "Note:".yellow().bold(),
            two_tone_count
        );
    }

    if report.usages.is_empty() {
        println!("\n{}", "No Icons.* usages found.".green());
    } else {
        println!(
            "\n{} {} usages across {} unique icons:",
            "Found".bold(),
            report.usages.len(),
            report.unique_icons.len()
        );

        let grouped = group_usages_by_icon(&report.usages);
        println!(
            "\n{:<20} {:<12} {:<8} {:<6} {}",
            "Icon".bold(),
            "Symbol".bold(),
            "Style".bold(),
            "Files".bold(),
            "Suggested Drawable".bold()
        );
        println!("{}", "─".repeat(72));

        let mut keys: Vec<_> = grouped.keys().collect();
        keys.sort();

        for key in keys {
            let usages = &grouped[key];
            let first = usages[0];
            let file_count = usages
                .iter()
                .map(|u| u.file.display().to_string())
                .collect::<std::collections::HashSet<_>>()
                .len();
            let style_label = if first.filled {
                "filled".to_string()
            } else {
                first.icon_style.as_str().to_string()
            };
            println!(
                "{:<20} {:<12} {:<8} {:<6} {}",
                first.compose_name,
                first.symbol_name,
                style_label,
                file_count,
                first.suggested_drawable.dimmed()
            );
        }
    }

    if let Some(export_path) = export {
        let payload = serde_json::to_string_pretty(&report)?;
        std::fs::write(&export_path, &payload)?;
        println!("\n{} {}", "Exported to".green(), export_path.display());
    }

    let _ = io::stdout().flush();
    Ok(())
}
