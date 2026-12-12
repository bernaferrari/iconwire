use anyhow::{bail, Result};
use colored::Colorize;
use std::collections::HashSet;
use std::io::{self, Write};

use crate::config::Config;
use crate::core::assets::load_codepoints;
use crate::core::git::ensure_git_clean;
use crate::core::icon_files::asset_compose_name;
use crate::core::package_detect::detect_package;
use crate::core::scanner::IconUsage;
use crate::core::symbols::OutputMode;
use crate::core::wiring::{FileChange, WiringEngine};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyOptions {
    pub dry_run: bool,
    pub interactive: bool,
    pub force: bool,
    pub auto_yes: bool,
}

/// Run the mutation safety gate before any assets or generated source are written.
pub fn preflight_apply(project: &std::path::Path, options: ApplyOptions) -> Result<()> {
    ensure_git_clean(project, options.force, options.dry_run, options.auto_yes)
}

/// Ask once before applying (non-interactive, non-force).
pub fn confirm_bulk(count: usize, options: ApplyOptions) -> Result<bool> {
    if options.dry_run || options.force || options.auto_yes || options.interactive {
        return Ok(true);
    }

    print!("Apply {} replacement(s) across the project? [y/N] ", count);
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().eq_ignore_ascii_case("y"))
}

/// Resolve the approved set before installing assets or changing project files.
pub fn select_usages(
    usages: Vec<IconUsage>,
    config: &Config,
    options: ApplyOptions,
) -> Result<Vec<IconUsage>> {
    if options.dry_run {
        return Ok(usages);
    }
    if options.interactive {
        let approved = interactive_select(
            &usages,
            config.generate_icon_files,
            config.output_mode,
            config.prefer_compose,
        )?;
        return Ok(usages
            .into_iter()
            .filter(|usage| approved.contains(&usage.match_text))
            .collect());
    }
    if confirm_bulk(usages.len(), options)? {
        Ok(usages)
    } else {
        Ok(Vec::new())
    }
}

/// Interactive per-icon selection. Returns match_text keys to apply.
pub fn interactive_select(
    usages: &[IconUsage],
    use_icon_files: bool,
    output_mode: OutputMode,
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
        "Interactive mode — review each icon replacement:"
            .cyan()
            .bold()
    );

    for (match_text, group) in &groups {
        if apply_all {
            approved.insert(match_text.clone());
            continue;
        }

        let first = group[0];
        let replacement = if use_icon_files {
            let property = asset_compose_name(
                &first.compose_name,
                first.icon_style,
                first.filled,
                first.auto_mirrored,
                output_mode,
            );
            if output_mode == OutputMode::Font {
                let mut args = Vec::new();
                if first.filled {
                    args.push("filled = true");
                }
                if first.auto_mirrored {
                    args.push("autoMirrored = true");
                }
                format!("{property}Icon({})", args.join(", "))
            } else {
                property
            }
        } else if output_mode == OutputMode::Font && prefer_compose {
            "MaterialSymbol(...)".to_string()
        } else {
            format!("painterResource(R.drawable.{})", first.suggested_drawable)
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
            if io::stdin().read_line(&mut input)? == 0 {
                return Ok(approved);
            }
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

pub fn plan_wiring(
    project: &std::path::Path,
    config: &Config,
    usages: &[IconUsage],
    use_icon_files: bool,
    output_mode: OutputMode,
    filter: Option<&HashSet<String>>,
) -> Result<Vec<FileChange>> {
    if matches!(output_mode, OutputMode::Vector | OutputMode::Library) && !use_icon_files {
        bail!("Vector and library modes require generate_icon_files = true so migrated calls have an ImageVector to reference");
    }
    let codepoints = load_codepoints()?.icons;
    let icons_package = if use_icon_files {
        detect_package(project, config)
    } else {
        None
    };
    let engine = WiringEngine::from_usages(
        usages,
        use_icon_files,
        output_mode,
        config.prefer_compose,
        &codepoints,
        icons_package,
    );
    let files: Vec<_> = usages
        .iter()
        .map(|u| u.file.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    engine.preview_all(&files, filter)
}

pub fn finish_wiring(changes: &[FileChange], dry_run: bool) -> Result<()> {
    print_file_changes(changes, dry_run);
    if !dry_run {
        for change in changes {
            anyhow::ensure!(
                std::fs::read_to_string(&change.path)? == change.original_content,
                "{} changed after preview. Rescan before applying.",
                change.path.display()
            );
        }
        for change in changes {
            crate::core::files::write_project_file(&change.path, &change.new_content)?;
        }
    }
    Ok(())
}

pub fn apply_wiring(
    project: &std::path::Path,
    config: &Config,
    usages: &[IconUsage],
    use_icon_files: bool,
    output_mode: OutputMode,
    options: ApplyOptions,
    filter: Option<&HashSet<String>>,
) -> Result<Vec<FileChange>> {
    let active_filter = if options.interactive {
        let approved =
            interactive_select(usages, use_icon_files, output_mode, config.prefer_compose)?;
        if approved.is_empty() {
            println!("{}", "No icons approved — nothing to do.".yellow());
            return Ok(vec![]);
        }
        Some(approved)
    } else {
        filter.cloned()
    };

    let changes = plan_wiring(
        project,
        config,
        usages,
        use_icon_files,
        output_mode,
        active_filter.as_ref(),
    )?;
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

    finish_wiring(&changes, options.dry_run)?;
    Ok(changes)
}
