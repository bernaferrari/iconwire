use anyhow::{bail, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

pub const GITHUB_RAW_BASE: &str =
    "https://raw.githubusercontent.com/google/material-design-icons/master";
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ValueEnum, Default)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    #[default]
    Outlined,
    Rounded,
    Sharp,
}

impl IconStyle {
    pub fn folder_name(self) -> &'static str {
        match self {
            IconStyle::Outlined => "materialsymbolsoutlined",
            IconStyle::Rounded => "materialsymbolsrounded",
            IconStyle::Sharp => "materialsymbolssharp",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            IconStyle::Outlined => "outlined",
            IconStyle::Rounded => "rounded",
            IconStyle::Sharp => "sharp",
        }
    }

    pub fn from_compose_style(s: &str) -> (Self, bool) {
        match s {
            "Filled" | "Default" => (IconStyle::Outlined, true),
            "Outlined" => (IconStyle::Outlined, false),
            "Rounded" => (IconStyle::Rounded, false),
            "Sharp" => (IconStyle::Sharp, false),
            // TwoTone has no Material Symbols equivalent — migrate as outlined unfilled
            "TwoTone" => (IconStyle::Outlined, false),
            _ => (IconStyle::Outlined, false),
        }
    }
}

impl fmt::Display for IconStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    #[default]
    Font,
    Xml,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolEntry {
    pub name: String,
    #[serde(default)]
    pub codepoint: String,
    #[serde(default)]
    pub styles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolIndex {
    pub version: u32,
    pub updated_at: String,
    pub icons: Vec<SymbolEntry>,
}

impl SymbolIndex {
    pub fn cache_path() -> Result<PathBuf> {
        let cache = dirs::cache_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine cache directory"))?
            .join("iconwire")
            .join("symbols-index.json");
        Ok(cache)
    }
}

/// Convert PascalCase Compose icon names to snake_case symbol names.
/// e.g. ArrowBack -> arrow_back, Home -> home
pub fn pascal_to_snake(name: &str) -> String {
    let mut result = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                result.push('_');
            }
            result.push(ch.to_lowercase().next().unwrap());
        } else {
            result.push(ch);
        }
    }
    result
}

/// Normalize user input to snake_case symbol name
pub fn normalize_icon_name(input: &str) -> String {
    if input.contains('_') || input.chars().all(|c| c.is_lowercase() || c.is_ascii_digit()) {
        input.to_lowercase()
    } else {
        pascal_to_snake(input)
    }
}

pub fn github_xml_url(icon_name: &str, style: IconStyle, filled: bool, size: u32) -> String {
    let variant = if filled {
        format!("{icon_name}_fill1_{size}px.xml")
    } else {
        format!("{icon_name}_{size}px.xml")
    };
    format!(
        "{GITHUB_RAW_BASE}/symbols/android/{icon_name}/{folder}/{variant}",
        folder = style.folder_name()
    )
}

pub fn github_svg_url(icon_name: &str, style: IconStyle, filled: bool) -> String {
    let variant = if filled { "fill1" } else { "24" };
    format!(
        "{GITHUB_RAW_BASE}/symbols/web/{icon_name}/{folder}/{icon_name}_{variant}.svg",
        folder = style.folder_name()
    )
}

pub fn validate_icon_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("Icon name cannot be empty");
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        bail!(
            "Invalid icon name '{name}'. Use snake_case (e.g. arrow_back, home)"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pascal_to_snake_converts_compose_names() {
        assert_eq!(pascal_to_snake("ArrowBack"), "arrow_back");
        assert_eq!(pascal_to_snake("Home"), "home");
        assert_eq!(pascal_to_snake("AddCircle"), "add_circle");
    }

    #[test]
    fn normalize_accepts_snake_case() {
        assert_eq!(normalize_icon_name("arrow_back"), "arrow_back");
        assert_eq!(normalize_icon_name("Home"), "home");
    }

    #[test]
    fn filled_maps_to_outlined_filled() {
        let (style, filled) = IconStyle::from_compose_style("Filled");
        assert_eq!(style, IconStyle::Outlined);
        assert!(filled);
    }

    #[test]
    fn two_tone_maps_to_outlined_unfilled() {
        let (style, filled) = IconStyle::from_compose_style("TwoTone");
        assert_eq!(style, IconStyle::Outlined);
        assert!(!filled);
    }
}