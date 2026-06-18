use iconwire::config::Config;
use iconwire::core::apply::{apply_wiring, ApplyOptions};
use iconwire::core::scanner::Scanner;
use iconwire::core::wiring::WiringEngine;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

fn fixture_project() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/sample-compose-app")
}

#[test]
fn scan_fixture_finds_deprecated_icons_and_deps() {
    let project = fixture_project();
    let config = Config::load(&project).expect("load config");
    let scanner = Scanner::new().expect("scanner");
    let report = scanner.scan(&project, &config).expect("scan");

    assert!(!report.usages.is_empty(), "expected icon usages");
    assert!(
        report.unique_icons.iter().any(|name| name == "favorite"),
        "expected favorite icon"
    );
    assert!(
        !report.deprecated_deps.is_empty(),
        "expected deprecated Gradle deps"
    );

    let coords: Vec<String> = report
        .deprecated_deps
        .iter()
        .map(|d| d.coordinate.clone())
        .collect();
    assert!(
        coords.iter().any(|c| c.contains("material-icons-core")),
        "expected material-icons-core dep, got: {coords:?}"
    );
    assert!(
        coords.iter().any(|c| c.contains("material-icons-extended")),
        "expected material-icons-extended dep, got: {coords:?}"
    );

    let build_gradle = project.join("app/build.gradle.kts");
    let build_content = std::fs::read_to_string(&build_gradle).unwrap();
    let core_line = report.deprecated_deps.iter().any(|d| {
        d.file == build_gradle
            && d.coordinate.contains("material-icons-core")
            && build_content
                .lines()
                .nth(d.line.saturating_sub(1))
                .is_some_and(|l| l.contains("libs.compose.material.icons.core"))
    });
    assert!(core_line, "expected catalog alias reference to icons-core in build.gradle.kts");
}

#[test]
fn scan_export_json_roundtrip() {
    let project = fixture_project();
    let config = Config::load(&project).expect("load config");
    let scanner = Scanner::new().expect("scanner");
    let report = scanner.scan(&project, &config).expect("scan");

    let json = serde_json::to_string(&report).expect("serialize");
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("parse json");

    assert!(parsed.get("usages").and_then(|v| v.as_array()).is_some());
    assert!(parsed.get("deprecated_deps").and_then(|v| v.as_array()).is_some());
    assert!(parsed.get("unique_icons").and_then(|v| v.as_array()).is_some());

    let first = parsed["usages"][0].as_object().expect("usage object");
    for key in [
        "compose_name",
        "symbol_name",
        "style",
        "filled",
        "file",
        "line",
        "column",
        "match_text",
        "suggested_drawable",
    ] {
        assert!(first.contains_key(key), "missing key {key}");
    }
}

#[test]
fn wiring_preview_adds_app_icons_import_and_removes_material_imports() {
    let input = r#"package com.example.demo

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite

@Composable
fun Demo() {
    Icon(Icons.Filled.Favorite, contentDescription = "Favorite")
}
"#;
    let scanner = Scanner::new().expect("scanner");
    let config = Config::default();
    let usages = scanner.scan_content(input, &config);
    assert_eq!(usages.len(), 1);

    let engine = WiringEngine::from_usages(
        &usages,
        true,
        true,
        true,
        &HashMap::new(),
        Some("com.example.ui.icons".to_string()),
    );
    let (output, _) = engine.preview_content(input, None);

    assert!(output.contains("import com.example.ui.icons.AppIcons"));
    assert!(output.contains("AppIcons.FavoriteIcon"));
    assert!(!output.contains("material.icons"));
    assert!(!output.contains("Icons.Filled.Favorite"));
}

#[test]
fn apply_wiring_dry_run_on_temp_project() {
    let temp = tempfile::tempdir().expect("tempdir");
    let project = temp.path();
    let kotlin_dir = project.join("app/src/main/kotlin/com/example/demo");
    fs::create_dir_all(&kotlin_dir).expect("mkdir");
    fs::write(
        kotlin_dir.join("Screen.kt"),
        r#"package com.example.demo

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home

@Composable
fun Screen() {
    Icon(Icons.Filled.Home, contentDescription = null)
}
"#,
    )
    .expect("write");

    let mut config = Config::default();
    config.module = Some(":app".into());
    config.package = Some("com.example.demo".into());
    config.app_icons_path = Some("src/main/kotlin/com/example/demo/AppIcons.kt".into());

    let scanner = Scanner::new().expect("scanner");
    let usages = scanner.scan(project, &config).expect("scan");
    assert_eq!(usages.usages.len(), 1);

    let changes = apply_wiring(
        project,
        &config,
        &usages.usages,
        true,
        true,
        ApplyOptions {
            dry_run: true,
            interactive: false,
            force: true,
            auto_yes: false,
        },
        None,
    )
    .expect("apply");

    assert_eq!(changes.len(), 1);
    assert!(changes[0].new_content.contains("AppIcons.HomeIcon"));
}

#[test]
fn scan_json_flag_prints_valid_report() {
    let project = fixture_project();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args(["scan", "--project", project.to_str().unwrap(), "--json"])
        .output()
        .expect("run iconwire scan --json");

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert!(parsed["usages"].as_array().is_some_and(|a| !a.is_empty()));
}