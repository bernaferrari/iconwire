use anyhow::{ensure, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::Config;
use crate::core::compose_icons::{variant_for_receiver, SymbolImports};
use crate::core::gradle::DeprecatedDep;
use crate::core::icon_files::snake_to_pascal;
use crate::core::symbols::{IconStyle, OutputMode};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconUsage {
    pub compose_name: String,
    pub symbol_name: String,
    pub style: String,
    pub icon_style: IconStyle,
    pub filled: bool,
    #[serde(default)]
    pub auto_mirrored: bool,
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
    #[serde(default)]
    pub out_of_scope_deprecated_deps: Vec<DeprecatedDep>,
    pub usages: Vec<IconUsage>,
    pub unique_icons: Vec<String>,
}

struct ImportAlias {
    property: String,
    style: String,
    auto_mirrored: bool,
}

pub struct Scanner {
    icons_regex: Regex,
    receiver_import: Regex,
    shadowed_receiver: Regex,
    fqn_regex: Regex,
    import_regex: Regex,
    aliased_icon_call_regex: Regex,
    aliased_reference_regex: Regex,
    extensions: HashSet<String>,
}

impl Scanner {
    pub fn new() -> Result<Self> {
        Ok(Self {
            icons_regex: Regex::new(
                r"\b(?P<receiver>(?:androidx\.compose\.material\.icons\.Icons|[A-Za-z_][A-Za-z0-9_]*))\.(?:(AutoMirrored)\.)?(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            receiver_import: Regex::new(
                r"(?m)^[ \t]*import[ \t]+androidx\.compose\.material\.icons\.(?:Icons(?:[ \t]+as[ \t]+([A-Za-z_][A-Za-z0-9_]*))?|\*)[ \t]*;?[ \t]*\r?$",
            )?,
            shadowed_receiver: Regex::new(
                r"\b(?:object|class|typealias|val|var)\s+([A-Za-z_][A-Za-z0-9_]*)|\b([A-Za-z_][A-Za-z0-9_]*)\s*:",
            )?,
            fqn_regex: Regex::new(
                r"androidx\.compose\.material\.icons\.(?:(automirrored)\.)?(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)",
            )?,
            import_regex: Regex::new(
                r"(?m)^[ \t]*import[ \t]+androidx\.compose\.material\.icons\.(?:(automirrored)\.)?(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)(?:[ \t]+as[ \t]+([A-Za-z_][A-Za-z0-9_]*))?[ \t]*;?[ \t]*\r?$",
            )?,
            aliased_icon_call_regex: Regex::new(r"Icon\s*\(\s*([A-Z][a-zA-Z0-9]*)\s*[,)]")?,
            aliased_reference_regex: Regex::new(
                r"(?:imageVector|painter|icon)\s*=\s*([A-Z][a-zA-Z0-9]*)\b",
            )?,
            extensions: ["kt", "kts", "java"]
                .into_iter()
                .map(String::from)
                .collect(),
        })
    }

    pub fn scan(&self, project: &Path, config: &Config) -> Result<ScanReport> {
        let search_root = config.module.as_ref().map_or_else(
            || project.to_path_buf(),
            |module| project.join(crate::config::module_path(module)),
        );
        let (deprecated_deps, out_of_scope_deprecated_deps) =
            crate::core::gradle::find_deprecated_deps(project)?
                .into_iter()
                .partition(|dep| {
                    config.module.is_none()
                        || (dep.file.parent() == Some(search_root.as_path())
                            && dep
                                .file
                                .extension()
                                .is_some_and(|ext| ext == "gradle" || ext == "kts"))
                });
        let mut usages = Vec::new();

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

        usages.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.line.cmp(&b.line))
                .then(a.column.cmp(&b.column))
                .then(a.compose_name.cmp(&b.compose_name))
        });
        let mut unique_icons: Vec<String> = usages
            .iter()
            .map(|u| u.symbol_name.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        unique_icons.sort();

        Ok(ScanReport {
            project: project.to_path_buf(),
            deprecated_deps,
            out_of_scope_deprecated_deps,
            usages,
            unique_icons,
        })
    }

    pub fn scan_compose_symbols(&self, project: &Path, config: &Config) -> Result<ScanReport> {
        let search_root = config.module.as_ref().map_or_else(
            || project.to_path_buf(),
            |module| project.join(crate::config::module_path(module)),
        );
        let icons_dir = config.resolve_icons_dir(project);
        let import_parser = SymbolImports::new()?;
        let reference = Regex::new(
            r"([A-Za-z_][A-Za-z0-9_]*|`[A-Za-z0-9_]+`)[ \t]*\.[ \t]*([A-Za-z]+)[ \t]*\.[ \t]*([A-Za-z_][A-Za-z0-9_]*|`[A-Za-z0-9_]+`)",
        )?;
        let named_vector = Regex::new(r"\bimageVector\s*=\s*$")?;
        let mut usages = Vec::new();
        for entry in WalkDir::new(&search_root)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if !entry.file_type().is_file()
                || !self.should_scan(path)
                || path.parent() == Some(icons_dir.as_path())
                || !matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("kt" | "kts")
                )
            {
                continue;
            }
            let content = fs::read_to_string(path)?;
            if !content.contains("com.composables.icons.materialsymbols.") {
                continue;
            }
            let searchable = mask_kotlin_non_code(&content);
            let roots: HashSet<_> = searchable
                .lines()
                .filter_map(|line| import_parser.receiver(line))
                .collect();
            let imports: Vec<_> = searchable
                .lines()
                .filter_map(|line| import_parser.import(line))
                .collect();
            for capture in reference.captures_iter(&searchable) {
                let token = capture.get(0).expect("complete symbol match");
                let Some(variant) = variant_for_receiver(&capture[2]) else {
                    continue;
                };
                if content[token.range()] != *token.as_str()
                    || !roots.contains(&capture[1])
                    || is_import_line(&searchable, token.start())
                    || searchable[..token.start()].trim_end().ends_with('.')
                {
                    continue;
                }
                let local = &capture[3];
                let Some(imported) = imports
                    .iter()
                    .find(|item| item.variant == variant && item.local_name == local)
                    .or_else(|| {
                        local
                            .starts_with(|ch: char| ch.is_ascii_uppercase() || ch == '`')
                            .then(|| {
                                imports
                                    .iter()
                                    .find(|item| item.variant == variant && item.local_name == "*")
                            })
                            .flatten()
                    })
                else {
                    continue;
                };
                let property = if imported.local_name == "*" {
                    local
                } else {
                    imported.property
                };
                let name = property.trim_matches('`').to_ascii_lowercase();
                let compose_name = snake_to_pascal(&name);
                let symbol_name = config
                    .icon_mappings
                    .get(&compose_name)
                    .cloned()
                    .unwrap_or(name);
                if config.ignore_icons.contains(&symbol_name) {
                    continue;
                }
                let (line, column) = find_line_col(&content, token.start());
                if config.output_mode == OutputMode::Xml {
                    let prefix = &searchable[..token.start()];
                    let prefix = named_vector
                        .find(prefix)
                        .map_or(prefix, |argument| &prefix[..argument.start()]);
                    ensure!(crate::core::wiring::is_icon_argument(prefix) && searchable[token.end()..].trim_start().starts_with([',', ')']),
                        "{}:{line}:{column} uses an ImageVector outside a direct Icon argument. Choose `--to vector` for ImageVector values.", path.display());
                }
                usages.push(IconUsage {
                    compose_name,
                    suggested_drawable: config.format_drawable_name(
                        &symbol_name,
                        variant.style,
                        variant.filled,
                        false,
                        config.default_size,
                    ),
                    symbol_name,
                    style: variant.receiver().into(),
                    icon_style: variant.style,
                    filled: variant.filled,
                    auto_mirrored: false,
                    file: path.to_path_buf(),
                    line,
                    column,
                    match_text: content[token.range()].into(),
                });
            }
        }
        let unique_icons = usages
            .iter()
            .map(|usage| usage.symbol_name.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        Ok(ScanReport {
            project: project.to_path_buf(),
            usages,
            unique_icons,
            deprecated_deps: Vec::new(),
            out_of_scope_deprecated_deps: Vec::new(),
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn scan_content(&self, content: &str, config: &Config) -> Vec<IconUsage> {
        self.scan_file(Path::new("scan.kt"), content, config)
    }

    fn scan_file(&self, path: &Path, content: &str, config: &Config) -> Vec<IconUsage> {
        let mut usages = Vec::new();
        let mut seen = HashSet::new();
        let searchable = mask_kotlin_non_code(content);

        let aliases = self.parse_import_aliases(&searchable);
        for (style_str, compose_name, match_text, offset, auto_mirrored) in
            self.direct_matches(&searchable)
        {
            if is_import_line(&searchable, offset) {
                continue;
            }
            let compose_name = aliases
                .get(&compose_name)
                .filter(|alias| {
                    (alias.style == style_str
                        || (style_str == "Default" && alias.style == "Filled"))
                        && alias.auto_mirrored == auto_mirrored
                })
                .map_or(compose_name, |alias| alias.property.clone());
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
                auto_mirrored,
            );
        }

        for (style_str, compose_name, match_text, offset, auto_mirrored) in
            self.fqn_matches(&searchable)
        {
            if is_import_line(&searchable, offset) {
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
                auto_mirrored,
            );
        }

        if !aliases.is_empty() {
            for (compose_name, match_text, offset) in self.aliased_matches(&searchable, &aliases) {
                let alias = aliases.get(&compose_name).expect("alias exists");
                let (match_text, offset) = if alias.property == compose_name {
                    (match_text, offset)
                } else {
                    let start = match_text.rfind(&compose_name).expect("matched alias");
                    (compose_name, offset + start)
                };
                self.push_usage(
                    path,
                    content,
                    config,
                    &mut usages,
                    &mut seen,
                    &alias.style,
                    alias.property.clone(),
                    match_text,
                    offset,
                    alias.auto_mirrored,
                );
            }
        }

        usages.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.line.cmp(&b.line))
                .then(a.column.cmp(&b.column))
                .then(a.compose_name.cmp(&b.compose_name))
        });
        usages
    }

    fn direct_matches(&self, content: &str) -> Vec<(String, String, String, usize, bool)> {
        let mut receivers: HashSet<&str> = self
            .receiver_import
            .captures_iter(content)
            .map(|cap| cap.get(1).map_or("Icons", |m| m.as_str()))
            .collect();
        // An explicit import wins over a Material star import.
        for line in content.lines().map(str::trim) {
            let Some(import) = line.strip_prefix("import ") else {
                continue;
            };
            let mut parts = import.trim_end_matches(';').split_whitespace();
            let Some(path) = parts.next() else {
                continue;
            };
            if path == "androidx.compose.material.icons.Icons" {
                continue;
            }
            if let Some(name) = parts.nth(1).or_else(|| path.rsplit('.').next()) {
                receivers.remove(name);
            }
        }
        for cap in self.shadowed_receiver.captures_iter(content) {
            if let Some(name) = cap.get(1).or_else(|| cap.get(2)) {
                receivers.remove(name.as_str());
            }
        }
        self.icons_regex
            .captures_iter(content)
            .filter_map(|cap| {
                let token = cap.get(0)?;
                let receiver = cap.name("receiver")?.as_str();
                if content[..token.start()].trim_end().ends_with('.')
                    || (receiver != "androidx.compose.material.icons.Icons"
                        && !receivers.contains(receiver))
                {
                    return None;
                }
                Some((
                    cap[3].to_owned(),
                    cap[4].to_owned(),
                    token.as_str().to_owned(),
                    token.start(),
                    cap.get(2).is_some(),
                ))
            })
            .collect()
    }

    fn fqn_matches(&self, content: &str) -> Vec<(String, String, String, usize, bool)> {
        self.fqn_regex
            .captures_iter(content)
            .map(|cap| {
                let auto_mirrored = cap.get(1).is_some();
                let pkg_style = cap.get(2).map(|m| m.as_str()).unwrap_or("outlined");
                let style = package_style_to_compose(pkg_style);
                let name = cap.get(3).map(|m| m.as_str()).unwrap_or("").to_string();
                let text = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_string();
                let offset = cap.get(0).map(|m| m.start()).unwrap_or(0);
                (style, name, text, offset, auto_mirrored)
            })
            .collect()
    }

    fn parse_import_aliases(&self, content: &str) -> HashMap<String, ImportAlias> {
        let mut aliases = HashMap::new();
        for cap in self.import_regex.captures_iter(content) {
            let auto_mirrored = cap.get(1).is_some();
            let pkg_style = cap.get(2).map(|m| m.as_str()).unwrap_or("outlined");
            let compose_name = cap.get(3).map(|m| m.as_str()).unwrap_or("").to_string();
            let style = package_style_to_compose(pkg_style);
            aliases.insert(
                cap.get(4)
                    .map_or(compose_name.as_str(), |v| v.as_str())
                    .to_owned(),
                ImportAlias {
                    property: compose_name,
                    style,
                    auto_mirrored,
                },
            );
        }
        for cap in self.shadowed_receiver.captures_iter(content) {
            if let Some(name) = cap.get(1).or_else(|| cap.get(2)) {
                aliases.remove(name.as_str());
            }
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
        auto_mirrored: bool,
    ) {
        let (icon_style, filled) = IconStyle::from_compose_style(style_str);
        let icon_style = if style_str == "Default" {
            config.default_style
        } else {
            icon_style
        };
        let symbol_name = config.resolve_symbol_name(&compose_name);

        if config.ignore_icons.contains(&symbol_name) {
            return;
        }

        let key = (offset, match_text.clone());
        if !seen.insert(key) {
            return;
        }

        let line_col = find_line_col(content, offset);
        let suggested_drawable = config.format_drawable_name(
            &symbol_name,
            icon_style,
            filled,
            auto_mirrored,
            config.default_size,
        );

        usages.push(IconUsage {
            compose_name,
            symbol_name,
            style: style_str.to_string(),
            icon_style,
            filled,
            auto_mirrored,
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

/// Mask comments and literal text, preserving byte offsets and executable string templates.
/// This keeps regex scanning/rewrite coordinates stable without matching examples or text.
pub(crate) fn mask_kotlin_non_code(content: &str) -> String {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Code,
        Template(usize),
        LineComment,
        BlockComment(usize),
        String,
        TripleString,
        Char,
    }

    let bytes = content.as_bytes();
    let mut output = bytes.to_vec();
    let mut state = State::Code;
    let mut parents = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let starts = |needle: &[u8]| bytes.get(index..index + needle.len()) == Some(needle);
        match state {
            State::Code | State::Template(_) if starts(b"//") => {
                output[index] = b' ';
                output[index + 1] = b' ';
                index += 2;
                parents.push(state);
                state = State::LineComment;
            }
            State::Code | State::Template(_) if starts(b"/*") => {
                output[index] = b' ';
                output[index + 1] = b' ';
                index += 2;
                parents.push(state);
                state = State::BlockComment(1);
            }
            State::Code | State::Template(_) if starts(b"\"\"\"") => {
                output[index..index + 3].fill(b' ');
                index += 3;
                parents.push(state);
                state = State::TripleString;
            }
            State::Code | State::Template(_) if bytes[index] == b'\"' => {
                output[index] = b' ';
                index += 1;
                parents.push(state);
                state = State::String;
            }
            State::Code | State::Template(_) if bytes[index] == b'\'' => {
                output[index] = b' ';
                index += 1;
                parents.push(state);
                state = State::Char;
            }
            State::LineComment if bytes[index] == b'\n' => {
                index += 1;
                state = parents.pop().expect("nested lexical state");
            }
            State::LineComment => {
                output[index] = b' ';
                index += 1;
            }
            State::BlockComment(depth) if starts(b"/*") => {
                output[index] = b' ';
                output[index + 1] = b' ';
                index += 2;
                state = State::BlockComment(depth + 1);
            }
            State::BlockComment(depth) if starts(b"*/") => {
                output[index] = b' ';
                output[index + 1] = b' ';
                index += 2;
                state = if depth == 1 {
                    parents.pop().expect("block comment parent")
                } else {
                    State::BlockComment(depth - 1)
                };
            }
            State::BlockComment(_) => {
                if bytes[index] != b'\n' {
                    output[index] = b' ';
                }
                index += 1;
            }
            State::TripleString if starts(b"\"\"\"") => {
                output[index..index + 3].fill(b' ');
                index += 3;
                state = parents.pop().expect("nested lexical state");
            }
            State::String | State::TripleString if starts(b"${") => {
                output[index..index + 2].fill(b' ');
                index += 2;
                parents.push(state);
                state = State::Template(0);
            }
            State::Template(depth) if bytes[index] == b'{' => {
                index += 1;
                state = State::Template(depth + 1);
            }
            State::Template(0) if bytes[index] == b'}' => {
                output[index] = b' ';
                index += 1;
                state = parents.pop().expect("template parent");
            }
            State::Template(depth) if bytes[index] == b'}' => {
                index += 1;
                state = State::Template(depth - 1);
            }
            State::TripleString => {
                if bytes[index] != b'\n' {
                    output[index] = b' ';
                }
                index += 1;
            }
            State::String | State::Char if bytes[index] == b'\\' => {
                output[index] = b' ';
                if index + 1 < bytes.len() {
                    if bytes[index + 1] != b'\n' {
                        output[index + 1] = b' ';
                    }
                    index += 2;
                } else {
                    index += 1;
                }
            }
            State::String if bytes[index] == b'\"' => {
                output[index] = b' ';
                index += 1;
                state = parents.pop().expect("nested lexical state");
            }
            State::Char if bytes[index] == b'\'' => {
                output[index] = b' ';
                index += 1;
                state = parents.pop().expect("nested lexical state");
            }
            State::String | State::Char => {
                if bytes[index] != b'\n' {
                    output[index] = b' ';
                }
                index += 1;
            }
            State::Code | State::Template(_) => index += 1,
        }
    }
    String::from_utf8(output).expect("mask preserves UTF-8 bytes")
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
            icons.contains(&u.match_text)
                || targets.contains(&u.symbol_name)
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
            import androidx.compose.material.icons.Icons
            Icon(Icons.Filled.Home, contentDescription = null)
            Icon(Icons.Outlined.Search, contentDescription = null)
        "#;
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 2);
        assert!(usages.iter().any(|u| u.compose_name == "Home" && u.filled));
    }

    #[test]
    fn requires_a_material_receiver_and_recognizes_its_alias() {
        let scanner = Scanner::new().unwrap();
        let source = "import androidx.compose.material.icons.Icons as MaterialIcons\nobject Icons { object Filled { const val Home = 1 } }\nval a = Icons.Filled.Home\nval b = MaterialIcons.Filled.Home";
        let usages = scanner.scan_content(source, &Config::default());
        assert_eq!(usages.len(), 1);
        assert_eq!(usages[0].match_text, "MaterialIcons.Filled.Home");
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
        let content = "import androidx.compose.material.icons.Icons\nIcon(\n    Icons.Outlined.Search,\n    contentDescription = null\n)";
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 1);
        assert_eq!(usages[0].compose_name, "Search");
        assert_eq!(usages.len(), 1);
    }

    #[test]
    fn finds_aliased_import_usage() {
        let scanner = Scanner::new().unwrap();
        let content = r#"
            import androidx.compose.material.icons.Icons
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

    #[test]
    fn finds_auto_mirrored_icons_and_fqn_aliases() {
        let scanner = Scanner::new().unwrap();
        let content = r#"
            import androidx.compose.material.icons.Icons
            import androidx.compose.material.icons.automirrored.filled.Send
            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null)
            Icon(Send, contentDescription = null)
        "#;
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 2);
        assert!(usages.iter().all(|usage| usage.auto_mirrored));
        assert!(usages.iter().any(|usage| usage.compose_name == "ArrowBack"));
        assert!(usages.iter().any(|usage| usage.compose_name == "Send"));
    }

    #[test]
    fn ignores_icons_in_comments_and_literals() {
        let scanner = Scanner::new().unwrap();
        let content = r#"
            import androidx.compose.material.icons.Icons
            // Icons.Filled.Home
            val example = "Icons.Outlined.Search"
            val docs = """Icons.Rounded.Settings"""
            /* Icons.Sharp.Menu */
            Icon(Icons.Filled.Favorite, contentDescription = null)
        "#;
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 1);
        assert_eq!(usages[0].compose_name, "Favorite");
    }

    #[test]
    fn keeps_distinct_same_icon_usages_on_one_line() {
        let scanner = Scanner::new().unwrap();
        let content = "import androidx.compose.material.icons.Icons\nIcon(Icons.Filled.Home, null); Icon(Icons.Filled.Home, null)";
        let usages = scanner.scan_file(Path::new("Screen.kt"), content, &Config::default());
        assert_eq!(usages.len(), 2);
    }
}
