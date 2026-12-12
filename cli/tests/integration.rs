use iconwire::config::Config;
use iconwire::core::apply::{apply_wiring, ApplyOptions};
use iconwire::core::icon_files::{generate_icon_files, IconEntry};
use iconwire::core::scanner::Scanner;
use iconwire::core::symbols::{IconStyle, OutputMode};
use iconwire::core::wiring::WiringEngine;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture_project() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/sample-compose-app")
}

fn run_git(project: &std::path::Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(project)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn dirty_compose_project() -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    let project = temp.path();
    let source_dir = project.join("app/src/main/kotlin/com/example");
    fs::create_dir_all(&source_dir).expect("source dir");
    fs::write(
        project.join("iconwire.toml"),
        "module = \":app\"\nicons_dir = \"src/main/kotlin/com/example/icons\"\n",
    )
    .expect("config");
    fs::write(
        project.join("app/build.gradle.kts"),
        "android { namespace = \"com.example\" }\ndependencies { implementation(\"androidx.compose.material:material-icons-extended\") }\n",
    )
    .expect("gradle");
    fs::write(
        source_dir.join("Screen.kt"),
        "import androidx.compose.material.icons.Icons\nIcon(Icons.Filled.Home, contentDescription = \"Home\")\n",
    )
    .expect("source");
    run_git(project, &["init", "--quiet"]);
    run_git(project, &["config", "user.email", "tests@iconwire.dev"]);
    run_git(project, &["config", "user.name", "IconWire Tests"]);
    run_git(project, &["add", "."]);
    run_git(project, &["commit", "--quiet", "-m", "fixture"]);
    fs::write(project.join("notes.txt"), "uncommitted\n").expect("dirty file");
    temp
}

#[test]
fn scan_fixture_finds_deprecated_icons_and_deps() {
    let project = fixture_project();
    let config = Config::load(&project).expect("load config");
    let scanner = Scanner::new().expect("scanner");
    let report = scanner.scan(&project, &config).expect("scan");

    assert_eq!(
        report.usages.len(),
        8,
        "each source usage should be reported once"
    );
    assert!(report
        .usages
        .iter()
        .any(|usage| usage.compose_name == "ArrowBack" && usage.auto_mirrored));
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
    assert!(
        core_line,
        "expected catalog alias reference to icons-core in build.gradle.kts"
    );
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
    assert!(parsed
        .get("deprecated_deps")
        .and_then(|v| v.as_array())
        .is_some());
    assert!(parsed
        .get("unique_icons")
        .and_then(|v| v.as_array())
        .is_some());

    let first = parsed["usages"][0].as_object().expect("usage object");
    for key in [
        "compose_name",
        "symbol_name",
        "style",
        "filled",
        "auto_mirrored",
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
fn wiring_preview_adds_icon_import_and_removes_material_imports() {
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
        OutputMode::Font,
        true,
        &HashMap::new(),
        Some("com.example.ui.icons".to_string()),
    );
    let (output, _) = engine.preview_content(input, None).unwrap();

    assert!(output.contains("import com.example.ui.icons.FavoriteIcon"));
    assert!(
        output.contains("FavoriteIcon(filled = true, contentDescription = \"Favorite\")"),
        "{output}"
    );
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

    let config = Config {
        module: Some(":app".into()),
        package: Some("com.example.demo".into()),
        icons_dir: Some("src/main/kotlin/com/example/demo/icons".into()),
        output_mode: OutputMode::Font,
        ..Config::default()
    };

    let scanner = Scanner::new().expect("scanner");
    let usages = scanner.scan(project, &config).expect("scan");
    assert_eq!(usages.usages.len(), 1);

    let changes = apply_wiring(
        project,
        &config,
        &usages.usages,
        true,
        OutputMode::Font,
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
    assert!(changes[0].new_content.contains("HomeIcon("));
    assert!(!changes[0]
        .new_content
        .contains("import com.example.demo.HomeIcon"));
}

#[test]
fn scan_json_flag_prints_valid_report() {
    let project = fixture_project();
    let empty_cache = tempfile::tempdir().expect("empty cache");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args(["scan", "--project", project.to_str().unwrap(), "--json"])
        .env("ICONWIRE_CACHE_DIR", empty_cache.path())
        .output()
        .expect("run iconwire scan --json");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert!(parsed["usages"].as_array().is_some_and(|a| !a.is_empty()));
}

#[test]
fn explicit_compose_commands_use_compose_in_a_flutter_project() {
    let project = dirty_compose_project();
    fs::write(
        project.path().join("pubspec.yaml"),
        "name: mixed_app\ndependencies: {flutter: {sdk: flutter}}\n",
    )
    .expect("pubspec");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .current_dir(project.path())
            .args(args)
            .output()
            .expect("run iconwire")
    };

    let agent = run(&["agent"]);
    assert!(
        agent.status.success(),
        "{}",
        String::from_utf8_lossy(&agent.stderr)
    );
    let manifest: serde_json::Value = serde_json::from_slice(&agent.stdout).expect("agent JSON");
    assert_eq!(manifest["project"]["kind"], "flutter");

    let scan = run(&["compose", "scan", "--json"]);
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&scan.stdout).expect("scan JSON");
    assert_eq!(report["usages"][0]["compose_name"], "Home");

    let preview = run(&["compose", "migrate", "--dry-run"]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    assert!(String::from_utf8_lossy(&preview.stdout).contains("Preview 1 file(s)"));

    let apply = run(&["compose", "migrate", "--auto-yes"]);
    assert!(!apply.status.success());
    assert!(String::from_utf8_lossy(&apply.stdout).contains("uncommitted changes"));
}

#[test]
fn agent_command_prints_versioned_json_contract() {
    let project = fixture_project();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args(["agent", "--project", project.to_str().unwrap()])
        .output()
        .expect("run agent command");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("agent JSON");
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["tool"]["interface"], "agent-json-v1");
    assert_eq!(value["project"]["resolved_config"]["output_mode"], "vector");
    assert_eq!(value["commands"]["scan"]["mutates_project"], false);
    assert_eq!(
        value["commands"]["apply_migration"]["mutates_project"],
        true
    );
}

