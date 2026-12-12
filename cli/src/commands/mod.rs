mod agent;
mod bootstrap;
mod cleanup;
mod config;
mod editor;
mod flutter;
mod import;
mod index;
mod migrate;
mod replace;
mod scan;
mod search;
mod switch;

use anyhow::{ensure, Result};

use crate::cli::{Command, FlutterApply, FlutterCommand, FlutterOptions, ProjectCommand};

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Doctor { project, json } => editor::doctor(&project, json),
        Command::Resolve {
            name,
            project,
            style,
            filled,
            size,
            json,
        } => editor::resolve(&project, &name, style, filled, size, json),
        Command::Glyphs {
            codes,
            style,
            filled,
            size,
        } => editor::glyphs(codes, style, filled, size),
        Command::Flutter { command } => flutter::run(command),
        Command::Compose { command } => run_project(command, ProjectTarget::Compose),
        Command::Project(command) => run_project(command, ProjectTarget::Auto),
        Command::Index { refresh, output } => index::run(refresh, output),
        Command::Bootstrap { refresh } => bootstrap::run(refresh),
        Command::Search { query, limit, json } => search::run(query, limit, json),
        Command::Agent { project } => agent::run(project),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectTarget {
    Auto,
    Compose,
}

fn run_project(command: ProjectCommand, target: ProjectTarget) -> Result<()> {
    crate::core::files::transaction(|| match command {
        ProjectCommand::Scan {
            project,
            module,
            export,
            json,
        } => {
            if target == ProjectTarget::Auto && flutter::is_project(&project) {
                ensure!(module.is_none(), "--module applies to Compose projects. Use --project to select a Flutter package.");
                return flutter::inspect(FlutterOptions { project, json }, "scan", export);
            }
            scan::run(project, module, export, json)
        }
        ProjectCommand::Import {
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
            json,
            dry_run,
            auto_yes,
            force,
        } => {
            if target == ProjectTarget::Auto && flutter::is_project(&project) {
                ensure!(
                    !force,
                    "Flutter imports require a clean Git worktree. Use --auto-yes to apply."
                );
                ensure!(
                    !(xml || font || vector || library || no_icon_files || drawable_dir.is_some()),
                    "--xml, --font, --vector, --library, --no-icon-files, and --drawable-dir apply to Compose imports."
                );
                return flutter::run(FlutterCommand::Import {
                    names: icons,
                    style,
                    filled,
                    size,
                    apply: FlutterApply {
                        options: FlutterOptions { project, json },
                        dry_run,
                        auto_yes,
                    },
                });
            }
            ensure!(!json, "Import --json is available for Flutter projects.");
            import::run(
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
            )
        }
        ProjectCommand::Replace {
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
        ProjectCommand::Migrate {
            project,
            dry_run,
            interactive,
            force,
            auto_yes,
            default_style,
            backend,
            source,
            names,
            mappings,
            json,
        } => {
            if target == ProjectTarget::Auto && flutter::is_project(&project) {
                ensure!(
                    !force,
                    "Flutter migrations require a clean Git worktree. Use --auto-yes to apply."
                );
                ensure!(
                    !(interactive || default_style.is_some() || backend.is_some()),
                    "--interactive, --default-style, and --to apply to Compose migrations."
                );
                return flutter::run(FlutterCommand::Migrate {
                    source,
                    names,
                    mappings,
                    apply: FlutterApply {
                        options: FlutterOptions { project, json },
                        dry_run,
                        auto_yes,
                    },
                });
            }
            ensure!(
                names.is_empty() && mappings.is_empty(),
                "--only and --map apply to Flutter migrations."
            );
            ensure!(
                !json || dry_run,
                "Compose migration JSON requires --dry-run."
            );
            migrate::run(
                project,
                crate::core::apply::ApplyOptions {
                    dry_run,
                    interactive,
                    force,
                    auto_yes,
                },
                default_style,
                backend,
                source.unwrap_or_default(),
                json,
            )
        }
        ProjectCommand::Switch {
            backend,
            project,
            dry_run,
            force,
            auto_yes,
            cleanup_source,
        } => switch::run(backend, project, dry_run, force, auto_yes, cleanup_source),
        ProjectCommand::Config { project, export } => {
            if target == ProjectTarget::Auto && flutter::is_project(&project) {
                return flutter::inspect(
                    FlutterOptions {
                        project,
                        json: false,
                    },
                    "info",
                    export,
                );
            }
            config::run(project, export)
        }
        ProjectCommand::Cleanup {
            project,
            apply,
            force,
            auto_yes,
        } => cleanup::run(project, apply, force, auto_yes),
    })
}
