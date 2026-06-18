use anyhow::Result;
use colored::Colorize;
use std::collections::HashSet;
use std::io::{self, Write};

use crate::config::Config;
use crate::core::assets::load_codepoints;
use crate::core::git::ensure_git_clean;
use crate::core::package_detect::detect_package;
use crate::core::scanner::IconUsage;
use crate::core::wiring::{FileChange, WiringEngine};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyOptions {
    pub dry_run: bool,
    pub interactive: bool,
    pub force: bool,
    pub auto_yes: bool,
}

/// Ask once before applying (non-interactive, non-force).
pub fn confirm_bulk(count: usize, options: ApplyOptions) -> Result<bool> {
    if options.dry_run || options.force || options.auto_yes || options.interactive {
        return Ok(true);
    }

    print!(
        "Apply {} replacement(s) across the project? [y/N] ",
        count
    );
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().eq_ignore_ascii_case("y"))
}

/// Interactive per-icon selection. Returns match_text keys to apply.
pub fn interactive_select(
    usages: &[IconUsage],
    use_app_icons: bool,
    font_mode: bool,
    prefer_compose: bool,
) -> Result<HashSet<String>> {
    use std::collections::BTreeMap;

    let mut groups: BTreeMap<String, Vec<&IconUsage>> = BTreeMap::new();
    for usage in usages {
        groups
            .entry(usage.match_text.clone())
            .or_default()
            .push(usage);
    }

    let mut approved = HashSet::new();
    let mut apply_all = false;

    println!(
        "\n{}",
        "Interactive mode — review each icon replacement:".cyan().bold()
    );

    for (match_text, group) in &groups {
        if apply_all {
            approved.insert(match_text.clone());
            continue;
        }

        let first = group[0];
        let replacement = if use_app_icons {
            if font_mode {
                if first.filled {
                    format!("AppIcons.{}Icon(filled = true)", first.compose_name)
                } else {
                    format!("AppIcons.{}Icon", first.compose_name)
                }
            } else {
                format!("AppIcons.{}", first.compose_name)
            }
        } else if font_mode && prefer_compose {
            "MaterialSymbol(...)".to_string()
        } else {
            format!(
                "painterResource(R.drawable.{})",
                first.suggested_drawable
            )
        };

        println!(
            "\n{} {} → {}",
            "Icon:".bold(),
            match_text.yellow(),
            replacement.green()
        );
        println!("  {} occurrence(s):", group.len());
        for u in group {
            println!("    {}:{}:{}", u.file.display(), u.line, u.column);
        }

        loop {
            print!(
                "{} ",
                "[a]pply  [s]kip  [q]uit  [A]pply all remaining: ".dimmed()
            );
            io::stdout().flush()?;
            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            let trimmed = input.trim();
            if trimmed == "A" || trimmed.eq_ignore_ascii_case("all") {
                apply_all = true;
                approved.insert(match_text.clone());
                break;
            }
            match trimmed.to_lowercase().as_str() {
                "a" => {
                    approved.insert(match_text.clone());
                    break;
                }
                "s" => break,
                "q" => {
                    println!("{}", "Stopped.".yellow());
                    return Ok(approved);
                }
                _ => println!("{}", "Invalid choice.".red()),
            }
        }
    }

    Ok(approved)
}

pub fn print_file_changes(changes: &[FileChange], dry_run: bool) {
    if changes.is_empty() {
        println!("{}", "  No code changes needed.".dimmed());
        return;
    }

    let label = if dry_run { "Preview" } else { "Changes" };
    println!("\n{} {} file(s):", label.bold(), changes.len());

    for change in changes {
        println!("\n  {}", change.path.display().to_string().cyan().bold());
        for occ in &change.occurrences {
            println!(
                "    L{}: {} → {}",
                occ.line,
                occ.old_text.red(),
                occ.new_text.green()
            );
        }
        if change.occurrences.is_empty() {
            println!("    {}", "(modified)".dimmed());
        }
    }
}

pub fn apply_wiring(
    project: &std::path::Path,
    config: &Config,
    usages: &[IconUsage],
    use_app_icons: bool,
    font_mode: bool,
    options: ApplyOptions,
    filter: Option<&HashSet<String>>,
) -> Result<Vec<FileChange>> {
    ensure_git_clean(
        project,
        options.force,
        options.dry_run,
        options.auto_yes,
    )?;

    let codepoints = load_codepoints()?.icons;
    let app_icons_package = if use_app_icons {
        detect_package(project, config)
    } else {
        None
    };
    let engine = WiringEngine::from_usages(
        usages,
        use_app_icons,
        font_mode,
        config.prefer_compose,
        &codepoints,
        app_icons_package,
    );
    let files: Vec<_> = usages
        .iter()
        .map(|u| u.file.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let active_filter = if options.interactive {
        let approved = interactive_select(
            usages,
            use_app_icons,
            font_mode,
            config.prefer_compose,
        )?;
        if approved.is_empty() {
            println!("{}", "No icons approved — nothing to do.".yellow());
            return Ok(vec![]);
        }
        Some(approved)
    } else {
        filter.cloned()
    };

    let filter_ref = active_filter.as_ref();
    let changes = engine.preview_all(&files, filter_ref)?;
    print_file_changes(&changes, options.dry_run);

    if options.dry_run {
        return Ok(changes);
    }

    if changes.is_empty() {
        return Ok(changes);
    }

    if !options.force
        && !options.auto_yes
        && !options.interactive
        && !confirm_bulk(changes.len(), options)?
    {
        println!("{}", "Aborted.".yellow());
        return Ok(vec![]);
    }

    engine.apply_all(&files, false, filter_ref)?;
    Ok(changes)
}