#[test]
fn switch_moves_generated_xml_icons_to_library_and_updates_arguments() {
    let temp = tempfile::tempdir().expect("tempdir");
    let project = temp.path();
    let source_dir = project.join("app/src/main/kotlin/com/example");
    fs::create_dir_all(&source_dir).unwrap();
    fs::write(
        project.join("iconwire.toml"),
        "module = \":app\"\npackage = \"com.example.icons\"\nicons_dir = \"src/main/kotlin/com/example/icons\"\noutput_mode = \"xml\"\n",
    )
    .unwrap();
    fs::write(
        project.join("app/build.gradle.kts"),
        "dependencies {\n    implementation(\"androidx.compose.ui:ui\")\n}\n",
    )
    .unwrap();
    let icons_dir = source_dir.join("icons");
    generate_icon_files(
        &icons_dir,
        Some("com.example.icons"),
        Some("com.example"),
        &[IconEntry {
            compose_name: "Home".into(),
            symbol_name: "home".into(),
            codepoint: "e88a".into(),
            drawable_name: Some("ic_home_filled_24".into()),
            vector_source: None,
            filled: true,
            auto_mirrored: false,
            style: IconStyle::Outlined,
        }],
        OutputMode::Xml,
        false,
    )
    .unwrap();
    let screen = source_dir.join("Screen.kt");
    fs::write(
        &screen,
        "package com.example\nimport com.example.icons.Home\nIcon(painter = Home, contentDescription = null)\n",
    )
    .unwrap();

    run_git(project, &["init", "--quiet"]);
    run_git(project, &["config", "user.email", "tests@iconwire.dev"]);
    run_git(project, &["config", "user.name", "IconWire Tests"]);
    review_commit(project);
    review_run(project, &["switch", "library", "--dry-run"], "");
    review_run(project, &["switch", "library", "--auto-yes"], "");
    let generated = fs::read_to_string(icons_dir.join("Home.kt")).unwrap();
    assert!(generated.contains("MaterialSymbols.OutlinedFilled.LibraryHome"));
    assert!(fs::read_to_string(&screen)
        .unwrap()
        .contains("Icon(imageVector = Home, contentDescription = null)"));
    assert!(fs::read_to_string(project.join("app/build.gradle.kts"))
        .unwrap()
        .contains("icons-material-symbols-outlined-filled-cmp:2.2.1"));
    assert!(fs::read_to_string(project.join("iconwire.toml"))
        .unwrap()
        .contains("output_mode = \"library\""));
}

