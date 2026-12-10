use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "iconwire",
    about = "Use Material Symbols in Compose and Flutter projects",
    version,
    long_about = "Import Material Symbols and migrate icon references in Flutter and Compose.\n\
                  Run from the project root or pass --project. IconWire detects Flutter from pubspec.yaml."
)]
struct Args {
    /// Never touch the network; use only cached downloads (also ICONWIRE_OFFLINE=1)
    #[arg(long, global = true)]
    offline: bool,
    #[command(subcommand)]
    command: iconwire::cli::Command,
}

fn main() -> Result<()> {
    let args = Args::parse();
    iconwire::core::network::set_offline(args.offline);
    iconwire::commands::run(args.command)
}
