use anyhow::Result;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::core::symbols::SymbolIndex;

fn command(args: Vec<String>, mutates: bool, network: bool, purpose: &str) -> Value {
    json!({
        "argv": args,
        "mutates_project": mutates,
        "may_require_network": network,
        "purpose": purpose,
    })
}

fn root_arg(project: &Path) -> String {
    project.to_string_lossy().into_owned()
}

pub fn manifest(project: &Path) -> Result<Value> {
    let project = std::fs::canonicalize(project).unwrap_or_else(|_| {
        if project.is_absolute() {
            project.to_path_buf()
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(project)
        }
    });
    if super::flutter::is_project(&project) {
        return Ok(flutter_manifest(&project));
    }
    let config = Config::load(&project)?;
    let root = root_arg(&project);
    let config_file = project.join("iconwire.toml");
    let icons_dir = config.resolve_icons_dir(&project);
    let icons_package = crate::core::package_detect::detect_package(&project, &config);
    let symbol_index = SymbolIndex::cache_path()?;

    Ok(json!({
        "schema_version": 1,
        "tool": {
            "name": "iconwire",
            "version": env!("CARGO_PKG_VERSION"),
            "interface": "agent-json-v1"
        },
        "project": {
            "root": root,
            "config_file": config_file,
            "config_exists": config_file.is_file(),
            "resolved_config": config,
            "icons_dir": icons_dir,
            "icons_package": icons_package,
            "drawable_dir": config.resolve_drawable_dir(&project),
            "symbol_index_cached": symbol_index.is_file()
        },
        "commands": {
            "inspect_config": command(
                vec!["iconwire".into(), "config".into(), "--project".into(), root.clone()],
                false,
                false,
                "Read the fully resolved configuration as JSON"
            ),
            "scan": command(
                vec!["iconwire".into(), "scan".into(), "--project".into(), root.clone(), "--json".into()],
                false,
                true,
                "Find deprecated icon usages and dependencies as JSON"
            ),
            "search": command(
                vec!["iconwire".into(), "search".into(), "<query>".into(), "--json".into()],
                false,
                true,
                "Resolve uncertain or misspelled Material Symbol names"
            ),
            "resolve_symbol": command(
                vec!["iconwire".into(), "resolve".into(), "<icon>".into(), "--project".into(), root.clone(), "--json".into()],
                false, false, "Return the generated Compose reference, import, file, backend and installation status"
            ),
            "preview_migration_json": command(
                vec!["iconwire".into(), "migrate".into(), "--project".into(), root.clone(), "--dry-run".into(), "--json".into()],
                false, true, "Return the Compose migration plan and warnings as JSON"
            ),
            "preview_import": command(
                vec!["iconwire".into(), "import".into(), "<icon>".into(), "--project".into(), root.clone(), "--dry-run".into()],
                false,
                false,
                "Preview generated icons and dependencies without downloads or writes"
            ),
            "apply_import": command(
                vec!["iconwire".into(), "import".into(), "<icon>".into(), "--project".into(), root.clone(), "--auto-yes".into()],
                true,
                true,
                "Import reviewed icons; requires a clean git worktree"
            ),
            "preview_migration": command(
                vec!["iconwire".into(), "migrate".into(), "--project".into(), root.clone(), "--dry-run".into()],
                false,
                true,
                "Preview the migration without writing files. Use --to vector, xml, or library for Compose Material Icons, or --from symbols with vector or xml for direct compose-icons references."
            ),
            "apply_migration": command(
                vec!["iconwire".into(), "migrate".into(), "--project".into(), root.clone(), "--auto-yes".into()],
                true,
                true,
                "Apply only after review; requires a clean git worktree"
            ),
            "preview_switch": command(
                vec!["iconwire".into(), "switch".into(), "<vector|xml|library>".into(), "--project".into(), root.clone(), "--dry-run".into()],
                false,
                false,
                "Preview regenerating the icon files with another backend, without downloads or writes"
            ),
            "apply_switch": command(
                vec!["iconwire".into(), "switch".into(), "<vector|xml|library>".into(), "--project".into(), root.clone(), "--auto-yes".into()],
                true,
                true,
                "Apply a reviewed backend switch; requires a clean git worktree"
            ),
            "preview_cleanup": command(
                vec!["iconwire".into(), "cleanup".into(), "--project".into(), root.clone()],
                false,
                false,
                "List unused IconWire XML drawables without deleting them"
            ),
            "verify": command(
                vec!["iconwire".into(), "scan".into(), "--project".into(), root, "--json".into()],
                false,
                false,
                "Verify that usages and deprecated_deps are empty after migration"
            )
        },
        "safety": {
            "required_sequence": ["scan", "preview_migration", "apply_migration", "verify"],
            "dry_run_writes_files": false,
            "auto_yes_requires_clean_git": true,
            "force_bypasses_git_safety": true,
            "force_policy": "Use --force only when the user explicitly authorizes bypassing the clean-worktree gate."
        },
        "output_modes": {
            "vector": "Default; one Kotlin file per icon in icons_dir, holding its Compose ImageVector",
            "xml": "Android VectorDrawable resources for resource-ID consumers",
            "font": "Legacy compact variable-font implementation",
            "library": "Compose Multiplatform ImageVectors from composablehorizons/compose-icons"
        }
    }))
}

