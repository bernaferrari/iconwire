mod agent;
mod bootstrap;
mod cleanup;
mod config;
mod flutter;
mod import;
mod index;
mod migrate;
mod replace;
mod scan;
mod search;
mod switch;

use anyhow::Result;

use crate::cli::Command;

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Flutter { command } => flutter::run(command),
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
            font,
            vector,
            library,
            no_icon_files,
            dry_run,
            auto_yes,
            force,
        } => import::run(
            icons,
            project,
            import::ImportOptions {
                style,
                filled,
                size,
                drawable_dir,
                xml_mode: xml,
                font_mode: font,
                vector_mode: vector,
                library_mode: library,
                no_icon_files,
                dry_run,
                auto_yes,
                force,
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
            backend,
            source,
        } => migrate::run(
            project,
            crate::core::apply::ApplyOptions {
                dry_run,
                interactive,
                force,
                auto_yes,
            },
            default_style,
            backend,
            source,
        ),
        Command::Switch {
            backend,
            project,
            dry_run,
            force,
            auto_yes,
            cleanup_source,
        } => switch::run(backend, project, dry_run, force, auto_yes, cleanup_source),
        Command::Index { refresh, output } => index::run(refresh, output),
        Command::Bootstrap { refresh } => bootstrap::run(refresh),
        Command::Config { project, export } => config::run(project, export),
        Command::Cleanup {
            project,
            apply,
            force,
            auto_yes,
        } => cleanup::run(project, apply, force, auto_yes),
        Command::Search { query, limit, json } => search::run(query, limit, json),
        Command::Agent { project } => agent::run(project),
    }
}
