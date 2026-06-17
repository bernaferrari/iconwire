mod cli;
mod commands;
mod config;
mod core;

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "iconwire",
    about = "Migrate deprecated Material Icons to local Material Symbols",
    version,
    long_about = "Scan Android/Compose projects for deprecated material-icons-* usage,\n\
                  download official Material Symbols VectorDrawables from Google,\n\
                  and wire them into your codebase with AppIcons generation."
)]
struct Args {
    #[command(subcommand)]
    command: cli::Command,
}

fn main() -> Result<()> {
    let args = Args::parse();
    commands::run(args.command)
}