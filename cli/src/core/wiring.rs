use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::scanner::IconUsage;

pub struct WiringEngine {
    replacement_map: HashMap<String, String>,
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
        Self { replacement_map }
    }

    fn transform_content(
        &self,
        content: &str,
        filter: Option<&HashSet<String>>,
    ) -> (String, Vec<OccurrenceChange>) {
        let mut occurrences = Vec::new();
        let mut new_content = content.to_string();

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

            record_replacements(
                content,
                &mut new_content,
                key.as_str(),
                replacement,
                &mut occurrences,
            );
        }

        new_content = fix_icon_call_arguments(&new_content);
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

fn fix_icon_call_arguments(content: &str) -> String {
    let patterns = [
        (
            Regex::new(r#"AppIcons\.(\w+)Icon\(\s*"([^"]*)"\s*\)"#).unwrap(),
            r#"AppIcons.$1Icon(contentDescription = "$2")"#,
        ),
        (
            Regex::new(r#"AppIcons\.(\w+)Icon\(\s*"([^"]*)"\s*,"#).unwrap(),
            r#"AppIcons.$1Icon(contentDescription = "$2","#,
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