#[test]
fn direct_compose_symbols_migrate_to_kotlin_with_aliases_and_variants() {
    let fixture = review_fixture();
    let root = fixture.path();
    let screen = root.join("app/Screen.kt");
    let source = r#"package com.example
import com.composables.icons.materialsymbols.MaterialSymbols as Symbols
import com.composables.icons.materialsymbols.roundedfilled.Home as house
import com.composables.icons.materialsymbols.sharp.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home

val standalone = Symbols.RoundedFilled.house
val label = "Symbols.RoundedFilled.house"
fun screen() {
    Icon(imageVector = Symbols.Sharp.Search, contentDescription = null)
    Icon(imageVector = Icons.Filled.Home, contentDescription = null)
}
"#;
    fs::write(&screen, source).unwrap();
    for (style, fill, icon) in [
        ("rounded", "filled", "home"),
        ("sharp", "unfilled", "search"),
    ] {
        let cache = root.join(format!("cache/vectors/{style}/24dp/{fill}"));
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join(format!("{icon}.kt")), r#"ImageVector.Builder(name = "Icon", defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f).build()"#).unwrap();
    }
    review_commit(root);

    let preview = review_run(
        root,
        &[
            "migrate",
            "--from",
            "symbols",
            "--to",
            "vector",
            "--dry-run",
        ],
        "",
    );
    let output = String::from_utf8(preview.stdout).unwrap();
    assert!(
        output.contains("Symbols.RoundedFilled.house → RoundedFilledHome"),
        "{output}"
    );
    assert!(
        output.contains("Symbols.Sharp.Search → SharpSearch"),
        "{output}"
    );
    assert_eq!(fs::read_to_string(&screen).unwrap(), source);
    assert!(!root.join("app/icons").exists());

    let xml_preview = Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args([
            "migrate",
            "--from",
            "symbols",
            "--to",
            "xml",
            "--dry-run",
            "--project",
        ])
        .arg(root)
        .output()
        .unwrap();
    assert!(!xml_preview.status.success());
    assert!(String::from_utf8_lossy(&xml_preview.stderr).contains("outside a direct Icon argument"));

    review_run(
        root,
        &[
            "migrate",
            "--from",
            "symbols",
            "--to",
            "vector",
            "--auto-yes",
        ],
        "",
    );
    let updated = fs::read_to_string(&screen).unwrap();
    assert!(
        updated.contains("val standalone = RoundedFilledHome"),
        "{updated}"
    );
    assert!(updated.contains("imageVector = SharpSearch"), "{updated}");
    assert!(updated.contains("Icons.Filled.Home"), "{updated}");
    assert!(
        updated.contains(r#""Symbols.RoundedFilled.house""#),
        "{updated}"
    );
    assert!(!updated.contains("import com.composables"), "{updated}");
    assert!(
        updated.contains("import com.example.icons.SharpSearch\n"),
        "{updated}"
    );
    assert!(fs::read_to_string(root.join("app/icons/SharpSearch.kt"))
        .unwrap()
        .contains("val SharpSearch: ImageVector"));
    assert!(fs::read_to_string(root.join("iconwire.toml"))
        .unwrap()
        .contains("output_mode = \"vector\""));
}

#[test]
fn migrate_and_replace_preflight_before_writing_assets() {
    for command in ["migrate", "replace"] {
        let temp = dirty_compose_project();
        let project = temp.path();
        let source = project.join("app/src/main/kotlin/com/example/Screen.kt");
        let before = fs::read_to_string(&source).unwrap();
        let mut process = Command::new(env!("CARGO_BIN_EXE_iconwire"));
        process.arg(command);
        if command == "replace" {
            process.args(["Home", "--import"]);
        }
        let output = process
            .args(["--project", project.to_str().unwrap(), "--auto-yes"])
            .output()
            .expect("run iconwire");

        assert!(
            !output.status.success(),
            "{command} should reject dirty git"
        );
        assert!(String::from_utf8_lossy(&output.stderr).contains("uncommitted"));
        assert_eq!(fs::read_to_string(&source).unwrap(), before);
        assert!(!project.join("app/src/main/res/font").exists());
        assert!(!project
            .join("app/src/main/kotlin/com/example/icons")
            .exists());
    }
}

#[test]
fn cleanup_apply_requires_clean_git_before_deleting() {
    let temp = dirty_compose_project();
    let project = temp.path();
    let drawable_dir = project.join("app/src/main/res/drawable");
    fs::create_dir_all(&drawable_dir).unwrap();
    let drawable = drawable_dir.join("ic_unused.xml");
    fs::write(&drawable, "<vector />").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args([
            "cleanup",
            "--project",
            project.to_str().unwrap(),
            "--apply",
            "--auto-yes",
        ])
        .output()
        .expect("run cleanup");

    assert!(!output.status.success());
    assert!(
        drawable.exists(),
        "cleanup must not delete before git preflight"
    );
}

fn review_fixture() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("app")).unwrap();
    fs::create_dir_all(root.join("cache/fonts")).unwrap();
    fs::write(root.join(".gitignore"), "cache/\n").unwrap();
    fs::write(
        root.join("cache/fonts/codepoints.txt"),
        "home e88a\nsearch e8b6\n",
    )
    .unwrap();
    fs::write(root.join("cache/symbols-index.json"), r#"{"version":2,"updated_at":"fixture","icons":[{"name":"home","codepoint":"e88a","styles":["outlined","rounded","sharp"]},{"name":"search","codepoint":"e8b6","styles":["outlined","rounded","sharp"]}]}"#).unwrap();
    fs::write(root.join("iconwire.toml"), "module = \":app\"\npackage = \"com.example.icons\"\nicons_dir = \"icons\"\noutput_mode = \"library\"\n").unwrap();
    fs::write(root.join("app/build.gradle.kts"), "dependencies {\n implementation(\"androidx.compose.material:material-icons-extended:1.0\")\n}\n").unwrap();
    fs::write(root.join("app/Screen.kt"), "package com.example\nimport androidx.compose.material.icons.Icons\nimport androidx.compose.material.icons.filled.Home\nfun screen() { Icon(Icons.Filled.Home, contentDescription = null) }\n").unwrap();
    run_git(root, &["init", "--quiet"]);
    run_git(root, &["config", "user.email", "tests@iconwire.dev"]);
    run_git(root, &["config", "user.name", "IconWire Tests"]);
    review_commit(root);
    temp
}

