use anyhow::{bail, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

pub const GITHUB_RAW_BASE: &str =
    "https://raw.githubusercontent.com/google/material-design-icons/master";
pub const GOOGLE_RENDER_BASE: &str = "https://fonts.gstatic.com/render/v1";
pub const USER_AGENT: &str = concat!("iconwire/", env!("CARGO_PKG_VERSION"));
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    ValueEnum,
    Default,
)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum, Default)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    #[default]
    Vector,
    Font,
    Xml,
    #[serde(alias = "compose-icons")]
    Library,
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
        let cache = if let Some(directory) = std::env::var_os("ICONWIRE_CACHE_DIR") {
            PathBuf::from(directory)
        } else {
            dirs::cache_dir()
                .ok_or_else(|| anyhow::anyhow!("Could not determine cache directory"))?
                .join("iconwire")
        }
        .join("symbols-index.json");
        Ok(cache)
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<SymbolSearchResult> {
        let mut results: Vec<_> = self
            .icons
            .iter()
            .filter_map(|icon| {
                fuzzy_score(&icon.name, query).map(|score| SymbolSearchResult {
                    icon: icon.clone(),
                    score,
                    match_kind: match_kind(&icon.name, query),
                })
            })
            .collect();
        results.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.icon.name.cmp(&b.icon.name))
        });
        results.truncate(limit);
        results
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolSearchResult {
    #[serde(flatten)]
    pub icon: SymbolEntry,
    pub score: i32,
    pub match_kind: String,
}

/// Rank exact, prefix/token-prefix, substring, subsequence, and typo matches.
/// Higher scores are better; unrelated names return `None`.
pub fn fuzzy_score(name: &str, query: &str) -> Option<i32> {
    let direct = lexical_score(name, query);
    let alias = semantic_aliases(name)
        .iter()
        .filter_map(|candidate| lexical_score(candidate, query))
        .max()
        .map(|score| score - 400);
    direct.into_iter().chain(alias).max()
}

fn lexical_score(name: &str, query: &str) -> Option<i32> {
    let name = name.trim().to_ascii_lowercase();
    let query = normalize_search_query(query);
    if name.is_empty() || query.is_empty() {
        return None;
    }
    if name == query {
        return Some(10_000);
    }
    if name.starts_with(&query) {
        return Some(9_000 - length_penalty(&name, &query));
    }

    let name_tokens: Vec<_> = name.split('_').filter(|part| !part.is_empty()).collect();
    let query_tokens: Vec<_> = query.split('_').filter(|part| !part.is_empty()).collect();
    if query_tokens.iter().all(|query_token| {
        name_tokens
            .iter()
            .any(|name_token| name_token.starts_with(query_token))
    }) {
        return Some(8_500 - length_penalty(&name, &query));
    }
    if name.contains(&query) {
        return Some(8_000 - length_penalty(&name, &query));
    }
    if query.starts_with(&name) {
        return Some(7_800 - length_penalty(&name, &query));
    }
    if query_tokens.iter().all(|query_token| {
        name_tokens
            .iter()
            .any(|name_token| name_token.contains(query_token))
    }) {
        return Some(7_500 - length_penalty(&name, &query));
    }
    if is_subsequence(&query.replace('_', ""), &name.replace('_', "")) {
        return Some(6_500 - subsequence_gap_penalty(&query, &name));
    }

    let typo_distances: Vec<usize> = query_tokens
        .iter()
        .map(|query_token| {
            name_tokens
                .iter()
                .map(|name_token| levenshtein(query_token, name_token))
                .min()
                .unwrap_or(usize::MAX)
        })
        .collect();
    if typo_distances.iter().all(|distance| *distance <= 2) {
        let typo_distance: usize = typo_distances.iter().sum();
        return Some(5_500 - (typo_distance as i32 * 250) - length_penalty(&name, &query));
    }

    None
}

fn semantic_aliases(name: &str) -> &'static [&'static str] {
    match name {
        "delete" => &["trash", "bin", "remove item"],
        "search" => &["magnifying glass", "magnifier", "find"],
        "settings" => &["gear", "cog", "preferences"],
        "person" | "account_circle" => &["user", "avatar", "profile"],
        "save" => &["disk", "diskette", "store"],
        "favorite" => &["heart", "like"],
        "close" => &["cancel", "dismiss", "x"],
        _ => &[],
    }
}

