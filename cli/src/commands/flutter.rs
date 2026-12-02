use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::NamedTempFile;

use crate::cli::{FlutterApply, FlutterCommand, FlutterOptions};
use crate::core::{assets, fetcher::Fetcher, font, git, symbols};

const TOOL_FILES: &[(&str, &str)] = &[
    (
        "pubspec.yaml",
        include_str!("../../flutter_support/pubspec.yaml"),
    ),
    (
        "pubspec.lock",
        include_str!("../../flutter_support/pubspec.lock"),
    ),
    (
        "bin/iconwire_flutter.dart",
        include_str!("../../flutter_support/bin/iconwire_flutter.dart"),
    ),
    (
        "lib/main.dart",
        include_str!("../../flutter_support/lib/main.dart"),
    ),
    (
        "lib/references.dart",
        include_str!("../../flutter_support/lib/references.dart"),
    ),
];
const FONT_LICENSE: &[u8] = include_bytes!("../../flutter_support/MATERIAL_SYMBOLS_LICENSE");

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum FileLayout {
    #[default]
    Compact,
    StyleDirectories,
    FlatPrefix,
}

#[derive(Deserialize, Serialize)]
enum NameCase {
    #[serde(rename = "snake_case")]
    Snake,
    #[serde(rename = "camel_case")]
    Camel,
    #[serde(rename = "pascal_case")]
    Pascal,
    #[serde(rename = "screaming_snake_case")]
    ScreamingSnake,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ProjectSettings {
    flutter: FlutterSettings,
}

#[derive(Deserialize)]
#[serde(default)]
struct FlutterSettings {
    file_layout: FileLayout,
    file_case: NameCase,
    constant_case: NameCase,
}

impl Default for FlutterSettings {
    fn default() -> Self {
        Self {
            file_layout: FileLayout::default(),
            file_case: NameCase::Snake,
            constant_case: NameCase::Camel,
        }
    }
}

fn project_settings(project: &Path) -> Result<FlutterSettings> {
    let path = project.join("iconwire.toml");
    match fs::read_to_string(&path) {
        Ok(contents) => Ok(toml::from_str::<ProjectSettings>(&contents)
            .with_context(|| format!("Failed to parse {}", path.display()))?
            .flutter),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(FlutterSettings::default())
        }
        Err(error) => Err(error).with_context(|| format!("Failed to read {}", path.display())),
    }
}

pub fn run(command: FlutterCommand) -> Result<()> {
    match command {
        FlutterCommand::Info(options) => inspect(options, "info"),
        FlutterCommand::Editor(options) => {
            let mut request: Value = serde_json::from_reader(std::io::stdin().lock())?;
            ensure!(request.is_object(), "Expected a JSON object");
            let project = options.project.canonicalize()?;
            request["action"] = json!("editor");
            println!("{}", invoke(&project, request)?);
            Ok(())
        }
        FlutterCommand::Scan(options) => inspect(options, "scan"),
        FlutterCommand::LintPath => {
            println!("{}", tool_dir()?.display());
            Ok(())
        }
        FlutterCommand::Import {
            names,
            style,
            filled,
            size,
            apply,
        } => {
            for name in &names {
                symbols::validate_icon_name(name)?;
            }
            mutate(
                apply,
                json!({
                    "action": "import", "names": names, "style": style,
                    "filled": filled, "size": size,
                }),
            )
        }
        FlutterCommand::Migrate {
            source,
            names,
            mappings,
            apply,
        } => {
            let mut overrides = HashMap::new();
            for mapping in &mappings {
                let (from, to) = mapping
                    .split_once('=')
                    .context("Expected --map SOURCE_NAME=SYMBOL_NAME")?;
                symbols::validate_icon_name(from)?;
                symbols::validate_icon_name(to)?;
                ensure!(
                    overrides.insert(from, to).is_none(),
                    "Duplicate mapping for {from}"
                );
            }
            mutate(
                apply,
                json!({
                    "action": "migrate", "names": names, "mappings": overrides,
                    "source": source.map(|source| match source {
                        crate::cli::FlutterIconSource::Icons => "icons",
                        crate::cli::FlutterIconSource::Symbols => "symbols",
                    }),
                }),
            )
        }
    }
}

