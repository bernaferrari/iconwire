use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::core::symbols::{IconStyle, OutputMode};

pub fn module_path(module: &str) -> PathBuf {
    module
        .split(':')
        .filter(|segment| !segment.is_empty())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub module: Option<String>,
    pub package: Option<String>,
    pub drawable_dir: Option<String>,
    pub icons_dir: Option<String>,
    pub default_style: IconStyle,
    pub default_size: u32,
    pub naming_template: String,
    pub generate_icon_files: bool,
    pub prefer_compose: bool,
    pub output_mode: OutputMode,
    pub compose_icons_version: String,
    pub font_dir: Option<String>,
    pub remove_deprecated_deps: bool,
    pub ignore_icons: Vec<String>,
    pub icon_mappings: std::collections::HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            module: None,
            package: None,
            drawable_dir: None,
            icons_dir: None,
            default_style: IconStyle::Outlined,
            default_size: 24,
            naming_template: "ic_{name}_{style}_{size}".into(),
            generate_icon_files: true,
            prefer_compose: true,
            output_mode: OutputMode::Vector,
            compose_icons_version: "2.2.1".into(),
            font_dir: None,
            remove_deprecated_deps: true,
            ignore_icons: vec![],
            icon_mappings: std::collections::HashMap::new(),
        }
    }
}

/// Keys accepted in the `[flutter]` table of `iconwire.toml`.
pub(crate) const FLUTTER_KEYS: &[&str] = &["file_layout", "file_case"];

/// Settings removed in earlier releases, with what replaced them.
const RENAMED_KEYS: &[(&str, &str)] = &[("generate_app_icons", "generate_icon_files")];
const RENAMED_OUTPUT_MODES: &[(&str, &str)] = &[("compose-icons", "library")];

/// Reject settings IconWire does not read, so a typo or a removed key fails loudly
/// instead of silently falling back to a default.
fn validate_keys(content: &str) -> Result<()> {
    let table: toml::Table = toml::from_str(content)?;
    let known: Vec<String> = match serde_json::to_value(Config::default()) {
        Ok(serde_json::Value::Object(fields)) => fields.keys().cloned().collect(),
        _ => Vec::new(),
    };
    let known: Vec<&str> = known.iter().map(String::as_str).collect();
    let mut problems = Vec::new();
    for (key, value) in &table {
        if key == "flutter" {
            match value.as_table() {
                Some(flutter) => problems.extend(
                    flutter
                        .keys()
                        .filter(|key| !FLUTTER_KEYS.contains(&key.as_str()))
                        .map(|key| unknown_key(&format!("flutter.{key}"), key, FLUTTER_KEYS)),
                ),
                None => problems.push("`flutter` must be a table, such as [flutter]".into()),
            }
        } else if !known.contains(&key.as_str()) {
            problems.push(unknown_key(key, key, &known));
        }
    }
    if let Some(mode) = table.get("output_mode").and_then(toml::Value::as_str) {
        if let Some((_, replacement)) = RENAMED_OUTPUT_MODES.iter().find(|(old, _)| *old == mode) {
            problems.push(format!(
                "output_mode = \"{mode}\" was renamed to \"{replacement}\""
            ));
        }
    }
    anyhow::ensure!(problems.is_empty(), "{}", problems.join("\n"));
    Ok(())
}