fn flutter_manifest(project: &Path) -> Value {
    let root = root_arg(project);
    let argv = |action: &str, options: &[&str]| {
        let mut args = vec![
            "iconwire".into(),
            action.into(),
            "--project".into(),
            root.clone(),
        ];
        if action != "config" {
            args.push("--json".into());
        }
        args.extend(options.iter().map(|arg| (*arg).into()));
        args
    };
    json!({
        "schema_version": 1,
        "tool": {"name": "iconwire", "version": env!("CARGO_PKG_VERSION"), "interface": "agent-json-v1"},
        "project": {"root": root, "kind": "flutter", "icons_directory": project.join("lib/iconwire")},
        "commands": {
            "inspect_config": command(argv("config", &[]), false, true, "Inspect Flutter package and generated icon widget files"),
            "scan": command(argv("scan", &[]), false, true, "Find resolved Flutter Material Icons and Material Symbols references"),
            "search": command(vec!["iconwire".into(), "search".into(), "<query>".into(), "--json".into()], false, true, "Search Material Symbols"),
            "preview_import": command(argv("import", &["<icon>", "--dry-run"]), false, true, "Preview generated Dart icon files"),
            "apply_import": command(argv("import", &["<icon>", "--auto-yes"]), true, true, "Import icons into a clean Git tree"),
            "preview_migration": command(argv("migrate", &["--dry-run"]), false, true, "Plan replacements and report icons needing manual attention. Add --from icons or --from symbols to select a source."),
            "apply_migration": command(argv("migrate", &["--auto-yes"]), true, true, "Apply a reviewed Flutter migration"),
            "verify": command(argv("scan", &[]), false, true, "Scan for remaining Flutter icons, then run flutter analyze and build"),
            "lint_path": command(vec!["iconwire".into(), "flutter".into(), "lint-path".into()], false, true, "Get the Dart analyzer plugin package path")
        },
        "safety": {
            "required_sequence": ["scan", "preview_migration", "apply_migration", "verify"],
            "dry_run_writes_project": false,
            "auto_yes_requires_clean_git": true
        },
        "output_modes": {"vector": "Material Symbols outlines extracted from the font into one Dart widget per icon, such as HomeIcon, which follows IconTheme like Icon. No font assets or pubspec.yaml changes."}
    })
}

pub fn run(project: PathBuf) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&manifest(&project)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flutter_detection_reads_sdk_dependencies_from_yaml() {
        let temp = tempfile::tempdir().unwrap();
        let pubspec = temp.path().join("pubspec.yaml");

        std::fs::write(&pubspec, "description: |\n  sdk: flutter\n").unwrap();
        assert_ne!(manifest(temp.path()).unwrap()["project"]["kind"], "flutter");

        std::fs::write(&pubspec, "dependencies: {flutter: {sdk: 'flutter'}}\n").unwrap();
        let value = manifest(temp.path()).unwrap();
        assert_eq!(value["project"]["kind"], "flutter");
        assert_eq!(value["commands"]["scan"]["argv"][1], "scan");
        assert_eq!(value["commands"]["inspect_config"]["argv"][1], "config");
    }

    #[test]
    fn manifest_exposes_safe_machine_readable_workflow() {
        let temp = tempfile::tempdir().unwrap();
        let value = manifest(temp.path()).unwrap();
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["tool"]["interface"], "agent-json-v1");
        assert_eq!(
            value["commands"]["scan"]["argv"]
                .as_array()
                .unwrap()
                .last()
                .unwrap(),
            "--json"
        );
        assert_eq!(
            value["commands"]["preview_migration"]["mutates_project"],
            false
        );
        assert_eq!(
            value["commands"]["apply_migration"]["mutates_project"],
            true
        );
        assert_eq!(value["safety"]["auto_yes_requires_clean_git"], true);
    }
}
