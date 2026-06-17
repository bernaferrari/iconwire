use anyhow::{bail, Context, Result};
use colored::Colorize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct GitStatus {
    pub is_repo: bool,
    pub dirty_files: Vec<String>,
}

impl GitStatus {
    pub fn is_clean(&self) -> bool {
        !self.is_repo || self.dirty_files.is_empty()
    }
}

pub fn check_git_status(project: &Path) -> Result<GitStatus> {
    let output = Command::new("git")
        .args(["-C", &project.display().to_string(), "rev-parse", "--is-inside-work-tree"])
        .output();

    let is_repo = match output {
        Ok(o) if o.status.success() => {
            String::from_utf8_lossy(&o.stdout).trim() == "true"
        }
        _ => false,
    };

    if !is_repo {
        return Ok(GitStatus {
            is_repo: false,
            dirty_files: vec![],
        });
    }

    let status = Command::new("git")
        .args([
            "-C",
            &project.display().to_string(),
            "status",
            "--porcelain",
        ])
        .output()
        .context("Failed to run git status")?;

    let dirty_files: Vec<String> = String::from_utf8_lossy(&status.stdout)
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l[3..].trim().to_string())
        .collect();

    Ok(GitStatus {
        is_repo: true,
        dirty_files,
    })
}

/// Block apply unless the working tree is clean, `--force` is set, or we're in dry-run.
pub fn ensure_git_clean(project: &Path, force: bool, dry_run: bool) -> Result<()> {
    if dry_run || force {
        return Ok(());
    }

    let status = check_git_status(project)?;

    if !status.is_repo {
        println!(
            "{}",
            "⚠ Not a git repository — changes cannot be easily reverted. Consider initializing git first."
                .yellow()
        );
        return Ok(());
    }

    if status.is_clean() {
        println!("{}", "✓ Git working tree is clean".green());
        return Ok(());
    }

    println!(
        "\n{}",
        "✗ Git working tree has uncommitted changes:".red().bold()
    );
    for file in &status.dirty_files {
        println!("  {}", file.dimmed());
    }
    println!(
        "\n{}",
        "Commit or stash your changes before applying, or pass --force to override.".yellow()
    );
    bail!("Aborting to prevent mixing uncommitted work with iconwire changes")
}