fn inspect(options: FlutterOptions, action: &str) -> Result<()> {
    let project = options.project.canonicalize()?;
    let codes = match assets::load_codepoints()? {
        index if !index.icons.is_empty() => Some(index.icons),
        _ => None,
    };
    let result = invoke(&project, json!({"action": action, "codepoints": codes}))?;
    if options.json || action == "info" {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        print_usages(&result, true);
    }
    Ok(())
}

fn mutate(apply: FlutterApply, mut request: Value) -> Result<()> {
    let project = apply.options.project.canonicalize()?;
    let importing = request["action"] == "import";
    // Flutter mutations always require a clean Git tree and explicit --auto-yes.
    let applying = apply.auto_yes;
    if applying {
        require_clean_git(&project)?;
    }
    let fetcher = Fetcher::new()?;
    let index = font::ensure_codepoints_cached(fetcher.client(), false)?;
    request["codepoints"] = json!(font::parse_codepoints(&index).icons);
    let mut output = invoke(&project, request)?;
    let plan: Plan = serde_json::from_value(output.clone()).context("Invalid Flutter edit plan")?;
    if applying {
        apply_plan(&project, plan, fetcher.client())?;
    }
    output["applied"] = json!(applying);
    for edit in output["changes"].as_array_mut().into_iter().flatten() {
        if let Some(fields) = edit.as_object_mut() {
            fields.remove("before");
            fields.remove("after");
        }
    }
    if apply.options.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        if importing {
            for member in output["members"].as_array().into_iter().flatten() {
                if let Some(name) = member.as_str() {
                    println!("  {name}");
                }
            }
        }
        for edit in output["changes"].as_array().into_iter().flatten() {
            println!(
                "  {} {}",
                if applying { "Updated" } else { "Would update" },
                edit["path"].as_str().unwrap_or_default()
            );
        }
        if let Some(license) = output["license"].as_str() {
            println!("  License {license}");
        }
        for asset in output["fonts"].as_array().into_iter().flatten() {
            println!("  Font {}", asset["path"].as_str().unwrap_or_default());
        }
        print_usages(&output, false);
        if !applying {
            println!("Preview only. Use --auto-yes to apply from a clean Git worktree.");
        }
    }
    Ok(())
}

fn require_clean_git(project: &Path) -> Result<()> {
    let status = git::check_git_status(project)?;
    ensure!(status.is_repo, "Flutter apply requires a Git repository");
    ensure!(
        status.is_clean(),
        "Git has uncommitted changes. Commit or stash them before applying."
    );
    Ok(())
}

fn print_usages(output: &Value, all: bool) {
    let Some(usages) = output["usages"].as_array() else {
        return;
    };
    for usage in usages {
        let skipped = usage["skipped"].as_str();
        let replacement = usage["replacement"].as_str();
        if all || skipped.is_some() || replacement.is_some() {
            let detail = if let Some(reason) = skipped {
                format!(" — {reason}")
            } else {
                replacement.map_or_else(String::new, |target| format!(" → {target}"))
            };
            let owner = if usage["source"] == "symbols" {
                "Symbols"
            } else {
                "Icons"
            };
            println!(
                "  {}:{}:{} {owner}.{}{detail}",
                usage["file"].as_str().unwrap_or_default(),
                usage["line"],
                usage["column"],
                usage["name"].as_str().unwrap_or_default(),
            );
        }
    }
    println!("{} Flutter icon reference(s) found.", usages.len());
}

fn dart() -> Command {
    Command::new(std::env::var_os("ICONWIRE_DART").unwrap_or_else(|| "dart".into()))
}