fn unknown_key(display: &str, key: &str, known: &[&str]) -> String {
    if let Some((_, replacement)) = RENAMED_KEYS.iter().find(|(old, _)| *old == key) {
        return format!("`{display}` was renamed to `{replacement}`");
    }
    match known
        .iter()
        .map(|candidate| (edit_distance(key, candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min()
    {
        Some((_, suggestion)) => {
            format!("unknown setting `{display}`; did you mean `{suggestion}`?")
        }
        None => format!("unknown setting `{display}`"),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != *cb);
            current.push(substitution.min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[b.len()]
}

impl Config {
    pub fn load(project: &Path) -> Result<Self> {
        let path = project.join("iconwire.toml");
        if path.exists() {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("Failed to read {}", path.display()))?;
            validate_keys(&content).with_context(|| format!("Invalid {}", path.display()))?;
            let config: Config = toml::from_str(&content)
                .with_context(|| format!("Failed to parse {}", path.display()))?;
            Ok(config)
        } else {
            Ok(Config::default())
        }
    }

    pub fn resolve_drawable_dir(&self, project: &Path) -> PathBuf {
        if let Some(dir) = &self.drawable_dir {
            return self.resolve_configured_path(project, dir);
        }
        if let Some(module) = &self.module {
            return project
                .join(module_path(module))
                .join("src/main/res/drawable");
        }
        // Auto-detect first Android module with res/drawable
        for entry in walkdir::WalkDir::new(project)
            .max_depth(4)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            if p.ends_with("src/main/res/drawable") && p.is_dir() {
                return p.to_path_buf();
            }
        }
        project.join("app/src/main/res/drawable")
    }

    pub fn resolve_font_dir(&self, project: &Path) -> PathBuf {
        if let Some(dir) = &self.font_dir {
            return self.resolve_configured_path(project, dir);
        }
        if let Some(module) = &self.module {
            return project.join(module_path(module)).join("src/main/res/font");
        }
        crate::core::font::resolve_font_dir(project, None)
    }

    /// Directory holding one generated Kotlin file per Compose icon.
    pub fn resolve_icons_dir(&self, project: &Path) -> PathBuf {
        if let Some(dir) = &self.icons_dir {
            return self.resolve_configured_path(project, dir);
        }
        if let Some(module) = &self.module {
            return project
                .join(module_path(module))
                .join("src/main/kotlin/ui/icons");
        }
        for entry in walkdir::WalkDir::new(project)
            .max_depth(5)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            if p.ends_with("src/main/kotlin") && p.is_dir() {
                return p.join("ui/icons");
            }
        }
        project.join("app/src/main/kotlin/ui/icons")
    }

    pub fn resolve_symbol_name(&self, compose_name: &str) -> String {
        self.icon_mappings
            .get(compose_name)
            .cloned()
            .unwrap_or_else(|| crate::core::symbols::normalize_icon_name(compose_name))
    }

    fn resolve_configured_path(&self, project: &Path, configured: &str) -> PathBuf {
        let configured = Path::new(configured);
        if configured.is_absolute() {
            return configured.to_path_buf();
        }
        if let Some(module) = &self.module {
            return project.join(module_path(module)).join(configured);
        }
        project.join(configured)
    }

    #[cfg(test)]
    pub fn for_test(module: Option<&str>, icons_dir: Option<&str>) -> Self {
        Config {
            module: module.map(String::from),
            icons_dir: icons_dir.map(String::from),
            ..Config::default()
        }
    }

    pub fn format_drawable_name(
        &self,
        icon_name: &str,
        style: IconStyle,
        filled: bool,
        auto_mirrored: bool,
        size: u32,
    ) -> String {
        let style_str = match (style, filled) {
            (IconStyle::Outlined, true) => "filled".to_owned(),
            (_, true) => format!("{}_filled", style.as_str()),
            (_, false) => style.as_str().to_owned(),
        };
        let name = self
            .naming_template
            .replace("{name}", icon_name)
            .replace("{style}", &style_str)
            .replace("{size}", &size.to_string());
        if auto_mirrored {
            format!("{name}_auto_mirrored")
        } else {
            name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn rejects_unknown_and_renamed_settings_with_hints() {
        let error = validate_keys("outptu_mode = \"xml\"\ngenerate_app_icons = false\nmystery = 1\n[flutter]\nfile_case = \"snake_case\"\nfile_layot = \"compact\"\n")
            .unwrap_err()
            .to_string();
        assert!(error.contains("did you mean `output_mode`"), "{error}");
        assert!(
            error.contains("`generate_app_icons` was renamed to `generate_icon_files`"),
            "{error}"
        );
        assert!(error.contains("unknown setting `mystery`"), "{error}");
        assert!(
            error.contains("`flutter.file_layot`; did you mean `file_layout`"),
            "{error}"
        );
        assert!(!error.contains("file_case"), "{error}");
        let error = validate_keys("output_mode = \"compose-icons\"")
            .unwrap_err()
            .to_string();
        assert!(error.contains("renamed to \"library\""), "{error}");
    }

    #[test]
    fn accepts_every_documented_setting() {
        let example = include_str!("../../iconwire.toml.example");
        validate_keys(example).unwrap();
        validate_keys(include_str!(
            "../../fixtures/sample-compose-app/iconwire.toml"
        ))
        .unwrap();
    }
    #[test]
    fn xml_drawables_distinguish_fill_style_and_rtl() {
        let config = Config::default();
        let mut names = std::collections::HashSet::new();
        for style in [IconStyle::Outlined, IconStyle::Rounded, IconStyle::Sharp] {
            for filled in [false, true] {
                for mirrored in [false, true] {
                    assert!(names.insert(config.format_drawable_name(
                        "arrow_back",
                        style,
                        filled,
                        mirrored,
                        24
                    )));
                }
            }
        }
        assert!(names.contains("ic_arrow_back_filled_24"));
    }

    #[test]
    fn icons_dir_is_module_relative() {
        let config = Config::for_test(Some(":app"), Some("src/main/kotlin/ui/icons"));
        let path = config.resolve_icons_dir(Path::new("/project"));
        assert_eq!(path, Path::new("/project/app/src/main/kotlin/ui/icons"));
    }

    #[test]
    fn icons_dir_defaults_to_the_detected_kotlin_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("app/src/main/kotlin")).unwrap();
        assert_eq!(
            Config::default().resolve_icons_dir(dir.path()),
            dir.path().join("app/src/main/kotlin/ui/icons")
        );
    }

    #[test]
    fn configured_resource_paths_are_module_relative() {
        let config = Config {
            module: Some(":feature:home".into()),
            font_dir: Some("src/main/res/font".into()),
            drawable_dir: Some("src/main/res/drawable".into()),
            ..Config::default()
        };
        assert_eq!(
            config.resolve_font_dir(Path::new("/project")),
            Path::new("/project/feature/home/src/main/res/font")
        );
        assert_eq!(
            config.resolve_drawable_dir(Path::new("/project")),
            Path::new("/project/feature/home/src/main/res/drawable")
        );
    }

    #[test]
    fn icon_mappings_override_compose_names() {
        let mut config = Config::default();
        config
            .icon_mappings
            .insert("Add".into(), "add_circle".into());
        assert_eq!(config.resolve_symbol_name("Add"), "add_circle");
    }
}
