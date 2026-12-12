use crate::{
    config::Config,
    core::{
        assets, font, git, glyph,
        icon_files::{self, asset_compose_name, call_name, snake_to_pascal},
        network, package_detect,
        symbols::{validate_icon_name, IconStyle, OutputMode},
    },
};
use anyhow::{ensure, Context, Result};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};

pub fn resolve(
    project: &Path,
    input: &str,
    style: IconStyle,
    filled: bool,
    size: u32,
    json: bool,
) -> Result<()> {
    let root = project.canonicalize()?;
    let config = Config::load(&root)?;
    let symbol = config.resolve_symbol_name(input);
    validate_icon_name(&symbol)?;
    let mode = config.output_mode;
    let property = asset_compose_name(&snake_to_pascal(&symbol), style, filled, false, mode);
    let member = call_name(&property, mode);
    let (file, code, import) = if config.generate_icon_files {
        let path = config
            .resolve_icons_dir(&root)
            .join(format!("{property}.kt"));
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            ensure!(
                icon_files::is_generated(&content)
                    && icon_files::detect_backend(&content) == Some(mode),
                "{} is not an IconWire file for this backend",
                path.display()
            );
        }
        let code = if mode == OutputMode::Font {
            format!("{member}({})", if filled { "filled = true" } else { "" })
        } else {
            member.clone()
        };
        (
            path,
            code,
            package_detect::detect_package(&root, &config)
                .map(|pkg| format!("import {pkg}.{member}")),
        )
    } else {
        ensure!(
            mode == OutputMode::Xml,
            "Editor insertion requires generated icon files or standalone XML."
        );
        let name = config.format_drawable_name(&symbol, style, filled, false, size);
        (
            config
                .resolve_drawable_dir(&root)
                .join(format!("{name}.xml")),
            format!("painterResource(R.drawable.{name})"),
            None,
        )
    };
    if json {
        println!(
            "{}",
            json!({
                "code": code, "file": file, "exists": file.is_file(),
                "import": import, "output_mode": mode, "symbol": symbol
            })
        );
    } else {
        println!("{code}  {}", file.display());
    }
    Ok(())
}

pub fn glyphs(codes: Vec<String>, style: IconStyle, filled: bool, size: u32) -> Result<()> {
    let bytes = fs::read(font::font_cache_path(style)?)
        .context("Missing cached font. Run iconwire index.")?;
    let mut paths = BTreeMap::new();
    for code in codes {
        let request = glyph::GlyphRequest {
            codepoint: u32::from_str_radix(&code, 16)?,
            filled,
            optical_size: size,
        };
        if let Ok(path) = glyph::path_data(&bytes, request) {
            paths.insert(code, path);
        }
    }
    ensure!(!paths.is_empty(), "No glyphs available in the cached font");
    println!("{}", serde_json::to_string(&paths)?);
    Ok(())
}

pub fn doctor(project: &Path, json: bool) -> Result<()> {
    let root = project.canonicalize()?;
    let flutter = super::flutter::is_project(&root);
    let status = git::check_git_status(&root)?;
    let mut issues = Vec::new();
    if !status.is_repo {
        issues.push("Initialize Git before applying changes.");
    } else if !status.is_clean() {
        issues.push("Commit or stash changes before applying.");
    }
    if flutter {
        if !root.join(".dart_tool/package_config.json").is_file() {
            issues.push("Run flutter pub get in this package.");
        }
        if !std::process::Command::new(
            std::env::var_os("ICONWIRE_DART").unwrap_or_else(|| "dart".into()),
        )
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
        {
            issues.push("Put Dart on PATH or set ICONWIRE_DART.");
        }
    } else {
        Config::load(&root)?;
        if ![
            "settings.gradle",
            "settings.gradle.kts",
            "build.gradle",
            "build.gradle.kts",
        ]
        .iter()
        .any(|name| root.join(name).is_file())
        {
            issues.push("Select a Gradle project or Flutter package with --project.");
        }
    }
    if !assets::assets_are_cached()
        || [IconStyle::Outlined, IconStyle::Rounded, IconStyle::Sharp]
            .into_iter()
            .any(|style| !font::font_cache_path(style).is_ok_and(|p| p.is_file()))
    {
        issues.push("Run iconwire index online to prepare the catalog and fonts.");
    }
    let report = json!({
        "version": env!("CARGO_PKG_VERSION"), "project": root,
        "kind": if flutter {"flutter"} else {"compose"},
        "offline": network::is_offline(), "cache": font::cache_dir()?, "issues": issues
    });
    if json {
        println!("{report}");
    } else {
        println!(
            "IconWire {} · {}\n{}\nCache: {}",
            env!("CARGO_PKG_VERSION"),
            report["kind"].as_str().unwrap_or_default(),
            root.display(),
            font::cache_dir()?.display()
        );
        if issues.is_empty() {
            println!("All checks passed.");
        }
        for issue in issues {
            println!("• {issue}");
        }
    }
    Ok(())
}