fn tool_dir() -> Result<PathBuf> {
    let sdk = dart().arg("--version").output().context(
        "Cannot run Dart. Put your Flutter SDK/bin directory on PATH or set ICONWIRE_DART.",
    )?;
    ensure!(sdk.status.success(), "Could not check the Dart SDK version");
    let mut hash = DefaultHasher::new();
    TOOL_FILES.hash(&mut hash);
    sdk.stdout.hash(&mut hash);
    sdk.stderr.hash(&mut hash);
    let directory =
        font::cache_dir()?.with_file_name(format!("flutter-tool-{:016x}", hash.finish()));
    if !directory.join(".dart_tool/package_config.json").is_file() {
        for (path, contents) in TOOL_FILES {
            let target = directory.join(path);
            fs::create_dir_all(target.parent().context("No Dart helper directory")?)?;
            if fs::read_to_string(&target).ok().as_deref() != Some(*contents) {
                persist(&target, contents.as_bytes())?;
            }
        }
        let result = dart()
            .current_dir(&directory)
            .args(["pub", "get", "--enforce-lockfile"])
            .output()
            .context(
                "Cannot run Dart. Put your Flutter SDK/bin directory on PATH or set ICONWIRE_DART.",
            )?;
        ensure!(
            result.status.success(),
            "Could not prepare the IconWire Dart analyzer:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    directory
        .canonicalize()
        .context("Resolve Dart helper location")
}

fn analyzer_snapshot(directory: &Path) -> Result<PathBuf> {
    let snapshot = directory.join("iconwire_flutter.dill");
    if !snapshot.is_file() {
        let temporary = NamedTempFile::new_in(directory)?;
        let output = dart()
            .current_dir(directory)
            .args(["compile", "kernel", "bin/iconwire_flutter.dart", "-o"])
            .arg(temporary.path())
            .output()
            .context("Compile the IconWire Dart analyzer")?;
        ensure!(
            output.status.success(),
            "Could not compile the IconWire Dart analyzer:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        temporary.persist(&snapshot)?;
    }
    Ok(snapshot)
}

fn invoke(project: &Path, mut request: Value) -> Result<Value> {
    let settings = project_settings(project)?;
    request["project"] = json!(project);
    request["file_layout"] = json!(settings.file_layout);
    request["file_case"] = json!(settings.file_case);
    request["constant_case"] = json!(settings.constant_case);
    let directory = tool_dir()?;
    let snapshot = analyzer_snapshot(&directory)?;
    let mut child = dart()
        .current_dir(&directory)
        .arg(snapshot)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Start the IconWire Dart analyzer")?;
    let mut stdin = child.stdin.take().context("Open analyzer input")?;
    serde_json::to_writer(&mut stdin, &request)?;
    drop(stdin);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    serde_json::from_slice(&output.stdout).context("Decode the IconWire Dart analyzer result")
}

#[derive(Deserialize)]
struct Plan {
    changes: Vec<TextChange>,
    #[serde(default)]
    fonts: Vec<FontAsset>,
}

#[derive(Deserialize)]
struct TextChange {
    path: PathBuf,
    before: Option<String>,
    after: String,
}

#[derive(Deserialize)]
struct FontAsset {
    path: PathBuf,
    style: symbols::IconStyle,
    filled: bool,
    size: u32,
    codepoints: Vec<u32>,
}

struct Change {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

fn apply_plan(project: &Path, plan: Plan, client: &reqwest::blocking::Client) -> Result<()> {
    let mut changes = Vec::new();
    let has_fonts = !plan.fonts.is_empty();
    for font in plan.fonts {
        let path = checked_path(project, &font.path)?;
        if let Some(contents) = read_optional(&path)? {
            check_font(&font, &contents)?;
        } else {
            let bytes = load_font(&font, client)?;
            changes.push(Change {
                path,
                before: None,
                after: bytes,
            });
        }
    }
    if has_fonts {
        let path = checked_path(project, Path::new("assets/iconwire/LICENSE.txt"))?;
        match read_optional(&path)? {
            None => changes.push(Change {
                path,
                before: None,
                after: FONT_LICENSE.to_vec(),
            }),
            Some(bytes) => ensure!(
                bytes == FONT_LICENSE,
                "Unexpected license file at {}",
                path.display()
            ),
        }
    }
    for change in plan.changes {
        changes.push(Change {
            path: checked_path(project, &change.path)?,
            before: change.before.map(String::into_bytes),
            after: change.after.into_bytes(),
        });
    }

    require_clean_git(project)?;
    for change in &changes {
        ensure!(
            read_optional(&change.path)? == change.before,
            "{} changed after planning. Preview again.",
            change.path.display()
        );
    }

    for (index, change) in changes.iter().enumerate() {
        if let Err(error) = persist(&change.path, &change.after) {
            for applied in changes[..index].iter().rev() {
                let restore = match &applied.before {
                    Some(before) => persist(&applied.path, before),
                    None => fs::remove_file(&applied.path).map_err(Into::into),
                };
                if let Err(restore_error) = restore {
                    eprintln!(
                        "Could not restore {}: {restore_error:#}",
                        applied.path.display()
                    );
                }
            }
            return Err(error).with_context(|| format!("Writing {}", change.path.display()));
        }
    }
    Ok(())
}

fn checked_path(project: &Path, path: &Path) -> Result<PathBuf> {
    let mut full = project.to_path_buf();
    for component in path.components() {
        let Component::Normal(name) = component else {
            bail!("Unsafe Flutter edit path: {}", path.display());
        };
        full.push(name);
        match fs::symlink_metadata(&full) {
            Ok(info) => ensure!(
                !info.file_type().is_symlink(),
                "Refusing symlink: {}",
                full.display()
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    ensure!(full != project, "Empty Flutter edit path");
    Ok(full)
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Reading {}", path.display())),
    }
}

fn persist(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("File has no parent")?;
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    if let Ok(metadata) = fs::metadata(path) {
        temporary
            .as_file()
            .set_permissions(metadata.permissions())?;
    }
    temporary.write_all(bytes)?;
    temporary.persist(path)?;
    Ok(())
}

fn load_font(font: &FontAsset, client: &reqwest::blocking::Client) -> Result<Vec<u8>> {
    let cache = font::cache_dir()?
        .join("flutter-static")
        .join(font.path.file_name().context("Missing font name")?);
    if let Some(bytes) = read_optional(&cache)? {
        if check_font(font, &bytes).is_ok() {
            return Ok(bytes);
        }
    }
    let family = match font.style {
        symbols::IconStyle::Outlined => "Outlined",
        symbols::IconStyle::Rounded => "Rounded",
        symbols::IconStyle::Sharp => "Sharp",
    };
    let css_url = format!(
        "https://fonts.googleapis.com/css2?family=Material+Symbols+{family}:opsz,wght,FILL,GRAD@{},400,{},0",
        font.size, u8::from(font.filled)
    );
    // An empty User-Agent asks Google Fonts for the uncompressed TrueType face.
    let css = client
        .get(css_url)
        .header("User-Agent", "")
        .send()?
        .error_for_status()?
        .text()?;
    let matcher = regex::Regex::new(r"url\((https://fonts\.gstatic\.com/[^)]+\.ttf)\)")?;
    let url = matcher
        .captures(&css)
        .and_then(|capture| capture.get(1))
        .context("Google Fonts did not return a static Material Symbols TrueType font")?;
    let bytes = font::download_bytes(client, url.as_str())?;
    check_font(font, &bytes)?;
    persist(&cache, &bytes)?;
    Ok(bytes)
}

fn check_font(font: &FontAsset, bytes: &[u8]) -> Result<()> {
    let face = ttf_parser::Face::parse(bytes, 0).context("Invalid Material Symbols font")?;
    ensure!(
        !face.is_variable(),
        "Expected a static Material Symbols font"
    );
    for point in &font.codepoints {
        ensure!(
            char::from_u32(*point)
                .and_then(|glyph| face.glyph_index(glyph))
                .is_some(),
            "The {} font is missing U+{point:X}. Pick another Material Symbol.",
            font.path.display()
        );
    }
    Ok(())
}