fn review_commit(root: &std::path::Path) {
    run_git(root, &["add", "."]);
    run_git(
        root,
        &["commit", "--quiet", "--allow-empty", "-m", "fixture"],
    );
}

fn review_run(root: &std::path::Path, args: &[&str], input: &str) -> std::process::Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args(args)
        .arg("--project")
        .arg(root)
        .env("ICONWIRE_CACHE_DIR", root.join("cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn cancelled_migrations_and_replacements_write_nothing() {
    for args in [
        vec!["migrate"],
        vec!["replace", "Home", "--import"],
        vec!["migrate", "--interactive"],
    ] {
        let fixture = review_fixture();
        let root = fixture.path();
        review_run(root, &args, "n\ns\n");
        let status = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["status", "--porcelain"])
            .output()
            .unwrap();
        assert!(
            status.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&status.stdout)
        );
        assert!(!root.join("app/icons").exists());
    }
}

#[test]
fn incremental_library_imports_keep_all_dependencies_and_imports() {
    let fixture = review_fixture();
    let root = fixture.path();
    review_run(root, &["import", "home", "--filled", "--auto-yes"], "");
    review_commit(root);
    review_run(
        root,
        &["import", "search", "--style", "rounded", "--auto-yes"],
        "",
    );
    let home = fs::read_to_string(root.join("app/icons/Home.kt")).unwrap();
    let search = fs::read_to_string(root.join("app/icons/RoundedSearch.kt")).unwrap();
    let build = fs::read_to_string(root.join("app/build.gradle.kts")).unwrap();
    assert!(home.contains("as LibraryHome"));
    assert!(search.contains("as LibraryRoundedSearch"));
    assert!(build.contains("icons-material-symbols-outlined-filled-cmp"));
    assert!(build.contains("icons-material-symbols-rounded-cmp"));
    review_commit(root);
    review_run(
        root,
        &["import", "search", "--style", "rounded", "--auto-yes"],
        "",
    );
    assert_eq!(
        search,
        fs::read_to_string(root.join("app/icons/RoundedSearch.kt")).unwrap()
    );
}

