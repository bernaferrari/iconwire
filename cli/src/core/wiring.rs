use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::app_icons::asset_compose_name;
use crate::core::scanner::{mask_kotlin_non_code, IconUsage};
use crate::core::symbols::OutputMode;

pub struct WiringEngine {
    prefer_compose: bool,
    codepoints: HashMap<String, String>,
    usages: Vec<IconUsage>,
    use_app_icons: bool,
    output_mode: OutputMode,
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
    pub(crate) original_content: String,
}

impl WiringEngine {
    pub fn from_usages(
        usages: &[IconUsage],
        use_app_icons: bool,
        output_mode: OutputMode,
        prefer_compose: bool,
        codepoints: &HashMap<String, String>,
        app_icons_package: Option<String>,
    ) -> Self {
        Self {
            prefer_compose,
            codepoints: codepoints.clone(),
            usages: usages.to_vec(),
            use_app_icons,
            output_mode,
            app_icons_package,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn preview_content(
        &self,
        content: &str,
        filter: Option<&HashSet<String>>,
    ) -> (String, Vec<OccurrenceChange>) {
        self.transform_content(content, None, filter)
            .expect("scan matches preview input")
    }

    fn transform_content(
        &self,
        content: &str,
        path: Option<&Path>,
        filter: Option<&HashSet<String>>,
    ) -> Result<(String, Vec<OccurrenceChange>)> {
        let mut selected: Vec<_> = self
            .usages
            .iter()
            .filter(|u| {
                path.is_none_or(|p| u.file == p) && filter.is_none_or(|f| f.contains(&u.match_text))
            })
            .collect();
        selected.sort_by_key(|u| std::cmp::Reverse((u.line, u.column)));
        let mut updated = content.to_owned();
        let mut occurrences = Vec::new();
        let line_starts: Vec<_> = std::iter::once(0)
            .chain(content.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let masked = mask_kotlin_non_code(content);
        let icon_call = Regex::new(r"\bIcon\s*\(\s*(?:imageVector\s*=\s*)?$")?;
        let vector_argument = Regex::new(r"\bimageVector\s*=\s*$")?;
        let named_argument = Regex::new(r"^\s*[\w`]+\s*=")?;
        let mut last_start = content.len();
        for usage in selected {
            let mismatch = || {
                format!(
                    "Source changed at {}:{}:{}. Rescan before applying.",
                    usage.file.display(),
                    usage.line,
                    usage.column
                )
            };
            let line_start = *line_starts
                .get(usage.line.saturating_sub(1))
                .with_context(mismatch)?;
            let line = content[line_start..].split('\n').next().unwrap_or_default();
            let column = line
                .char_indices()
                .nth(usage.column.saturating_sub(1))
                .with_context(mismatch)?
                .0;
            let match_start = line_start + column;
            anyhow::ensure!(
                masked[match_start..].starts_with(&usage.match_text),
                "{}",
                mismatch()
            );
            let mut start = match_start;
            let mut end = start + usage.match_text.len();
            // An imported property can be reported with its surrounding call or named argument.
            if usage.match_text.contains('(') || usage.match_text.contains('=') {
                start += usage
                    .match_text
                    .rfind(&usage.compose_name)
                    .with_context(mismatch)?;
                end = start + usage.compose_name.len();
            }
            let property = asset_compose_name(
                &usage.compose_name,
                usage.icon_style,
                usage.filled,
                usage.auto_mirrored,
                self.output_mode,
            );
            let mut replacement = if self.use_app_icons {
                format!("AppIcons.{property}")
            } else {
                format!("painterResource(R.drawable.{})", usage.suggested_drawable)
            };
            if self.output_mode == OutputMode::Xml {
                if let Some(argument) = vector_argument
                    .find(&masked[..start])
                    .filter(|argument| is_icon_argument(&masked[..argument.start()]))
                {
                    start = argument.start();
                    replacement = format!("painter = {replacement}");
                }
            } else if self.output_mode == OutputMode::Font
                && (self.use_app_icons || self.prefer_compose)
            {
                let wrapper = icon_call.find(&masked[..start]).with_context(|| format!("Font mode needs an Icon call at {}:{}. Use vector mode for ImageVector values.", usage.file.display(), usage.line))?;
                start = wrapper.start();
                let mut args = Vec::new();
                let function = if self.use_app_icons {
                    format!("AppIcons.{property}Icon")
                } else {
                    let glyph = self
                        .codepoints
                        .get(&usage.symbol_name)
                        .map(|v| crate::core::font::kotlin_unicode_literal(v))
                        .transpose()?
                        .unwrap_or_default();
                    args.push(format!("\"{glyph}\""));
                    "MaterialSymbol".to_owned()
                };
                if usage.filled {
                    args.push("filled = true".into());
                }
                if usage.auto_mirrored {
                    args.push("autoMirrored = true".into());
                }
                let remainder = &content[end..];
                let tail = remainder.trim_start();
                if let Some(rest) = tail.strip_prefix(',') {
                    end += remainder.len() - rest.len();
                    replacement = format!("{function}({}", args.join(", "));
                    if !args.is_empty() {
                        replacement.push_str(", ");
                    }
                    if !rest.trim_start().starts_with(')') && !named_argument.is_match(rest) {
                        replacement.push_str("contentDescription = ");
                    }
                } else {
                    anyhow::ensure!(
                        tail.starts_with(')'),
                        "Unsupported Icon argument at {}:{}",
                        usage.file.display(),
                        usage.line
                    );
                    replacement = format!("{function}({}", args.join(", "));
                }
            }
            anyhow::ensure!(
                end <= last_start,
                "Overlapping icon references at {}:{}",
                usage.file.display(),
                usage.line
            );
            occurrences.push(OccurrenceChange {
                line: usage.line,
                old_text: content[start..end].into(),
                new_text: replacement.clone(),
            });
            updated.replace_range(start..end, &replacement);
            last_start = start;
        }
        if self.use_app_icons && !occurrences.is_empty() {
            updated = crate::core::imports::fix_kotlin_imports(
                &updated,
                self.app_icons_package.as_deref(),
            );
        }
        occurrences.reverse();
        Ok((updated, occurrences))
    }

    pub fn preview_file(
        &self,
        path: &Path,
        filter: Option<&HashSet<String>>,
    ) -> Result<Option<FileChange>> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;

        let (new_content, occurrences) = self.transform_content(&content, Some(path), filter)?;

        if content == new_content {
            return Ok(None);
        }

        Ok(Some(FileChange {
            path: path.to_path_buf(),
            original_content: content,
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

/// Check whether the next token starts an argument directly inside an Icon call.
pub(crate) fn is_icon_argument(prefix: &str) -> bool {
    let prefix = prefix.trim_end();
    if !prefix.ends_with(['(', ',']) {
        return false;
    }

    let mut closers = Vec::new();
    for (offset, token) in prefix.char_indices().rev() {
        match token {
            ')' => closers.push('('),
            ']' => closers.push('['),
            '}' => closers.push('{'),
            '(' | '[' | '{' if closers.last() == Some(&token) => {
                closers.pop();
            }
            '(' if closers.is_empty() => {
                let callee = prefix[..offset].trim_end();
                return callee.strip_suffix("Icon").is_some_and(|head| {
                    !head.ends_with(|ch: char| ch.is_alphanumeric() || ch == '_' || ch == '`')
                });
            }
            '(' | '[' | '{' => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::core::scanner::Scanner;

    fn engine_for(content: &str) -> WiringEngine {
        engine_for_mode(content, OutputMode::Font)
    }

    fn engine_for_mode(content: &str, output_mode: OutputMode) -> WiringEngine {
        let scanner = Scanner::new().unwrap();
        let usages = scanner.scan_content(content, &Config::default());
        WiringEngine::from_usages(
            &usages,
            true,
            output_mode,
            true,
            &HashMap::new(),
            Some("com.example.ui.icons".to_string()),
        )
    }

    #[test]
    fn vector_mode_preserves_icon_call_and_image_vector_parameter() {
        let input = r#"import androidx.compose.material.icons.Icons
Icon(imageVector = Icons.Filled.Home, contentDescription = "Home")"#;
        let engine = engine_for_mode(input, OutputMode::Vector);
        let (output, _) = engine.preview_content(input, None);
        assert!(
            output.contains(r#"Icon(imageVector = AppIcons.Home, contentDescription = "Home")"#)
        );
        assert!(!output.contains("AppIcons.Home("));
    }

    #[test]
    fn xml_mode_switches_named_image_vector_parameter_to_painter() {
        let input = r#"import androidx.compose.material.icons.Icons
Icon(imageVector = Icons.Outlined.Search, contentDescription = null)"#;
        let engine = engine_for_mode(input, OutputMode::Xml);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("Icon(painter = AppIcons.OutlinedSearch"));
        assert!(!output.contains("imageVector = AppIcons.OutlinedSearch"));
    }

    #[test]
    fn vector_mode_keeps_filled_and_outlined_variants_distinct() {
        let input = r#"
import androidx.compose.material.icons.Icons
Icon(Icons.Filled.Menu, contentDescription = null)
Icon(Icons.Outlined.Menu, contentDescription = null)
"#;
        let engine = engine_for_mode(input, OutputMode::Vector);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("Icon(AppIcons.Menu, contentDescription = null)"));
        assert!(output.contains("Icon(AppIcons.OutlinedMenu, contentDescription = null)"));
    }

    #[test]
    fn vector_mode_preserves_icon_wrapper_for_aliased_imports() {
        let input = r#"
import androidx.compose.material.icons.filled.Favorite
Icon(Favorite, contentDescription = "Favorite")
"#;
        let engine = engine_for_mode(input, OutputMode::Vector);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("Icon(AppIcons.Favorite, contentDescription = \"Favorite\")"));
        assert!(!output.contains("AppIcons.Favorite contentDescription"));
    }

    #[test]
    fn rewrites_icon_wrapper_to_app_icons_composable() {
        let input = r#"import androidx.compose.material.icons.Icons
Icon(Icons.Filled.Home, contentDescription = "Home")"#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("AppIcons.HomeIcon"));
        assert!(!output.contains("Icons.Filled.Home"));
        assert!(output.contains("contentDescription"));
    }

    #[test]
    fn rewrites_multiline_icon_call() {
        let input = "import androidx.compose.material.icons.Icons\nIcon(\n    Icons.Outlined.Search,\n    contentDescription = null\n)";
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("AppIcons.SearchIcon"));
        assert!(!output.contains("Icons.Outlined.Search"));
        assert!(!output.contains("imageVector"));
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
        let input = r#"import androidx.compose.material.icons.Icons
Icon(Icons.Filled.Home, contentDescription = "Home")"#;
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

    #[test]
    fn preserves_auto_mirroring_in_replacement() {
        let input = r#"import androidx.compose.material.icons.Icons
Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")"#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("AppIcons.ArrowBackIcon"));
        assert!(output.contains("filled = true"));
        assert!(output.contains("autoMirrored = true"));
        assert!(output.contains(r#"contentDescription = "Back""#));
    }

    #[test]
    fn does_not_rewrite_comments_or_string_examples() {
        let input = r#"
import androidx.compose.material.icons.Icons
// Icons.Filled.Home
val example = "Icons.Filled.Home"
Icon(Icons.Filled.Home, contentDescription = null)
"#;
        let engine = engine_for(input);
        let (output, _) = engine.preview_content(input, None);
        assert!(output.contains("// Icons.Filled.Home"));
        assert!(output.contains(r#""Icons.Filled.Home""#));
        assert_eq!(output.matches("AppIcons.HomeIcon").count(), 1);
    }
}
