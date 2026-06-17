use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::core::symbols::{IconStyle, OutputMode};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub module: Option<String>,
    pub package: Option<String>,
    pub drawable_dir: Option<String>,
    pub app_icons_path: Option<String>,
    pub default_style: IconStyle,
    pub default_size: u32,
    pub naming_template: String,
    pub generate_app_icons: bool,
    pub prefer_compose: bool,
    pub output_mode: OutputMode,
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
            app_icons_path: Some("src/main/kotlin/ui/icons/AppIcons.kt".into()),
            default_style: IconStyle::Outlined,
            default_size: 24,
            naming_template: "ic_{name}_{style}_{size}".into(),
            generate_app_icons: true,
            prefer_compose: true,
            output_mode: OutputMode::Font,
            font_dir: None,
            remove_deprecated_deps: true,
            ignore_icons: vec![],
            icon_mappings: std::collections::HashMap::new(),
        }
    }
}

impl Config {
    pub fn load(project: &Path) -> Result<Self> {
        let path = project.join("iconwire.toml");
        if path.exists() {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("Failed to read {}", path.display()))?;
            let config: Config = toml::from_str(&content)
                .with_context(|| format!("Failed to parse {}", path.display()))?;
            Ok(config)
        } else {
            Ok(Config::default())
        }
    }

    pub fn resolve_drawable_dir(&self, project: &Path) -> PathBuf {
        if let Some(dir) = &self.drawable_dir {
            return project.join(dir);
        }
        if let Some(module) = &self.module {
            let module_path = module.trim_start_matches(':');
            return project.join(module_path).join("src/main/res/drawable");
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
            return project.join(dir);
        }
        if let Some(module) = &self.module {
            let module_path = module.trim_start_matches(':');
            return project.join(module_path).join("src/main/res/font");
        }
        crate::core::font::resolve_font_dir(project, None)
    }

    pub fn resolve_app_icons_path(&self, project: &Path) -> PathBuf {
        if let Some(path) = &self.app_icons_path {
            if let Some(module) = &self.module {
                let module_path = module.trim_start_matches(':');
                return project.join(module_path).join(path);
            }
            return project.join(path);
        }
        if let Some(module) = &self.module {
            let module_path = module.trim_start_matches(':');
            return project
                .join(module_path)
                .join("src/main/kotlin/ui/icons/AppIcons.kt");
        }
        for entry in walkdir::WalkDir::new(project)
            .max_depth(5)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            if p.ends_with("src/main/kotlin") && p.is_dir() {
                return p.join("ui/icons/AppIcons.kt");
            }
        }
        project.join("app/src/main/kotlin/ui/icons/AppIcons.kt")
    }

    pub fn resolve_symbol_name(&self, compose_name: &str) -> String {
        self.icon_mappings
            .get(compose_name)
            .cloned()
            .unwrap_or_else(|| crate::core::symbols::normalize_icon_name(compose_name))
    }

    #[cfg(test)]
    pub fn for_test(module: Option<&str>, app_icons_path: Option<&str>) -> Self {
        let mut config = Config::default();
        config.module = module.map(String::from);
        config.app_icons_path = app_icons_path.map(String::from);
        config
    }

    pub fn format_drawable_name(&self, icon_name: &str, style: IconStyle, filled: bool, size: u32) -> String {
        let style_str = if filled {
            "filled".to_string()
        } else {
            style.as_str().to_string()
        };
        self.naming_template
            .replace("{name}", icon_name)
            .replace("{style}", &style_str)
            .replace("{size}", &size.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn app_icons_path_is_module_relative() {
        let config = Config::for_test(Some(":app"), Some("src/main/kotlin/ui/icons/AppIcons.kt"));
        let path = config.resolve_app_icons_path(Path::new("/project"));
        assert_eq!(
            path,
            Path::new("/project/app/src/main/kotlin/ui/icons/AppIcons.kt")
        );
    }

    #[test]
    fn icon_mappings_override_compose_names() {
        let mut config = Config::default();
        config.icon_mappings.insert("Add".into(), "add_circle".into());
        assert_eq!(config.resolve_symbol_name("Add"), "add_circle");
    }
}