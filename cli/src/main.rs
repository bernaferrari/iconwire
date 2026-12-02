use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "iconwire",
    about = "Use Material Symbols in Compose and Flutter projects",
    version,
    long_about = "Scan Android/Compose projects for deprecated material-icons-* usage,\n\
                  generate local Compose ImageVectors (or XML/library/font alternatives),\n\
                  or use the flutter commands for resolved Dart migration to const vector icons."
)]
struct Args {
    #[command(subcommand)]
    command: iconwire::cli::Command,
}

fn main() -> Result<()> {
    let args = Args::parse();
    iconwire::commands::run(args.command)
}
