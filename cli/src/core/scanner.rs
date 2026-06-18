use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::Config;
use crate::core::gradle::DeprecatedDep;
use crate::core::symbols::IconStyle;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconUsage {
    pub compose_name: String,
    pub symbol_name: String,
    pub style: String,
    pub icon_style: IconStyle,
    pub filled: bool,
    pub file: PathBuf,
    pub line: usize,
    pub column: usize,
    pub match_text: String,
    pub suggested_drawable: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub project: PathBuf,
    pub deprecated_deps: Vec<DeprecatedDep>,
    pub usages: Vec<IconUsage>,
    pub unique_icons: Vec<String>,
}

struct ImportAlias {
    style: String,
}

pub struct Scanner {
    icons_regex: Regex,
    fqn_regex: Regex,
    import_regex: Regex,
    aliased_icon_call_regex: Regex,
    aliased_reference_regex: Regex,
    image_vector_regex: Regex,
    icon_image_vector_regex: Regex,
    extensions: HashSet<String>,
}

impl Scanner {
    pub fn new() -> Result<Self> {
        Ok(Self {
            icons_regex: Regex::new(
                r"Icons\.(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            fqn_regex: Regex::new(
                r"androidx\.compose\.material\.icons\.(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            import_regex: Regex::new(
                r"import\s+androidx\.compose\.material\.icons\.(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            aliased_icon_call_regex: Regex::new(r"Icon\s*\(\s*([A-Z][a-zA-Z0-9]*)\s*[,)]")?,
            aliased_reference_regex: Regex::new(
                r"(?:imageVector|painter|icon)\s*=\s*([A-Z][a-zA-Z0-9]*)\b",
            )?,
            image_vector_regex: Regex::new(
                r"imageVector\s*=\s*Icons\.(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            icon_image_vector_regex: Regex::new(
                r"Icon\s*\(\s*imageVector\s*=\s*Icons\.(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            extensions: ["kt", "kts", "java"]
                .into_iter()
                .map(String::from)
                .collect(),
        })
    }

    pub fn scan(&self, project: &Path, config: &Config) -> Result<ScanReport> {
        let deprecated_deps = crate::core::gradle::find_deprecated_deps(project)?;
        let mut usages = Vec::new();
        let search_root = if let Some(m) = &config.module {
            let module_path = m.trim_start_matches(':');
            project.join(module_path)
        } else {
            project.to_path_buf()
        };

        for entry in WalkDir::new(&search_root)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let path = entry.path();
            if !self.should_scan(path) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(path) {
                usages.extend(self.scan_file(path, &content, config));
            }
        }

        let unique_icons: Vec<String> = usages
            .iter()
            .map(|u| u.symbol_name.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();

        Ok(ScanReport {
            project: project.to_path_buf(),
            deprecated_deps,
            usages,
            unique_icons,
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn scan_content(&self, content: &str, config: &Config) -> Vec<IconUsage> {
        self.scan_file(Path::new("scan.kt"), content, config)
    }

    fn scan_file(&self, path: &Path, content: &str, config: &Config) -> Vec<IconUsage> {
        let mut usages = Vec::new();
        let mut seen = HashSet::new();

        for (style_str, compose_name, match_text, offset) in self.icon_image_vector_matches(content)
        {
            self.push_usage(
                path,
                content,
                config,
                &mut usages,
                &mut seen,
                &style_str,
                compose_name,
                match_text,
                offset,
            );
        }

        for (style_str, compose_name, match_text, offset) in self.image_vector_matches(content) {
            self.push_usage(
                path,
                content,
                config,
                &mut usages,
                &mut seen,
                &style_str,
                compose_name,
                match_text,
                offset,
            );
        }

        for (style_str, compose_name, match_text, offset) in self.direct_matches(content) {
            self.push_usage(
                path,
                content,
                config,
                &mut usages,
                &mut seen,
                &style_str,
                compose_name,
                match_text,
                offset,
            );
        }

        for (style_str, compose_name, match_text, offset) in self.fqn_matches(content) {
            if is_import_line(content, offset) {
                continue;
            }
            self.push_usage(
                path,
                content,
                config,
                &mut usages,
                &mut seen,
                &style_str,
                compose_name,
                match_text,
                offset,
            );
        }

        let aliases = self.parse_import_aliases(content);
        if !aliases.is_empty() {
            for (compose_name, match_text, offset) in
                self.aliased_matches(content, &aliases)
            {
                let alias = aliases.get(&compose_name).expect("alias exists");
                self.push_usage(
                    path,
                    content,
                    config,
                    &mut usages,
                    &mut seen,
                    &alias.style,
                    compose_name,
                    match_text,
                    offset,
                );
            }
        }

        usages.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.line.cmp(&b.line))
                .then(a.compose_name.cmp(&b.compose_name))
        });
        usages.dedup_by(|a, b| {
            a.file == b.file && a.line == b.line && a.compose_name == b.compose_name
        });
        usages
    }

    fn icon_image_vector_matches(&self, content: &str) -> Vec<(String, String, String, usize)> {
        self.icon_image_vector_regex
            .captures_iter(content)
            .map(|cap| {
                let style = cap.get(1).map(|m| m.as_str()).unwrap_or("Default");
                let name = cap.get(2).map(|m| m.as_str()).unwrap_or("");
                let icons_ref = format!("Icons.{style}.{name}");
                let offset = cap.get(0).map(|m| m.start()).unwrap_or(0);
                (
                    style.to_string(),
                    name.to_string(),
                    icons_ref,
                    offset,
                )
            })
            .collect()
    }

    fn image_vector_matches(&self, content: &str) -> Vec<(String, String, String, usize)> {
        self.image_vector_regex
            .captures_iter(content)
            .map(|cap| {
                let style = cap.get(1).map(|m| m.as_str()).unwrap_or("Default").to_string();
                let name = cap.get(2).map(|m| m.as_str()).unwrap_or("").to_string();
                let text = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_string();
                let offset = cap.get(0).map(|m| m.start()).unwrap_or(0);
                (style, name, text, offset)
            })
            .collect()
    }

    fn direct_matches(&self, content: &str) -> Vec<(String, String, String, usize)> {
        self.icons_regex
            .captures_iter(content)
            .map(|cap| {
                let style = cap.get(1).map(|m| m.as_str()).unwrap_or("Default").to_string();
                let name = cap.get(2).map(|m| m.as_str()).unwrap_or("").to_string();
                let text = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_string();
                let offset = cap.get(0).map(|m| m.start()).unwrap_or(0);
                (style, name, text, offset)
            })
            .collect()
    }

    fn fqn_matches(&self, content: &str) -> Vec<(String, String, String, usize)> {
        self.fqn_regex
            .captures_iter(content)
            .map(|cap| {
                let pkg_style = cap.get(1).map(|m| m.as_str()).unwrap_or("outlined");
                let style = package_style_to_compose(pkg_style);
                let name = cap.get(2).map(|m| m.as_str()).unwrap_or("").to_string();
                let text = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_string();
                let offset = cap.get(0).map(|m| m.start()).unwrap_or(0);
                (style, name, text, offset)
            })
            .collect()
    }

    fn parse_import_aliases(&self, content: &str) -> HashMap<String, ImportAlias> {
        let mut aliases = HashMap::new();
        for cap in self.import_regex.captures_iter(content) {
            let pkg_style = cap.get(1).map(|m| m.as_str()).unwrap_or("outlined");
            let compose_name = cap.get(2).map(|m| m.as_str()).unwrap_or("").to_string();
            let style = package_style_to_compose(pkg_style);
            aliases.insert(
                compose_name.clone(),
                ImportAlias { style },
            );
        }
        aliases
    }

    fn aliased_matches(
        &self,
        content: &str,
        aliases: &HashMap<String, ImportAlias>,
    ) -> Vec<(String, String, usize)> {
        let mut matches = Vec::new();
        for regex in [&self.aliased_icon_call_regex, &self.aliased_reference_regex] {
            for cap in regex.captures_iter(content) {
                let compose_name = cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
                if !aliases.contains_key(&compose_name) {
                    continue;
                }
                let text = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_string();
                let offset = cap.get(0).map(|m| m.start()).unwrap_or(0);
                matches.push((compose_name, text, offset));
            }
        }
        matches
    }

    #[allow(clippy::too_many_arguments)]
    fn push_usage(
        &self,
        path: &Path,
        content: &str,
        config: &Config,
        usages: &mut Vec<IconUsage>,
        seen: &mut HashSet<(usize, String)>,
        style_str: &str,
        compose_name: String,
        match_text: String,
        offset: usize,
    ) {
        let (icon_style, filled) = IconStyle::from_compose_style(style_str);
        let symbol_name = config.resolve_symbol_name(&compose_name);

        if config.ignore_icons.contains(&symbol_name) {
            return;
        }

        let key = (offset, match_text.clone());
        if !seen.insert(key) {
            return;
        }

        let line_col = find_line_col(content, offset);
        let suggested_drawable =
            config.format_drawable_name(&symbol_name, icon_style, filled, config.default_size);

        usages.push(IconUsage {
            compose_name,
            symbol_name,
            style: style_str.to_string(),
            icon_style,
            filled,
            file: path.to_path_buf(),
            line: line_col.0,
            column: line_col.1,
            match_text,
            suggested_drawable,
        });
    }

    fn should_scan(&self, path: &Path) -> bool {
        if path.components().any(|c| {
            let s = c.as_os_str().to_string_lossy();
            s == "build" || s == ".gradle" || s == ".git" || s == "node_modules"
        }) {
            return false;
        }
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| self.extensions.contains(e))
            .unwrap_or(false)
    }
}

fn is_import_line(content: &str, offset: usize) -> bool {
    let line_start = content[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = content[offset..]
        .find('\n')
        .map(|i| offset + i)
        .unwrap_or(content.len());
    content[line_start..line_end].trim().starts_with("import ")
}

fn package_style_to_compose(pkg_style: &str) -> String {
    match pkg_style.to_lowercase().as_str() {
        "filled" => "Filled".to_string(),
        "outlined" => "Outlined".to_string(),
        "rounded" => "Rounded".to_string(),
        "sharp" => "Sharp".to_string(),
        "twotone" => "TwoTone".to_string(),
        _ => "Default".to_string(),
    }
}

fn find_line_col(content: &str, byte_offset: usize) -> (usize, usize) {
    let safe_offset = byte_offset.min(content.len());
    let before = &content[..safe_offset];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = content[line_start..safe_offset].chars().count() + 1;
    (line, col)
}

/// Filter usages by compose name (PascalCase) or symbol name (snake_case).
pub fn filter_usages(usages: &[IconUsage], icons: &[String]) -> Vec<IconUsage> {
    if icons.is_empty() {
        return usages.to_vec();
    }

    let targets: HashSet<String> = icons
        .iter()
        .flat_map(|i| {
            let snake = crate::core::symbols::normalize_icon_name(i);
            vec![snake.clone(), i.to_lowercase(), i.clone()]
        })
        .collect();

    usages
        .iter()
        .filter(|u| {
            targets.contains(&u.symbol_name)
                || targets.contains(&u.compose_name)
                || icons.iter().any(|i| u.compose_name.eq_ignore_ascii_case(i))
        })
        .cloned()
        .collect()
}

pub fn group_usages_by_icon(usages: &[IconUsage]) -> HashMap<String, Vec<&IconUsage>> {
    let mut map: HashMap<String, Vec<&IconUsage>> = HashMap::new();
    for usage in usages {
        let key = format!(
            "{}:{}:{}",
            usage.symbol_name,
            usage.icon_style.as_str(),
            usage.filled
        );
        map.entry(key).or_default().push(usage);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use std::path::Path;

    #[test]
    fn finds_icons_dot_notation() {
        let scanner = Scanner::new().unwrap();
        let content = r#"
            Icon(Icons.Filled.Home, contentDescription = null)
            Icon(Icons.Outlined.Search, contentDescription = null)
        "#;
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 2);
        assert!(usages.iter().any(|u| u.compose_name == "Home" && u.filled));
    }

    #[test]
    fn finds_fqn_references() {
        let scanner = Scanner::new().unwrap();
        let content = "val icon = androidx.compose.material.icons.filled.Favorite";
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 1);
        assert_eq!(usages[0].compose_name, "Favorite");
        assert!(usages[0].filled);
    }

    #[test]
    fn finds_icons_in_multiline_icon_call() {
        let scanner = Scanner::new().unwrap();
        let content = "Icon(\n    Icons.Outlined.Search,\n    contentDescription = null\n)";
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 1);
        assert_eq!(usages[0].compose_name, "Search");
    }

    #[test]
    fn finds_aliased_import_usage() {
        let scanner = Scanner::new().unwrap();
        let content = r#"
            import androidx.compose.material.icons.filled.Home
            @Composable fun Demo() {
                Icon(Home, contentDescription = null)
            }
        "#;
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 1);
        assert_eq!(usages[0].compose_name, "Home");
        assert_eq!(usages[0].match_text, "Icon(Home,");
    }
}