mod bootstrap;
mod cleanup;
mod config;
mod import;
mod index;
mod migrate;
mod replace;
mod scan;

use anyhow::Result;

use crate::cli::Command;

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Scan {
            project,
            module,
            export,
            json,
        } => scan::run(project, module, export, json),
        Command::Import {
            icons,
            project,
            style,
            filled,
            size,
            drawable_dir,
            xml,
            no_app_icons,
        } => import::run(
            icons,
            project,
            import::ImportOptions {
                style,
                filled,
                size,
                drawable_dir,
                xml_mode: xml,
                no_app_icons,
            },
        ),
        Command::Replace {
            icons,
            all,
            project,
            dry_run,
            interactive,
            force,
            auto_yes,
            import,
            default_style,
        } => replace::run(
            icons,
            all,
            project,
            replace::ReplaceOptions {
                dry_run,
                interactive,
                force,
                auto_yes,
                import,
                default_style,
            },
        ),
        Command::Migrate {
            project,
            dry_run,
            interactive,
            force,
            auto_yes,
            default_style,
        } => migrate::run(project, dry_run, interactive, force, auto_yes, default_style),
        Command::Index { refresh, output } => index::run(refresh, output),
        Command::Bootstrap { refresh } => bootstrap::run(refresh),
        Command::Config { project, export } => config::run(project, export),
        Command::Cleanup { project, apply } => cleanup::run(project, apply),
    }
}