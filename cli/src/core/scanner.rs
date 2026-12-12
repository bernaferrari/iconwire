use anyhow::{ensure, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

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
    /// Reasons the scan may have missed usages, such as the Material Symbol names being
    /// unavailable for matching star-imported icons.
    #[serde(default)]
    pub warnings: Vec<String>,
}

impl ScanReport {
    /// Print each warning to stderr so `--json` stdout stays machine-readable.
    pub fn print_warnings(&self) {
        use colored::Colorize;
        for warning in &self.warnings {
            eprintln!("{} {}", "Warning:".yellow().bold(), warning);
        }
    }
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
    star_import_regex: Regex,
    package_regex: Regex,
    extensions: HashSet<String>,
    /// Material Symbol names used to confirm star-imported icons, or why they are
    /// unavailable. Loaded only when a file has a Material star import.
    known_symbols: std::sync::OnceLock<Result<HashSet<String>, String>>,
}

/// An icon referenced by its bare name through a Material star import. Kotlin resolves
/// a same-package declaration before a star import, so the project scan drops the
/// candidate when another file in `package` declares the same name.
struct StarCandidate {
    package: String,
    usage: IconUsage,
}

/// Material Symbol names from the cache, downloading the codepoints list on a cold cache.
/// Offline mode makes the download fail with a hint instead of reaching the network.
fn load_symbol_names() -> Result<HashSet<String>> {
    let cached = crate::core::assets::load_codepoints()?;
    if !cached.icons.is_empty() {
        return Ok(cached.icons.into_keys().collect());
    }
    eprintln!("Downloading Material Symbol names to match star-imported icons…");
    let client = crate::core::network::client()?;
    let content = crate::core::font::ensure_codepoints_cached(&client, false)?;
    let names: HashSet<String> =
        crate::core::font::CodepointIndex::from_codepoints_content(&content)
            .icons
            .into_keys()
            .collect();
    ensure!(!names.is_empty(), "the downloaded codepoints list is empty");
    Ok(names)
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
            star_import_regex: Regex::new(
                r"(?m)^[ \t]*import[ \t]+androidx\.compose\.material\.icons\.(?:(automirrored)\.)?(filled|outlined|rounded|sharp|twotone)\.\*[ \t]*;?[ \t]*\r?$",
            )?,
            package_regex: Regex::new(r"(?m)^[ \t]*package[ \t]+([\w.`]+)")?,
            extensions: ["kt", "kts", "java"]
                .into_iter()
                .map(String::from)
                .collect(),
            known_symbols: std::sync::OnceLock::new(),
        })
    }

    /// Use `symbols` instead of the cached codepoints to confirm star-imported icons.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_known_symbols(self, symbols: impl IntoIterator<Item = String>) -> Self {
        let _ = self.known_symbols.set(Ok(symbols.into_iter().collect()));
        self
    }

    fn known_symbols(&self) -> Result<&HashSet<String>, &str> {
        self.known_symbols
            .get_or_init(|| {
                // Unit tests stay independent of the developer's cache and the network.
                if cfg!(test) {
                    return Ok(HashSet::new());
                }
                load_symbol_names().map_err(|error| format!("{error:#}"))
            })
            .as_ref()
            .map_err(String::as_str)
    }

    /// Explain usages a scan could not detect, once the scan has finished.
    fn warnings(&self) -> Vec<String> {
        match self.known_symbols.get() {
            Some(Err(reason)) => vec![format!(
                "Icons used through a Material star import (such as `import androidx.compose.material.icons.outlined.*`) were not scanned because the Material Symbol names are unavailable: {reason}"
            )],
            _ => Vec::new(),
        }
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
        let mut star_candidates = Vec::new();
        let mut declarations: HashMap<String, HashSet<String>> = HashMap::new();

        for entry in
            crate::core::walk::project_entries(&search_root).filter(|e| e.file_type().is_file())
        {
            let path = entry.path();
            if !self.should_scan(path) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(path) {
                let masked = mask_kotlin_non_code(&content);
                declarations
                    .entry(self.package_of(&masked))
                    .or_default()
                    .extend(self.declared_names(&masked).map(str::to_owned));
                let (direct, star) = self.scan_file_parts(path, &content, config);
                usages.extend(direct);
                star_candidates.extend(star);
            }
        }
        usages.extend(
            star_candidates
                .into_iter()
                .filter(|candidate| {
                    !declarations
                        .get(&candidate.package)
                        .is_some_and(|names| names.contains(&candidate.usage.compose_name))
                })
                .map(|candidate| candidate.usage),
        );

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
            warnings: self.warnings(),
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
        for entry in crate::core::walk::project_entries(&search_root) {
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
                let Some(token) = capture.get(0) else {
                    continue;
                };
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
            warnings: Vec::new(),
            out_of_scope_deprecated_deps: Vec::new(),
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn scan_content(&self, content: &str, config: &Config) -> Vec<IconUsage> {
        self.scan_file(Path::new("scan.kt"), content, config)
    }

    fn scan_file(&self, path: &Path, content: &str, config: &Config) -> Vec<IconUsage> {
        let (mut usages, star) = self.scan_file_parts(path, content, config);
        usages.extend(star.into_iter().map(|candidate| candidate.usage));
        usages.sort_by(|a, b| a.line.cmp(&b.line).then(a.column.cmp(&b.column)));
        usages
    }

    fn package_of(&self, masked: &str) -> String {
        self.package_regex
            .captures(masked)
            .map(|found| found[1].replace('`', ""))
            .unwrap_or_default()
    }

    fn declared_names<'a>(&'a self, masked: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.shadowed_receiver
            .captures_iter(masked)
            .filter_map(|cap| cap.get(1).or_else(|| cap.get(2)))
            .map(|name| name.as_str())
    }

    /// Bare icon names that can only come from the file's single Material star import.
    fn star_matches(
        &self,
        path: &Path,
        content: &str,
        searchable: &str,
        config: &Config,
        seen: &mut HashSet<(usize, String)>,
    ) -> Vec<StarCandidate> {
        let mut stars = self.star_import_regex.captures_iter(searchable);
        let (Some(star), None) = (stars.next(), stars.next()) else {
            return Vec::new();
        };
        let auto_mirrored = star.get(1).is_some();
        let style = package_style_to_compose(&star[2]);
        // Explicit imports and local declarations win over a star import.
        let mut shadowed: HashSet<&str> = self.declared_names(searchable).collect();
        for line in searchable.lines().map(str::trim) {
            let Some(import) = line.strip_prefix("import ") else {
                continue;
            };
            let mut parts = import.trim_end_matches(';').split_whitespace();
            if let Some(path) = parts.next() {
                if let Some(name) = parts.nth(1).or_else(|| path.rsplit('.').next()) {
                    shadowed.insert(name);
                }
            }
        }
        let Ok(known) = self.known_symbols() else {
            return Vec::new();
        };
        let package = self.package_of(searchable);
        let mut usages = Vec::new();
        for regex in [&self.aliased_icon_call_regex, &self.aliased_reference_regex] {
            for cap in regex.captures_iter(searchable) {
                let Some(name) = cap.get(1) else { continue };
                if shadowed.contains(name.as_str())
                    || !known.contains(&config.resolve_symbol_name(name.as_str()))
                {
                    continue;
                }
                self.push_usage(
                    path,
                    content,
                    config,
                    &mut usages,
                    seen,
                    &style,
                    name.as_str().to_owned(),
                    name.as_str().to_owned(),
                    name.start(),
                    auto_mirrored,
                );
            }
        }
        usages
            .into_iter()
            .map(|usage| StarCandidate {
                package: package.clone(),
                usage,
            })
            .collect()
    }

    fn scan_file_parts(
        &self,
        path: &Path,
        content: &str,
        config: &Config,
    ) -> (Vec<IconUsage>, Vec<StarCandidate>) {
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
                let Some(alias) = aliases.get(&compose_name) else {
                    continue;
                };
                let (match_text, offset) = if alias.property == compose_name {
                    (match_text, offset)
                } else if let Some(start) = match_text.rfind(&compose_name) {
                    (compose_name, offset + start)
                } else {
                    continue;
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

        let star = self.star_matches(path, content, &searchable, config, &mut seen);
        usages.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.line.cmp(&b.line))
                .then(a.column.cmp(&b.column))
                .then(a.compose_name.cmp(&b.compose_name))
        });
        (usages, star)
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

    /// Generated directories are pruned by [`crate::core::walk::project_entries`].
    fn should_scan(&self, path: &Path) -> bool {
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
                state = parents.pop().unwrap_or(State::Code);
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
                    parents.pop().unwrap_or(State::Code)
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
                state = parents.pop().unwrap_or(State::Code);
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
                state = parents.pop().unwrap_or(State::Code);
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
            // Single-line literals cannot span lines; recover at the newline so one
            // unterminated quote does not hide every reference after it.
            State::String | State::Char if bytes[index] == b'\n' => {
                index += 1;
                state = parents.pop().unwrap_or(State::Code);
            }
            State::String | State::Char if bytes[index] == b'\\' => {
                output[index] = b' ';
                index += 1;
                if bytes.get(index).is_some_and(|&next| next != b'\n') {
                    output[index] = b' ';
                    index += 1;
                }
            }
            State::String if bytes[index] == b'\"' => {
                output[index] = b' ';
                index += 1;
                state = parents.pop().unwrap_or(State::Code);
            }
            State::Char if bytes[index] == b'\'' => {
                output[index] = b' ';
                index += 1;
                state = parents.pop().unwrap_or(State::Code);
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
    // Masking only replaces whole literal/comment runs whose delimiters are ASCII, so the
    // output stays valid UTF-8. Should that ever break, blank non-ASCII bytes instead of
    // panicking: the length (and so every byte offset) is preserved either way.
    String::from_utf8(output).unwrap_or_else(|error| {
        error
            .into_bytes()
            .into_iter()
            .map(|byte| if byte.is_ascii() { byte as char } else { ' ' })
            .collect()
    })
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

/// 1-based line and UTF-16 column, matching editor and Flutter analyzer coordinates.
fn find_line_col(content: &str, byte_offset: usize) -> (usize, usize) {
    let safe_offset = byte_offset.min(content.len());
    let before = &content[..safe_offset];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = content[line_start..safe_offset].encode_utf16().count() + 1;
    (line, col)
}

/// Byte offset within `line` of a 1-based UTF-16 `column`, or `None` when the column
/// is past the end of the line or inside a surrogate pair.
pub(crate) fn utf16_column_offset(line: &str, column: usize) -> Option<usize> {
    let target = column.checked_sub(1)?;
    let mut units = 0;
    for (offset, ch) in line.char_indices() {
        if units == target {
            return Some(offset);
        }
        units += ch.len_utf16();
        if units > target {
            return None;
        }
    }
    (units == target).then_some(line.len())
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

/// Property tests: the scanner is a lexer plus regexes, so check its invariants against
/// generated sources instead of only hand-picked examples.
#[cfg(test)]
mod properties {
    use super::*;
    use proptest::prelude::*;

    const HEADER: &str = "import androidx.compose.material.icons.Icons\n";

    /// Lexically hostile text: quotes, escapes, comment and template delimiters, non-ASCII.
    fn hostile_source() -> impl Strategy<Value = String> {
        prop::collection::vec(
            prop_oneof![
                Just("\"".to_owned()),
                Just("\"\"\"".to_owned()),
                Just("'".to_owned()),
                Just("\\".to_owned()),
                Just("//".to_owned()),
                Just("/*".to_owned()),
                Just("*/".to_owned()),
                Just("${".to_owned()),
                Just("{".to_owned()),
                Just("}".to_owned()),
                Just("\n".to_owned()),
                Just("é".to_owned()),
                Just("🙂".to_owned()),
                Just("Icons.Filled.Home".to_owned()),
                Just(HEADER.to_owned()),
                "[a-zA-Z0-9 .,()=:]{0,8}",
            ],
            0..40,
        )
        .prop_map(|parts| parts.concat())
    }

    /// Well-formed code that never mentions an icon itself.
    fn benign_code() -> impl Strategy<Value = String> {
        prop::collection::vec(
            prop_oneof![
                Just("val a = 1\n".to_owned()),
                Just("// Icons are nice\n".to_owned()),
                Just("/* nested /* comment */ */\n".to_owned()),
                Just("val s = \"quote \\\" and ${1 + 2}\"\n".to_owned()),
                Just("val raw = \"\"\"multi\nline ${listOf(1)}\"\"\"\n".to_owned()),
                Just("val c = '\\''\n".to_owned()),
                Just("fun f(x: Int) = x\n".to_owned()),
                Just("val ünïcode = \"日本\"\n".to_owned()),
            ],
            0..8,
        )
        .prop_map(|parts| parts.concat())
    }

    fn reference() -> impl Strategy<Value = String> {
        (
            prop::sample::select(vec!["Filled", "Outlined", "Rounded", "Sharp", "TwoTone"]),
            prop::sample::select(vec!["Home", "Search", "Settings", "Favorite"]),
        )
            .prop_map(|(style, name)| format!("Icons.{style}.{name}"))
    }

    fn offset_of(content: &str, line: usize, column: usize) -> usize {
        let line_start: usize = content
            .split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum();
        let line = content[line_start..].split('\n').next().unwrap();
        line_start + utf16_column_offset(line, column).unwrap()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn mask_preserves_length_and_line_structure(source in hostile_source()) {
            let masked = mask_kotlin_non_code(&source);
            prop_assert_eq!(masked.len(), source.len());
            for (original, masked) in source.bytes().zip(masked.bytes()) {
                prop_assert_eq!(original == b'\n', masked == b'\n');
            }
        }

        #[test]
        fn scanner_never_panics_and_reports_real_locations(source in hostile_source()) {
            let scanner = Scanner::new().unwrap();
            for usage in scanner.scan_content(&source, &Config::default()) {
                let offset = offset_of(&source, usage.line, usage.column);
                prop_assert!(source[offset..].starts_with(&usage.match_text));
            }
        }

        #[test]
        fn references_in_comments_and_literals_are_ignored(
            before in benign_code(),
            after in benign_code(),
            icon in reference(),
            wrapper in prop::sample::select(vec![
                "// {}\n", "/* {} */\n", "val s = \"{}\"\n",
                "val s = \"\"\"\n{}\n\"\"\"\n", "/* /* {} */ */\n",
            ]),
        ) {
            let source = format!("{HEADER}{before}{}{after}", wrapper.replace("{}", &icon));
            let usages = Scanner::new().unwrap().scan_content(&source, &Config::default());
            prop_assert!(usages.is_empty(), "matched {:?} in {source}", usages);
        }

        #[test]
        fn references_in_code_are_found_exactly_once(
            before in benign_code(),
            after in benign_code(),
            icon in reference(),
            wrapper in prop::sample::select(vec![
                "Icon({}, contentDescription = null)\n",
                "Icon(\n    {},\n    null,\n)\n",
                "val s = \"${{{}.name}}\"\n",
                "val v = if (x) {} else null\n",
            ]),
        ) {
            let source = format!("{HEADER}{before}{}{after}", wrapper.replace("{}", &icon));
            let usages = Scanner::new().unwrap().scan_content(&source, &Config::default());
            prop_assert_eq!(usages.len(), 1, "in {}", source);
            let offset = offset_of(&source, usages[0].line, usages[0].column);
            prop_assert!(source[offset..].starts_with(&icon));
        }
    }

    fn star_scan(source: &str) -> Vec<IconUsage> {
        Scanner::new()
            .unwrap()
            .with_known_symbols(["settings", "arrow_back", "home"].map(String::from))
            .scan_content(source, &Config::default())
    }

    #[test]
    fn finds_icons_used_through_a_material_star_import() {
        let usages = star_scan(
            "package app\nimport androidx.compose.material.icons.filled.*\nfun S() {\n    Icon(Settings, null)\n    Icon(imageVector = Home, contentDescription = null)\n    Icon(AppLogo, null)\n}\n",
        );
        let found: Vec<_> = usages
            .iter()
            .map(|u| {
                (
                    u.compose_name.as_str(),
                    u.match_text.as_str(),
                    u.filled,
                    u.line,
                    u.column,
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("Settings", "Settings", true, 4, 10),
                ("Home", "Home", true, 5, 24)
            ]
        );
        let mirrored = star_scan(
            "import androidx.compose.material.icons.automirrored.outlined.*\nval a = Icon(ArrowBack, null)\n",
        );
        assert!(mirrored[0].auto_mirrored && !mirrored[0].filled);
    }

    #[test]
    fn star_import_candidates_yield_to_kotlin_name_resolution() {
        let star = "import androidx.compose.material.icons.filled.*\n";
        // Declared locally, imported explicitly, or ambiguous between two star imports.
        for source in [
            format!("{star}val Settings = MyIcon\nval a = Icon(Settings, null)\n"),
            format!("{star}import app.icons.Settings\nval a = Icon(Settings, null)\n"),
            format!("{star}import androidx.compose.material.icons.outlined.*\nval a = Icon(Settings, null)\n"),
            format!("{star}// Icon(Settings, null)\n"),
        ] {
            assert!(star_scan(&source).is_empty(), "{source}");
        }
    }

    #[test]
    fn project_scan_drops_star_candidates_declared_elsewhere_in_the_package() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let star = "import androidx.compose.material.icons.filled.*\n";
        fs::write(
            root.join("Screen.kt"),
            format!("package app\n{star}val a = Icon(Settings, null)\nval b = Icon(Home, null)\n"),
        )
        .unwrap();
        fs::write(
            root.join("Icons.kt"),
            "package app\nval Settings = MyIcon\n",
        )
        .unwrap();
        fs::write(root.join("Other.kt"), "package other\nval Home = MyIcon\n").unwrap();
        let report = Scanner::new()
            .unwrap()
            .with_known_symbols(["settings", "home"].map(String::from))
            .scan(root, &Config::default())
            .unwrap();
        let names: Vec<_> = report
            .usages
            .iter()
            .map(|u| u.compose_name.as_str())
            .collect();
        assert_eq!(names, ["Home"]);
    }

    #[test]
    fn columns_count_utf16_code_units_like_editors() {
        let source = format!("{HEADER}val s = \"🎉é\"; val i = Icons.Filled.Home");
        let usages = Scanner::new()
            .unwrap()
            .scan_content(&source, &Config::default());
        // 🎉 is two UTF-16 units and é is one, so the reference starts at UTF-16 column 24.
        assert_eq!(usages[0].column, 24);
        assert_eq!(utf16_column_offset("a🎉b", 2), Some(1));
        assert_eq!(utf16_column_offset("a🎉b", 3), None);
        assert_eq!(utf16_column_offset("a🎉b", 4), Some(5));
        assert_eq!(utf16_column_offset("a🎉b", 5), Some(6));
        assert_eq!(utf16_column_offset("a🎉b", 6), None);
    }

    #[test]
    fn an_unterminated_string_does_not_hide_later_references() {
        let source = format!("val s = \"oops\n{HEADER}val i = Icons.Filled.Home");
        let usages = Scanner::new()
            .unwrap()
            .scan_content(&source, &Config::default());
        assert_eq!(usages.len(), 1);
    }
}