#[test]
fn ignored_legacy_icon_retains_dependencies_in_preview_and_apply() {
    let fixture = review_fixture();
    let root = fixture.path();
    let config = root.join("iconwire.toml");
    let mut settings = fs::read_to_string(&config).unwrap();
    settings.insert_str(0, "ignore_icons = [\"search\"]\n");
    fs::write(config, settings).unwrap();
    fs::write(root.join("app/Other.kt"), "import androidx.compose.material.icons.Icons as MaterialIcons\nimport androidx.compose.material.icons.filled.Search\nval other = MaterialIcons.Filled.Search\n").unwrap();
    review_commit(root);
    let preview = review_run(root, &["migrate", "--dry-run"], "");
    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(
        text.contains("Would retain deprecated dependencies"),
        "{text}"
    );
    let applied = review_run(root, &["migrate", "--auto-yes"], "");
    assert!(String::from_utf8_lossy(&applied.stdout).contains("Retained deprecated dependencies"));
    assert!(fs::read_to_string(root.join("app/build.gradle.kts"))
        .unwrap()
        .contains("material-icons-extended"));
}

#[test]
fn module_migration_preserves_other_modules_and_orders_imports() {
    let fixture = review_fixture();
    let root = fixture.path();
    fs::create_dir(root.join("feature")).unwrap();
    fs::copy(
        root.join("app/build.gradle.kts"),
        root.join("feature/build.gradle.kts"),
    )
    .unwrap();
    fs::write(
        root.join("feature/Screen.kt"),
        "val x = Icons.Filled.Home\n",
    )
    .unwrap();
    review_commit(root);
    review_run(root, &["migrate", "--auto-yes"], "");
    assert!(fs::read_to_string(root.join("feature/build.gradle.kts"))
        .unwrap()
        .contains("material-icons-extended"));
    assert!(!fs::read_to_string(root.join("app/build.gradle.kts"))
        .unwrap()
        .contains("material-icons-extended"));
    let source = fs::read_to_string(root.join("app/Screen.kt")).unwrap();
    assert!(source.find("package ").unwrap() < source.find("import ").unwrap());
    let output = review_run(root, &["scan", "--json"], "");
    let report: iconwire::core::scanner::ScanReport =
        serde_json::from_slice(&output.stdout).unwrap();
    assert!(report.deprecated_deps.is_empty());
    assert_eq!(report.out_of_scope_deprecated_deps.len(), 1);
    assert_eq!(
        report.out_of_scope_deprecated_deps[0].file,
        root.join("feature/build.gradle.kts")
    );
}

