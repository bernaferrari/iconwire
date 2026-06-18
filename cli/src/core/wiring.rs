use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::scanner::IconUsage;

pub struct WiringEngine {
    replacement_map: HashMap<String, String>,
    usages: Vec<IconUsage>,
    use_app_icons: bool,
    font_mode: bool,
    app_icons_package: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OccurrenceChange {
    pub line: usize,
    pub old_text: String,
    pub new_text: String,
}

#[derive(Debug, Clone)]
pub struct FileChange {
    pub path: PathBuf,
    pub occurrences: Vec<OccurrenceChange>,
    pub new_content: String,
}

impl WiringEngine {
    pub fn from_usages(
        usages: &[IconUsage],
        use_app_icons: bool,
        font_mode: bool,
        prefer_compose: bool,
        codepoints: &HashMap<String, String>,
        app_icons_package: Option<String>,
    ) -> Self {
        let mut replacement_map = HashMap::new();
        for usage in usages {
            let key = usage.match_text.clone();
            let value = if use_app_icons {
                if font_mode {
                    if usage.filled {
                        format!("AppIcons.{}Icon(filled = true)", usage.compose_name)
                    } else {
                        format!("AppIcons.{}Icon", usage.compose_name)
                    }
                } else {
                    format!("AppIcons.{}", usage.compose_name)
                }
            } else if font_mode && prefer_compose {
                let glyph = codepoints
                    .get(&usage.symbol_name)
                    .and_then(|hex| crate::core::font::kotlin_unicode_literal(hex).ok())
                    .unwrap_or_else(|| "\"\"".into());
                format!("MaterialSymbol({glyph}, ")
            } else {
                format!(
                    "painterResource(R.drawable.{})",
                    usage.suggested_drawable
                )
            };
            replacement_map.entry(key).or_insert(value);
        }
        Self {
            replacement_map,
            usages: usages.to_vec(),
            use_app_icons,
            font_mode,
            app_icons_package,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn preview_content(
        &self,
        content: &str,
        filter: Option<&HashSet<String>>,
    ) -> (String, Vec<OccurrenceChange>) {
        self.transform_content(content, filter)
    }

    fn transform_content(
        &self,
        content: &str,
        filter: Option<&HashSet<String>>,
    ) -> (String, Vec<OccurrenceChange>) {
        let mut occurrences = Vec::new();
        let mut new_content = content.to_string();

        if self.use_app_icons && self.font_mode {
            new_content = rewrite_icon_wrapper_calls(&new_content, &self.usages, filter);
        }

        let mut keys: Vec<&String> = self.replacement_map.keys().collect();
        keys.sort_by_key(|k| std::cmp::Reverse(k.len()));

        for key in keys {
            if let Some(f) = filter {
                if !f.contains(key.as_str()) {
                    continue;
                }
            }
            let replacement = match self.replacement_map.get(key) {
                Some(r) => r,
                None => continue,
            };

            if !(self.use_app_icons && self.font_mode) {
                let icon_call = format!("Icon({key},");
                if new_content.contains(&icon_call) {
                    let icon_replacement = if replacement.contains('(') {
                        format!("{replacement}, ")
                    } else {
                        format!("{replacement}(")
                    };
                    record_replacements(
                        content,
                        &mut new_content,
                        &icon_call,
                        &icon_replacement,
                        &mut occurrences,
                    );
                }
                if let Ok(re) = Regex::new(&format!(r"Icon\s*\(\s*{}\s*,", regex::escape(key))) {
                    let icon_replacement = if replacement.contains('(') {
                        format!("{replacement}, ")
                    } else {
                        format!("{replacement}(")
                    };
                    let positions: Vec<(usize, usize)> = re
                        .find_iter(&new_content)
                        .map(|m| (m.start(), m.end()))
                        .collect();
                    for (start, end) in positions.into_iter().rev() {
                        record_one(
                            content,
                            &mut new_content,
                            start,
                            end,
                            &icon_replacement,
                            &mut occurrences,
                        );
                    }
                }
            }

            record_replacements(
                content,
                &mut new_content,
                key.as_str(),
                replacement,
                &mut occurrences,
            );
        }

        new_content = fix_icon_call_arguments(&new_content);
        if self.use_app_icons {
            new_content = crate::core::imports::fix_kotlin_imports(
                &new_content,
                self.app_icons_package.as_deref(),
            );
        }
        (new_content, occurrences)
    }

    pub fn preview_file(
        &self,
        path: &Path,
        filter: Option<&HashSet<String>>,
    ) -> Result<Option<FileChange>> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;

        let (new_content, occurrences) = self.transform_content(&content, filter);

        if content == new_content {
            return Ok(None);
        }

        Ok(Some(FileChange {
            path: path.to_path_buf(),
            occurrences,
            new_content,
        }))
    }

    pub fn preview_all(
        &self,
        files: &[PathBuf],
        filter: Option<&HashSet<String>>,
    ) -> Result<Vec<FileChange>> {
        let mut changes = Vec::new();
        for file in files {
            if let Some(change) = self.preview_file(file, filter)? {
                changes.push(change);
            }
        }
        Ok(changes)
    }

    pub fn apply_file(
        &self,
        path: &Path,
        dry_run: bool,
        filter: Option<&HashSet<String>>,
    ) -> Result<Option<FileChange>> {
        let change = match self.preview_file(path, filter)? {
            Some(c) => c,
            None => return Ok(None),
        };

        if !dry_run {
            fs::write(path, &change.new_content)
                .with_context(|| format!("Failed to write {}", path.display()))?;
        }

        Ok(Some(change))
    }

    pub fn apply_all(
        &self,
        files: &[PathBuf],
        dry_run: bool,
        filter: Option<&HashSet<String>>,
    ) -> Result<Vec<FileChange>> {
        let mut modified = Vec::new();
        for file in files {
            if let Some(change) = self.apply_file(file, dry_run, filter)? {
                modified.push(change);
            }
        }
        Ok(modified)
    }
}

fn rewrite_icon_wrapper_calls(
    content: &str,
    usages: &[IconUsage],
    filter: Option<&HashSet<String>>,
) -> String {
    let mut result = content.to_string();

    for usage in usages {
        if let Some(f) = filter {
            if !f.contains(usage.match_text.as_str()) {
                continue;
            }
        }

        let replacement = if usage.filled {
            format!("AppIcons.{}Icon(filled = true, ", usage.compose_name)
        } else {
            format!("AppIcons.{}Icon(", usage.compose_name)
        };

        if usage.match_text.starts_with("Icon(") {
            if let Ok(re) = Regex::new(&format!(
                r"Icon\s*\(\s*{}\s*,",
                regex::escape(&usage.compose_name)
            )) {
                result = re.replace_all(&result, replacement.as_str()).to_string();
            }
            continue;
        }

        let escaped = regex::escape(&usage.match_text);
        let patterns = [
            format!(r"(?s)Icon\s*\(\s*{escaped}\s*,"),
            format!(r"(?s)Icon\s*\(\s*imageVector\s*=\s*{escaped}\s*,"),
        ];
        for pattern in patterns {
            if let Ok(re) = Regex::new(&pattern) {
                result = re.replace_all(&result, replacement.as_str()).to_string();
            }
        }
    }

    result
}

fn fix_icon_call_arguments(content: &str) -> String {
    let patterns = [
        (
            Regex::new(r#"AppIcons\.(\w+)Icon\(\s*"([^"]*)"\s*\)"#).unwrap(),
            r#"AppIcons.${1}Icon(contentDescription = "$2")"#,
        ),
        (
            Regex::new(r#"AppIcons\.(\w+)Icon\(\s*"([^"]*)"\s*,"#).unwrap(),
            r#"AppIcons.${1}Icon(contentDescription = "$2","#,
        ),
        (
            Regex::new(r#"AppIcons\.(\w+)Icon\(\s*contentDescription\s*=\s*null\s*\)"#).unwrap(),
            r#"AppIcons.${1}Icon()"#,
        ),
        (
            Regex::new(r#"MaterialSymbol\((\\u[0-9A-Fa-f]{4}),\s*"([^"]*)"\s*\)"#).unwrap(),
            r#"MaterialSymbol($1, contentDescription = "$2")"#,
        ),
        (
            Regex::new(r#"MaterialSymbol\((\\u[0-9A-Fa-f]{4}),\s*"([^"]*)"\s*,"#).unwrap(),
            r#"MaterialSymbol($1, contentDescription = "$2","#,
        ),
    ];

    let mut result = content.to_string();
    for (re, replacement) in patterns {
        result = re.replace_all(&result, replacement).to_string();
    }
    result
}

fn record_one(
    original: &str,
    content: &mut String,
    start: usize,
    end: usize,
    to: &str,
    occurrences: &mut Vec<OccurrenceChange>,
) {
    let from = &content[start..end];
    let line = original.get(..start).unwrap_or(original).matches('\n').count() + 1;
    occurrences.push(OccurrenceChange {
        line,
        old_text: from.to_string(),
        new_text: to.to_string(),
    });
    content.replace_range(start..end, to);
}

fn record_replacements(
    original: &str,
    content: &mut String,
    from: &str,
    to: &str,
    occurrences: &mut Vec<OccurrenceChange>,
) {
    if !content.contains(from) {
        return;
    }
    let mut search_from = 0;
    while let Some(rel_pos) = content[search_from..].find(from) {
        let pos = search_from + rel_pos;
        let line = original.get(..pos).unwrap_or(original).matches('\n').count() + 1;
        occurrences.push(OccurrenceChange {
            line,
            old_text: from.to_string(),
            new_text: to.to_string(),
        });
        search_from = pos + from.len();
    }
    *content = content.replace(from, to);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::core::scanner::Scanner;

    fn engine_for(content: &str) -> WiringEngine {
        let scanner = Scanner::new().unwrap();
        let usages = scanner.scan_content(content, &Config::default());
        WiringEngine::from_usages(
            &usages,
            true,
            true,
            true,
            &HashMap::new(),
            Some("com.example.ui.icons".to_string()),
        )
    }

    #[test]
    fn rewrites_icon_wrapper_to_app_icons_composable() {
        let input = r#"Icon(Icons.Filled.Home, contentDescription = "Home")"#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("AppIcons.HomeIcon"));
        assert!(!output.contains("Icons.Filled.Home"));
        assert!(output.contains("contentDescription"));
    }

    #[test]
    fn rewrites_multiline_icon_call() {
        let input = "Icon(\n    Icons.Outlined.Search,\n    contentDescription = null\n)";
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("AppIcons.SearchIcon"));
        assert!(!output.contains("Icons.Outlined.Search"));
    }

    #[test]
    fn rewrites_aliased_icon_call() {
        let input = r#"
            import androidx.compose.material.icons.filled.Favorite
            Icon(Favorite, contentDescription = "fav")
        "#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("AppIcons.FavoriteIcon"));
    }

    #[test]
    fn preserves_named_content_description() {
        let input = r#"Icon(Icons.Filled.Home, contentDescription = "Home")"#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains(r#"contentDescription = "Home""#));
    }

    #[test]
    fn adds_app_icons_import_and_removes_stale_imports() {
        let input = r#"package com.example.icons

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite

Icon(Icons.Filled.Favorite, contentDescription = "fav")
"#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("import com.example.ui.icons.AppIcons"));
        assert!(!output.contains("material.icons"));
    }
}