fn match_kind(name: &str, query: &str) -> String {
    let name = name.to_ascii_lowercase();
    let query = normalize_search_query(query);
    if name == query {
        "exact"
    } else if name.starts_with(&query) {
        "prefix"
    } else if name.contains(&query) {
        "substring"
    } else if is_subsequence(&query.replace('_', ""), &name.replace('_', "")) {
        "subsequence"
    } else {
        "typo"
    }
    .to_string()
}

fn normalize_search_query(query: &str) -> String {
    query
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn length_penalty(name: &str, query: &str) -> i32 {
    name.len().abs_diff(query.len()).min(200) as i32
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = needle.chars();
    let mut next = chars.next();
    for ch in haystack.chars() {
        if next == Some(ch) {
            next = chars.next();
            if next.is_none() {
                return true;
            }
        }
    }
    next.is_none()
}

fn subsequence_gap_penalty(query: &str, name: &str) -> i32 {
    let query = query.replace('_', "");
    let name = name.replace('_', "");
    let mut last = None;
    let mut from = 0;
    let mut gaps = 0;
    for ch in query.chars() {
        let Some(relative) = name[from..].find(ch) else {
            return 1_000;
        };
        let index = from + relative;
        if let Some(previous) = last {
            gaps += index.saturating_sub(previous + 1);
        }
        last = Some(index);
        from = index + ch.len_utf8();
    }
    gaps.min(1_000) as i32
}

fn levenshtein(left: &str, right: &str) -> usize {
    let right_chars: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right_chars.len()).collect();
    for (left_index, left_char) in left.chars().enumerate() {
        let mut current = vec![left_index + 1];
        for (right_index, right_char) in right_chars.iter().enumerate() {
            let substitution = previous[right_index] + usize::from(left_char != *right_char);
            current.push(
                (current[right_index] + 1)
                    .min(previous[right_index + 1] + 1)
                    .min(substitution),
            );
        }
        previous = current;
    }
    previous[right_chars.len()]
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
    if input.contains('_')
        || input
            .chars()
            .all(|c| c.is_lowercase() || c.is_ascii_digit())
    {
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

/// Google Fonts' renderer returns standalone Compose ImageVector source.
pub fn google_kotlin_url(icon_name: &str, style: IconStyle, filled: bool, size: u32) -> String {
    let family = match style {
        IconStyle::Outlined => "Material+Symbols+Outlined",
        IconStyle::Rounded => "Material+Symbols+Rounded",
        IconStyle::Sharp => "Material+Symbols+Sharp",
    };
    let fill = u8::from(filled);
    format!(
        "{GOOGLE_RENDER_BASE}/{family}/{size}dp/{icon_name}.kt?var=opsz,wght,FILL,GRAD,ROND@{size},400,{fill},0,50"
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
        bail!("Invalid icon name '{name}'. Use snake_case (e.g. arrow_back, home)");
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

    #[test]
    fn kotlin_render_url_encodes_axes_and_variant() {
        assert_eq!(
            google_kotlin_url("tune", IconStyle::Rounded, true, 24),
            "https://fonts.gstatic.com/render/v1/Material+Symbols+Rounded/24dp/tune.kt?var=opsz,wght,FILL,GRAD,ROND@24,400,1,0,50"
        );
    }

    #[test]
    fn fuzzy_search_handles_prefix_subsequence_and_typos() {
        assert!(fuzzy_score("trash", "tras").is_some());
        assert!(fuzzy_score("arrow_forward", "arrfor").is_some());
        assert!(fuzzy_score("search", "serach").is_some());
        assert!(fuzzy_score("delete", "tras").is_some());
        assert!(fuzzy_score("calendar_month", "calendar today").is_none());
        assert!(fuzzy_score("settings", "totally unrelated").is_none());
        assert!(fuzzy_score("search", "search") > fuzzy_score("search_off", "search"));
    }
}