#[test]
fn migration_rewrites_full_receivers_and_executable_templates() {
    let fixture = review_fixture();
    let root = fixture.path();
    let source = root.join("app/Screen.kt");
    let input = r#"package com.example
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
val qualified = androidx.compose.material.icons.Icons.Filled.Home
val template = "${Icons.Filled.Home.name}"
val raw = """${if (true) { "${Icons.Filled.Home.name}" } else "Icons.Filled.Home"}"""
val example = "\${Icons.Filled.Home.name}"
"#;
    fs::write(&source, input).unwrap();
    review_commit(root);
    review_run(root, &["migrate", "--dry-run"], "");
    assert_eq!(fs::read_to_string(&source).unwrap(), input);
    review_run(root, &["migrate", "--auto-yes"], "");
    let updated = fs::read_to_string(&source).unwrap();
    assert!(updated.contains("val qualified = Home\n"), "{updated}");
    assert!(updated.contains(r#"val template = "${Home.name}""#));
    assert!(updated.contains(r#"{ "${Home.name}" }"#));
    assert!(updated.contains("import com.example.icons.Home\n"));
    assert!(updated.contains(r#"else "Icons.Filled.Home""#));
    assert!(updated.contains(r#"val example = "\${Icons.Filled.Home.name}""#));
    assert!(!updated.contains("androidx.compose.material.icons"));

    let output = review_run(root, &["scan", "--json"], "");
    let report: iconwire::core::scanner::ScanReport =
        serde_json::from_slice(&output.stdout).unwrap();
    assert!(report.usages.is_empty());
    assert!(report.deprecated_deps.is_empty());
}

#[test]
fn partial_approval_preserves_dependencies_and_skipped_assets() {
    let fixture = review_fixture();
    let root = fixture.path();
    fs::write(root.join("app/Other.kt"), "import androidx.compose.material.icons.Icons\nimport androidx.compose.material.icons.rounded.Search\nval x = Icons.Rounded.Search\n").unwrap();
    review_commit(root);
    review_run(root, &["migrate", "--interactive"], "a\ns\n");
    assert!(fs::read_to_string(root.join("app/build.gradle.kts"))
        .unwrap()
        .contains("material-icons-extended"));
    assert!(fs::read_to_string(root.join("app/Other.kt"))
        .unwrap()
        .contains("Icons.Rounded.Search"));
    assert!(root.join("app/icons/Home.kt").is_file());
    assert!(!root.join("app/icons/RoundedSearch.kt").exists());
}

#[test]
fn import_dry_run_is_offline_and_dirty_apply_is_blocked() {
    let fixture = review_fixture();
    let root = fixture.path();
    fs::remove_dir_all(root.join("cache")).unwrap();
    review_run(root, &["import", "home", "--dry-run"], "");
    assert!(!root.join("app/icons").exists());
    fs::write(root.join("notes.txt"), "dirty").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args(["import", "home", "--auto-yes", "--project"])
        .arg(root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("uncommitted"));
    assert!(!root.join("app/icons").exists());
}

#[test]
fn replace_respects_exact_reference_and_preserves_longer_identifiers() {
    let fixture = review_fixture();
    let root = fixture.path();
    let screen = root.join("app/Screen.kt");
    fs::write(&screen, "package example\nimport androidx.compose.material.icons.Icons\nimport androidx.compose.material.icons.filled.HomeWork\nval a = Icons.Filled.Home; val b = Icons.Filled.HomeWork; val c = Icons.Outlined.Home\n").unwrap();
    review_commit(root);
    review_run(
        root,
        &["replace", "Icons.Filled.Home", "--import", "--dry-run"],
        "",
    );
    review_run(
        root,
        &["replace", "Icons.Filled.Home", "--import", "--auto-yes"],
        "",
    );
    let text = fs::read_to_string(screen).unwrap();
    assert!(
        text.contains("val a = Home; val b = Icons.Filled.HomeWork; val c = Icons.Outlined.Home")
    );
    assert!(text.contains("import androidx.compose.material.icons.filled.HomeWork"));
    let scan = review_run(root, &["scan", "--json"], "");
    let report: serde_json::Value = serde_json::from_slice(&scan.stdout).unwrap();
    assert_eq!(report["usages"].as_array().unwrap().len(), 2);
}

#[test]
fn importing_never_overwrites_files_iconwire_did_not_generate() {
    let fixture = review_fixture();
    let root = fixture.path();
    fs::create_dir_all(root.join("app/icons")).unwrap();
    let path = root.join("app/icons/OutlinedSearch.kt");
    let custom = "package com.example.icons\nval OutlinedSearch = 42\n";
    fs::write(&path, custom).unwrap();
    review_commit(root);
    for mode in ["--dry-run", "--auto-yes"] {
        let output = Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .args(["import", "search", mode, "--project"])
            .arg(root)
            .env("ICONWIRE_CACHE_DIR", root.join("cache"))
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("not generated by IconWire"));
        assert_eq!(fs::read_to_string(&path).unwrap(), custom);
    }
    let output = Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .args(["switch", "vector", "--dry-run", "--project"])
        .arg(root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("No IconWire icon files"));
}

#[test]
fn incompatible_one_off_import_leaves_managed_project_intact() {
    let fixture = review_fixture();
    let root = fixture.path();
    review_run(root, &["import", "home", "--dry-run"], "");
    review_run(root, &["import", "home", "--auto-yes"], "");
    review_commit(root);
    for mode in ["--dry-run", "--auto-yes"] {
        let result = Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .args(["import", "search", "--xml", mode, "--project"])
            .arg(root)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("iconwire switch"));
        assert!(Command::new("git")
            .current_dir(root)
            .args(["status", "--porcelain"])
            .output()
            .unwrap()
            .stdout
            .is_empty());
    }
}

#[test]
fn inline_gradle_block_keeps_existing_and_generated_dependencies_inside() {
    let fixture = review_fixture();
    let root = fixture.path();
    let build = root.join("app/build.gradle.kts");
    let buildscript = "buildscript {\n    dependencies { classpath(libs.tools) }\n}\n";
    fs::write(
        &build,
        format!("{buildscript}dependencies {{ implementation(libs.existing) }}\n"),
    )
    .unwrap();
    review_commit(root);
    review_run(root, &["import", "home", "--dry-run"], "");
    review_run(root, &["import", "home", "--auto-yes"], "");
    let updated = fs::read_to_string(build).unwrap();
    let body = updated
        .strip_prefix(buildscript)
        .expect("buildscript unchanged")
        .trim()
        .strip_prefix("dependencies {")
        .unwrap()
        .strip_suffix('}')
        .unwrap();
    assert!(body.contains("implementation(libs.existing)"));
    assert!(body.contains("implementation(\"com.composables:"));
}

#[test]
fn offline_apply_uses_the_cache_and_fails_cleanly_without_it() {
    let fixture = review_fixture();
    let root = fixture.path();
    fs::write(
        root.join("iconwire.toml"),
        "module = \":app\"\npackage = \"com.example.icons\"\nicons_dir = \"icons\"\noutput_mode = \"vector\"\n",
    )
    .unwrap();
    review_commit(root);
    let offline_import = || {
        Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .args(["--offline", "import", "home", "--auto-yes", "--project"])
            .arg(root)
            .env("ICONWIRE_CACHE_DIR", root.join("cache"))
            .output()
            .unwrap()
    };

    // Cache miss: refuse to download, explain why, and leave the worktree untouched.
    let output = offline_import();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Offline mode"));
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&status.stdout).trim().is_empty());

    // Cache hit: the same command succeeds without the network.
    let cached = root.join("cache/vectors/outlined/24dp/unfilled/home.kt");
    fs::create_dir_all(cached.parent().unwrap()).unwrap();
    fs::write(
        &cached,
        "val home = ImageVector.Builder(name = \"home\", defaultWidth = 24.dp).apply { path { moveTo(1f, 2f) } }.build()",
    )
    .unwrap();
    let output = offline_import();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let generated = fs::read_to_string(root.join("app/icons/OutlinedHome.kt")).unwrap();
    assert!(generated.contains("moveTo(1f, 2f)"));
}

#[test]
fn star_import_scan_warns_without_symbol_names_and_matches_with_them() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source_dir = root.join("app/src/main/kotlin/com/example");
    fs::create_dir_all(&source_dir).unwrap();
    fs::write(root.join("iconwire.toml"), "module = \":app\"\n").unwrap();
    fs::write(
        root.join("app/build.gradle.kts"),
        "android { namespace = \"com.example\" }\n",
    )
    .unwrap();
    fs::write(
        source_dir.join("Screen.kt"),
        "package com.example\n\nimport androidx.compose.material.icons.outlined.*\n\nfun screen() { Icon(Settings, contentDescription = null) }\n",
    )
    .unwrap();
    let cache = root.join("cache");
    let offline_scan = || {
        let output = Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .args(["--offline", "scan", "--json", "--project"])
            .arg(root)
            .env("ICONWIRE_CACHE_DIR", &cache)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        (report, String::from_utf8_lossy(&output.stderr).into_owned())
    };

    // Cold cache and no network: the scan says what it could not check instead of
    // reporting a clean project.
    let (report, stderr) = offline_scan();
    assert_eq!(report["usages"].as_array().unwrap().len(), 0);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("star import"));
    assert!(warnings[0].as_str().unwrap().contains("Offline mode"));
    assert!(stderr.contains("Warning:"));

    // With the names cached, the same scan finds the icon and has nothing to warn about.
    fs::create_dir_all(cache.join("fonts")).unwrap();
    fs::write(cache.join("fonts/codepoints.txt"), "settings e8b8\n").unwrap();
    let (report, stderr) = offline_scan();
    let usages = report["usages"].as_array().unwrap();
    assert_eq!(usages.len(), 1);
    assert_eq!(usages[0]["compose_name"], "Settings");
    assert!(report["warnings"].as_array().unwrap().is_empty());
    assert!(!stderr.contains("Warning:"));
}

#[test]
fn dependency_only_migration_previews_checks_git_and_respects_remaining_imports() {
    let temp = dirty_compose_project();
    let root = temp.path();
    let source = root.join("app/src/main/kotlin/com/example/Screen.kt");
    let build = root.join("app/build.gradle.kts");
    let original = fs::read_to_string(&build).unwrap();
    fs::write(
        &build,
        format!("{original}dependencies {{ implementation(\"com.mikepenz:iconics:1.0\") }}\n"),
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .env("ICONWIRE_CACHE_DIR", root.join("cache"))
            .args(["--offline", "migrate", "--project"])
            .arg(root)
            .args(args)
            .output()
            .unwrap()
    };
    fs::write(&source, "import androidx.compose.material.icons.Icons\n").unwrap();
    let plan = || {
        let output = run(&["--dry-run", "--json"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_eq!(plan()["dependency_removals"], serde_json::json!([]));
    fs::write(&source, "package example\n").unwrap();
    assert_eq!(plan()["dependency_removals"].as_array().unwrap().len(), 1);
    assert!(!run(&["--auto-yes"]).status.success());
    assert!(fs::read_to_string(&build)
        .unwrap()
        .contains("material-icons-extended"));
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-qm", "already migrated"]);
    assert!(run(&["--auto-yes"]).status.success());
    assert!(!fs::read_to_string(&build)
        .unwrap()
        .contains("material-icons-extended"));
    assert!(fs::read_to_string(&build)
        .unwrap()
        .contains("com.mikepenz:iconics"));
    assert_eq!(plan()["writes"], serde_json::json!([]));
}

#[test]
fn structured_preview_and_editor_lookup_do_not_modify_project() {
    let root = fixture_project();
    let json = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_iconwire"))
            .args(args)
            .args(["--offline", "--json", "--project"])
            .arg(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let preview = json(&["migrate", "--dry-run"]);
    assert_eq!(preview["usages"].as_array().unwrap().len(), 8);
    assert!(!preview["changes"].as_array().unwrap().is_empty());
    assert_eq!(preview["dependency_removals"].as_array().unwrap().len(), 2);
    let symbol = json(&["resolve", "home", "--style", "rounded", "--filled"]);
    assert_eq!(symbol["code"], "RoundedFilledHome");
    assert_eq!(
        symbol["import"],
        "import com.example.icons.ui.icons.RoundedFilledHome"
    );
    assert!(!symbol["exists"].as_bool().unwrap());
    assert_eq!(json(&["doctor"])["kind"], "compose");
}

#[cfg(unix)]
#[test]
fn offline_flutter_helper_never_runs_an_online_pub_get() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dart = root.join("dart");
    fs::write(
        root.join("pubspec.yaml"),
        "name: demo\ndependencies:\n  flutter:\n    sdk: flutter\n",
    )
    .unwrap();
    fs::write(&dart,"#!/bin/sh\nif [ \"$1\" = --version ]; then echo 3.11; exit 0; fi\necho \"$@\" > \"$ARGS_FILE\"\nexit 1\n").unwrap();
    fs::set_permissions(&dart, fs::Permissions::from_mode(0o755)).unwrap();
    let args = root.join("args");
    let result = Command::new(env!("CARGO_BIN_EXE_iconwire"))
        .env("ICONWIRE_DART", &dart)
        .env("ARGS_FILE", &args)
        .env("ICONWIRE_CACHE_DIR", root.join("cache"))
        .args(["--offline", "scan", "--json", "--project"])
        .arg(root)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(
        fs::read_to_string(args).unwrap().trim(),
        "pub get --enforce-lockfile --offline"
    );
}
