use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::{module_path, Config};
use crate::core::compose_icons::{dependencies as compose_icons_dependencies, DEPENDENCY_MARKER};
use crate::core::icon_files::IconEntry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeprecatedDep {
    pub coordinate: String,
    pub file: PathBuf,
    pub line: usize,
    pub detail: String,
}

const DEPRECATED_COORDINATES: &[&str] = &[
    "androidx.compose.material:material-icons-core",
    "androidx.compose.material:material-icons-extended",
    "com.mikepenz:iconics",
    "com.joanzapata.iconify:iconify",
];

const DEPRECATED_SUBSTRINGS: &[&str] = &[
    "material-icons-core",
    "material-icons-extended",
    "com.mikepenz:iconics",
    "com.joanzapata.iconify:iconify",
];

pub fn find_deprecated_deps(project: &Path) -> Result<Vec<DeprecatedDep>> {
    let catalog_aliases = find_catalog_aliases(project)?;
    let mut deps = Vec::new();
    let coord_re = coordinate_regex()?;

    for path in gradle_files(project) {
        let content = fs::read_to_string(&path)?;
        for (line_num, line) in content.lines().enumerate() {
            for cap in coord_re.captures_iter(line) {
                let coordinate = cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
                deps.push(DeprecatedDep {
                    coordinate: coordinate.clone(),
                    file: path.clone(),
                    line: line_num + 1,
                    detail: format!("direct dependency: {coordinate}"),
                });
            }

            for alias in &catalog_aliases {
                if catalog_ref_on_line(line, alias) {
                    deps.push(DeprecatedDep {
                        coordinate: alias.coordinate.clone(),
                        file: path.clone(),
                        line: line_num + 1,
                        detail: format!(
                            "version catalog alias: {} → {}",
                            alias.alias, alias.coordinate
                        ),
                    });
                }
            }
        }
    }

    let catalog_entry_re = Regex::new(r#"^\s*([A-Za-z0-9_.-]+)\s*=\s*\{([^}]+)\}\s*$"#)?;
    for catalog_path in version_catalog_files(project) {
        let content = fs::read_to_string(&catalog_path)?;
        for (line_num, line) in content.lines().enumerate() {
            let Some(cap) = catalog_entry_re.captures(line) else {
                continue;
            };
            let alias = cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
            let body = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            let Some(coordinate) = coordinate_from_catalog_body(body) else {
                continue;
            };
            if DEPRECATED_SUBSTRINGS
                .iter()
                .any(|needle| coordinate.contains(needle))
            {
                deps.push(DeprecatedDep {
                    coordinate: coordinate.clone(),
                    file: catalog_path.clone(),
                    line: line_num + 1,
                    detail: format!("version catalog library entry: {alias} → {coordinate}"),
                });
            }
        }
    }

    deps.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then(a.line.cmp(&b.line))
            .then(a.detail.cmp(&b.detail))
    });
    deps.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.detail == b.detail);
    Ok(deps)
}

pub fn remove_deprecated_dep(
    project: &Path,
    coordinate: &str,
    dry_run: bool,
) -> Result<Vec<PathBuf>> {
    remove_deprecated_dep_scoped(project, coordinate, None, dry_run)
}

pub fn remove_deprecated_dep_scoped(
    project: &Path,
    coordinate: &str,
    module: Option<&str>,
    dry_run: bool,
) -> Result<Vec<PathBuf>> {
    let mut modified = HashSet::new();
    let needle = coordinate_needle(coordinate);
    let catalog_aliases: HashSet<String> = find_catalog_aliases(project)?
        .into_iter()
        .filter(|entry| entry.coordinate == coordinate || entry.coordinate.contains(&needle))
        .map(|entry| entry.alias)
        .collect();

    for path in gradle_files(project) {
        if let Some(module) = module {
            if path.parent() != Some(project.join(module_path(module)).as_path()) {
                continue;
            }
        }
        let content = fs::read_to_string(&path)?;
        let new_content = strip_deprecated_from_gradle(&content, &needle, &catalog_aliases);
        if new_content != content {
            if !dry_run {
                crate::core::files::write_project_file(&path, &new_content)?;
            }
            modified.insert(path);
        }
    }

    for catalog_path in version_catalog_files(project)
        .into_iter()
        .filter(|_| module.is_none())
    {
        let content = fs::read_to_string(&catalog_path)?;
        let new_content = strip_deprecated_from_version_catalog(&content, &needle);
        if new_content != content {
            if !dry_run {
                crate::core::files::write_project_file(&catalog_path, &new_content)?;
            }
            modified.insert(catalog_path);
        }
    }

    Ok(modified.into_iter().collect())
}

/// Keep only IconWire-owned compose-icons dependency lines in sync. User-owned
/// dependency declarations are deliberately left alone.
pub fn sync_compose_icons_dependencies(
    project: &Path,
    config: &Config,
    icons: &[IconEntry],
    enabled: bool,
    dry_run: bool,
) -> Result<Vec<PathBuf>> {
    let Some(path) = target_build_file(project, config) else {
        if !enabled {
            return Ok(Vec::new());
        }
        anyhow::bail!(
            "Could not find a module build.gradle(.kts). Set `module` in iconwire.toml before using library mode."
        );
    };
    let content = fs::read_to_string(&path)?;
    if !enabled && !content.contains(DEPENDENCY_MARKER) {
        return Ok(Vec::new());
    }
    let mut lines: Vec<String> = content
        .lines()
        .filter(|line| !line.contains(DEPENDENCY_MARKER))
        .map(str::to_string)
        .collect();

    if enabled {
        let coordinates = compose_icons_dependencies(icons, &config.compose_icons_version);
        if !coordinates.is_empty() {
            let common_source = config
                .resolve_icons_dir(project)
                .components()
                .any(|part| part.as_os_str() == "commonMain");
            insert_dependencies(&mut lines, &coordinates, &content, common_source);
        }
    }

    if lines.iter().map(String::as_str).eq(content.lines()) {
        return Ok(Vec::new());
    }
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut new_content = lines.join(newline);
    new_content.push_str(newline);
    if !dry_run {
        crate::core::files::write_project_file(&path, new_content)?;
    }
    Ok(vec![path])
}

fn target_build_file(project: &Path, config: &Config) -> Option<PathBuf> {
    if let Some(module) = &config.module {
        let root = project.join(module_path(module));
        for name in ["build.gradle.kts", "build.gradle"] {
            let candidate = root.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        return None;
    }

    let icons_dir = config.resolve_icons_dir(project);
    for ancestor in icons_dir.ancestors() {
        for name in ["build.gradle.kts", "build.gradle"] {
            let candidate = ancestor.join(name);
            if candidate.is_file() && candidate != project.join(name) {
                return Some(candidate);
            }
        }
        if ancestor == project {
            break;
        }
    }

    let mut candidates = gradle_files(project);
    candidates.retain(|path| path.parent() != Some(project));
    candidates.sort_by_key(|path| {
        let preferred = path
            .components()
            .any(|component| component.as_os_str() == "app");
        (!preferred, path.components().count(), path.clone())
    });
    candidates.into_iter().next().or_else(|| {
        ["build.gradle.kts", "build.gradle"]
            .into_iter()
            .map(|name| project.join(name))
            .find(|path| path.is_file())
    })
}

fn insert_dependencies(
    lines: &mut Vec<String>,
    coordinates: &[String],
    original: &str,
    common_source: bool,
) {
    let dependency_lines = |indent: &str| {
        coordinates
            .iter()
            .map(|coordinate| {
                format!("{indent}implementation(\"{coordinate}\") // {DEPENDENCY_MARKER}")
            })
            .collect::<Vec<_>>()
    };

    let (common, top_level, has_multiplatform_source_sets) = dependency_blocks(lines);
    let multiplatform = common_source
        || has_multiplatform_source_sets
        || original.contains("org.jetbrains.kotlin.multiplatform")
        || original.contains("kotlin(\"multiplatform\")");
    let block_line = common.or(if multiplatform { None } else { top_level });
    if let Some((index, open)) =
        block_line.and_then(|index| lines[index].find('{').map(|open| (index, open)))
    {
        let outer_indent = leading_whitespace(&lines[index]).to_owned();
        let indent = format!("{outer_indent}    ");
        let tail = lines[index][open + 1..].trim().to_owned();
        let mut inserted = dependency_lines(&indent);
        if !tail.is_empty() && !tail.starts_with("//") {
            lines[index].truncate(open + 1);
            if let Some(body) = tail.strip_suffix('}') {
                if !body.trim().is_empty() {
                    inserted.push(format!("{indent}{}", body.trim()));
                }
                inserted.push(format!("{outer_indent}}}"));
            } else {
                inserted.push(format!("{indent}{tail}"));
            }
        }
        lines.splice(index + 1..index + 1, inserted);
        return;
    }

    lines.push(String::new());
    if multiplatform {
        lines.push("kotlin {".into());
        lines.push("    sourceSets {".into());
        lines.push("        commonMain.dependencies {".into());
        lines.extend(dependency_lines("            "));
        lines.push("        }".into());
        lines.push("    }".into());
        lines.push("}".into());
    } else {
        lines.push("dependencies {".into());
        lines.extend(dependency_lines("    "));
        lines.push("}".into());
    }
}

fn dependency_blocks(lines: &[String]) -> (Option<usize>, Option<usize>, bool) {
    let masked = super::scanner::mask_kotlin_non_code(&lines.join("\n"));
    let mut blocks = Vec::new();
    let mut top_level = None;
    let mut has_multiplatform_source_sets = false;
    let common_main = static_regex!(
        r"^(?:commonMain|val\s+commonMain\s+by\s+(?:getting|creating)|(?:getByName|named)\s*\(\s*\))$"
    );

    for (index, line) in masked.lines().enumerate() {
        let mut start = 0;
        for (offset, token) in line.match_indices(['{', '}']) {
            let name = line[start..offset].trim();
            if token == "{" {
                let in_source_sets = blocks.ends_with(&["kotlin", "sourceSets"]);
                // The line-based writer can safely preserve its inline body if this is
                // the first opening brace on the line.
                if start == 0 {
                    match name {
                        "commonMain.dependencies" if in_source_sets => {
                            return (Some(index), top_level, true);
                        }
                        "dependencies"
                            if blocks.ends_with(&["kotlin", "sourceSets", "commonMain"]) =>
                        {
                            return (Some(index), top_level, true);
                        }
                        "dependencies" if blocks.is_empty() => top_level = Some(index),
                        _ => {}
                    }
                }

                let is_common = in_source_sets
                    && common_main.is_match(name)
                    && (!name.contains('(')
                        || lines[index][start..offset].contains("\"commonMain\"")
                        || lines[index][start..offset].contains("'commonMain'"));
                if is_common || (in_source_sets && name.starts_with("androidMain")) {
                    has_multiplatform_source_sets = true;
                }
                blocks.push(if is_common { "commonMain" } else { name });
            } else {
                blocks.pop();
            }
            start = offset + 1;
        }
    }
    (None, top_level, has_multiplatform_source_sets)
}

fn leading_whitespace(value: &str) -> &str {
    &value[..value.len() - value.trim_start().len()]
}

#[derive(Debug, Clone)]
struct CatalogAlias {
    alias: String,
    coordinate: String,
}

fn coordinate_regex() -> Result<Regex> {
    let patterns = DEPRECATED_COORDINATES
        .iter()
        .map(|coord| regex::escape(coord))
        .collect::<Vec<_>>()
        .join("|");
    Ok(Regex::new(&format!(r#"["']({patterns})(?::[^"']+)?["']"#))?)
}

fn coordinate_needle(coordinate: &str) -> String {
    DEPRECATED_COORDINATES
        .iter()
        .find(|c| coordinate.contains(**c))
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| coordinate.to_string())
}

fn gradle_files(project: &Path) -> Vec<PathBuf> {
    crate::core::walk::project_entries(project)
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().to_path_buf())
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name == "build.gradle" || name == "build.gradle.kts"
        })
        .collect()
}

fn version_catalog_files(project: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let direct = project.join("gradle/libs.versions.toml");
    if direct.is_file() {
        files.push(direct);
    }
    for entry in crate::core::walk::project_entries(project).filter(|entry| entry.depth() <= 4) {
        let path = entry.path();
        if path.file_name().and_then(|n| n.to_str()) == Some("libs.versions.toml") {
            files.push(path.to_path_buf());
        }
    }
    files.sort();
    files.dedup();
    files
}

fn find_catalog_aliases(project: &Path) -> Result<Vec<CatalogAlias>> {
    let mut aliases = Vec::new();
    let entry_re = Regex::new(r#"^\s*([A-Za-z0-9_.-]+)\s*=\s*\{([^}]+)\}\s*$"#)?;

    for catalog_path in version_catalog_files(project) {
        let content = fs::read_to_string(&catalog_path)?;
        let mut in_libraries = false;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed == "[libraries]" {
                in_libraries = true;
                continue;
            }
            if trimmed.starts_with('[') {
                in_libraries = false;
                continue;
            }
            if !in_libraries {
                continue;
            }
            let Some(cap) = entry_re.captures(trimmed) else {
                continue;
            };
            let alias = cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
            let body = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            if let Some(coordinate) = coordinate_from_catalog_body(body) {
                if DEPRECATED_SUBSTRINGS
                    .iter()
                    .any(|needle| coordinate.contains(needle))
                {
                    aliases.push(CatalogAlias { alias, coordinate });
                }
            }
        }
    }

    Ok(aliases)
}

fn coordinate_from_catalog_body(body: &str) -> Option<String> {
    let module_re = Regex::new(r#"module\s*=\s*"([^"]+)""#).ok()?;
    if let Some(cap) = module_re.captures(body) {
        return cap.get(1).map(|m| m.as_str().to_string());
    }

    let group_re = Regex::new(r#"group\s*=\s*"([^"]+)""#).ok()?;
    let name_re = Regex::new(r#"name\s*=\s*"([^"]+)""#).ok()?;
    let group = group_re.captures(body)?.get(1)?.as_str();
    let name = name_re.captures(body)?.get(1)?.as_str();
    Some(format!("{group}:{name}"))
}

fn catalog_accessor(alias: &str) -> String {
    alias.replace('-', ".")
}

fn catalog_ref_on_line(line: &str, alias: &CatalogAlias) -> bool {
    let dotted = catalog_accessor(&alias.alias);
    let patterns = [
        format!(r"libs\.{}\b", regex::escape(&alias.alias)),
        format!(r"libs\.{}\b", regex::escape(&dotted)),
        format!(r"libs\.bundles\.{}\b", regex::escape(&alias.alias)),
        format!(r"libs\.bundles\.{}\b", regex::escape(&dotted)),
    ];
    patterns.iter().any(|pattern| {
        Regex::new(pattern)
            .ok()
            .and_then(|re| re.find(line).map(|_| true))
            .unwrap_or(false)
    })
}

fn strip_deprecated_from_gradle(
    content: &str,
    needle: &str,
    catalog_aliases: &HashSet<String>,
) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut remove = vec![false; lines.len()];
    let mut idx = 0;

    while idx < lines.len() {
        if line_references_deprecated(lines[idx], needle, catalog_aliases) {
            // A line-based removal must never erase another declaration or an
            // enclosing block. Leave compound Gradle statements for manual review.
            let statement = lines[idx]
                .split("//")
                .next()
                .unwrap_or_default()
                .trim()
                .trim_end_matches(';');
            if statement.contains(';')
                || statement.matches('(').count() > 1
                || statement.matches('{').count() != statement.matches('}').count()
                || !line_references_deprecated(statement, needle, catalog_aliases)
            {
                idx += 1;
                continue;
            }
            if is_block_opener(lines[idx]) {
                let end = find_block_end(&lines, idx);
                for slot in remove.iter_mut().take(end + 1).skip(idx) {
                    *slot = true;
                }
                idx = end + 1;
                continue;
            }
            remove[idx] = true;
            // `implementation(\n    "coordinate"\n)`: drop the whole call, not just its argument.
            if let Some((open, close)) = enclosing_single_argument_call(&lines, idx) {
                for slot in remove.iter_mut().take(close + 1).skip(open) {
                    *slot = true;
                }
                idx = close + 1;
                continue;
            }
        }
        idx += 1;
    }

    join_lines(content, &lines, &remove)
}

/// When line `idx` is the only argument of a call that opens on an earlier line
/// (`name(`) and closes on a later one (`)`), return the call's first and last lines.
fn enclosing_single_argument_call(lines: &[&str], idx: usize) -> Option<(usize, usize)> {
    let is_blank = |line: &str| {
        let trimmed = line.trim();
        trimmed.is_empty() || trimmed.starts_with("//")
    };
    let open = (0..idx).rev().find(|&line| !is_blank(lines[line]))?;
    if !is_block_opener(lines[open]) {
        return None;
    }
    let close = (idx + 1..lines.len()).find(|&line| !is_blank(lines[line]))?;
    let closing = lines[close].trim();
    (closing == ")" || closing == "),").then_some((open, close))
}

fn strip_deprecated_from_version_catalog(content: &str, needle: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut remove = vec![false; lines.len()];
    let entry_re = static_regex!(r#"^\s*([A-Za-z0-9_.-]+)\s*=\s*\{([^}]+)\}\s*$"#);

    for (idx, line) in lines.iter().enumerate() {
        let Some(cap) = entry_re.captures(line) else {
            continue;
        };
        let body = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let coordinate = coordinate_from_catalog_body(body).unwrap_or_default();
        if DEPRECATED_SUBSTRINGS
            .iter()
            .any(|sub| coordinate.contains(sub) || body.contains(sub))
            && (coordinate.contains(needle)
                || needle.contains(&coordinate)
                || body.contains(needle))
        {
            remove[idx] = true;
        }
    }

    join_lines(content, &lines, &remove)
}

fn line_references_deprecated(line: &str, needle: &str, catalog_aliases: &HashSet<String>) -> bool {
    if DEPRECATED_SUBSTRINGS
        .iter()
        .any(|sub| line.contains(sub) && (line.contains(needle) || needle.contains(sub)))
    {
        return true;
    }

    catalog_aliases.iter().any(|alias| {
        catalog_ref_on_line(
            line,
            &CatalogAlias {
                alias: alias.clone(),
                coordinate: needle.to_string(),
            },
        )
    })
}

fn is_block_opener(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.ends_with('(') && !trimmed.ends_with("()")
}

fn find_block_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0;
    for (idx, line) in lines.iter().enumerate().skip(start) {
        depth += line.chars().filter(|&c| c == '(').count() as i32;
        depth -= line.chars().filter(|&c| c == ')').count() as i32;
        if depth <= 0 {
            return idx;
        }
    }
    start
}

/// Rejoin the kept lines with the file's own line ending. Untouched files are returned
/// unchanged so callers can compare against the original to detect edits.
fn join_lines(content: &str, lines: &[&str], remove: &[bool]) -> String {
    if !remove.contains(&true) {
        return content.to_owned();
    }
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let kept: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|(idx, _)| !remove.get(*idx).copied().unwrap_or(false))
        .map(|(_, line)| *line)
        .collect();
    let mut out = kept.join(newline);
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push_str(newline);
    out
}

/// Keep dependencies when unsupported or deliberately ignored imports remain.
pub fn has_legacy_icon_imports(
    project: &Path,
    config: &Config,
    changes: &[crate::core::wiring::FileChange],
) -> Result<bool> {
    let root = config
        .module
        .as_ref()
        .map(|module| project.join(module_path(module)))
        .unwrap_or_else(|| project.to_path_buf());
    let projected: std::collections::HashMap<_, _> = changes
        .iter()
        .map(|c| (c.path.as_path(), c.new_content.as_str()))
        .collect();
    for entry in WalkDir::new(root) {
        let entry = entry?;
        if entry.file_type().is_file()
            && matches!(
                entry.path().extension().and_then(|e| e.to_str()),
                Some("kt" | "kts" | "java")
            )
        {
            let disk;
            let content = match projected.get(entry.path()) {
                Some(text) => *text,
                None => {
                    disk = crate::core::files::read_lossy(entry.path())?;
                    &disk
                }
            };
            if crate::core::scanner::mask_kotlin_non_code(content)
                .contains("androidx.compose.material.icons.")
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::symbols::IconStyle;
    use tempfile::tempdir;

    fn library_icon() -> IconEntry {
        IconEntry {
            compose_name: "Home".into(),
            symbol_name: "home".into(),
            codepoint: String::new(),
            drawable_name: None,
            vector_source: None,
            filled: true,
            auto_mirrored: false,
            style: IconStyle::Rounded,
        }
    }

    #[test]
    fn syncs_owned_library_dependency_into_common_main_and_removes_it() {
        let dir = tempdir().unwrap();
        let module = dir.path().join("shared");
        fs::create_dir_all(&module).unwrap();
        let build = module.join("build.gradle.kts");
        fs::write(
            &build,
            "kotlin {\n    sourceSets {\n        commonMain.dependencies {\n            implementation(compose.runtime)\n        }\n    }\n}\n",
        )
        .unwrap();
        let config = Config::for_test(Some(":shared"), None);
        sync_compose_icons_dependencies(dir.path(), &config, &[library_icon()], true, false)
            .unwrap();
        let installed = fs::read_to_string(&build).unwrap();
        assert!(installed.contains(
            "implementation(\"com.composables:icons-material-symbols-rounded-filled-cmp:2.2.1\") // iconwire: compose-icons"
        ));
        assert!(installed.contains("implementation(compose.runtime)"));

        sync_compose_icons_dependencies(dir.path(), &config, &[], false, false).unwrap();
        let removed = fs::read_to_string(&build).unwrap();
        assert!(!removed.contains("iconwire: compose-icons"));
        assert!(removed.contains("implementation(compose.runtime)"));
    }

    #[test]
    fn library_dependency_sync_keeps_crlf_and_skips_unchanged_files() {
        let dir = tempdir().unwrap();
        let module = dir.path().join("app");
        fs::create_dir_all(&module).unwrap();
        let build = module.join("build.gradle.kts");
        let original = "dependencies {\r\n    implementation(\"a:b\")\r\n}";
        fs::write(&build, original).unwrap();
        let config = Config::for_test(Some(":app"), None);
        sync_compose_icons_dependencies(dir.path(), &config, &[library_icon()], true, false)
            .unwrap();
        let installed = fs::read_to_string(&build).unwrap();
        assert!(installed.contains("// iconwire: compose-icons\r\n"));
        assert!(!installed.replace("\r\n", "").contains('\n'));

        let untouched = "dependencies {\r\n    implementation(\"a:b\")\r\n}";
        fs::write(&build, untouched).unwrap();
        let changed =
            sync_compose_icons_dependencies(dir.path(), &config, &[], false, false).unwrap();
        assert!(changed.is_empty());
        assert_eq!(fs::read_to_string(&build).unwrap(), untouched);
    }

    #[test]
    fn multiplatform_dependencies_do_not_fall_into_platform_blocks() {
        let script = r#"kotlin {
    sourceSets {
        androidMain {
            dependencies {
                implementation(libs.androidOnly)
            }
        }
    }
}
"#;
        let mut lines = script.lines().map(str::to_owned).collect();
        insert_dependencies(&mut lines, &["example:icons:1".to_owned()], script, true);
        let updated = lines.join("\n");
        assert!(updated.starts_with(script));
        assert!(updated.contains(
            "commonMain.dependencies {\n            implementation(\"example:icons:1\")"
        ));
    }

    #[test]
    fn removes_multiline_implementation_block() {
        let input = r#"dependencies {
    implementation("androidx.compose.ui:ui")
    implementation(
        "androidx.compose.material:material-icons-extended"
    )
    implementation("androidx.compose.material3:material3")
}
"#;
        let aliases = HashSet::new();
        let output = strip_deprecated_from_gradle(
            input,
            "androidx.compose.material:material-icons-extended",
            &aliases,
        );
        assert_eq!(
            output,
            "dependencies {\n    implementation(\"androidx.compose.ui:ui\")\n    implementation(\"androidx.compose.material3:material3\")\n}\n"
        );
    }

    #[test]
    fn keeps_crlf_and_leaves_unrelated_files_byte_identical() {
        let aliases = HashSet::new();
        let needle = "androidx.compose.material:material-icons-extended";
        let input = "dependencies {\r\n    implementation(\"androidx.compose.material:material-icons-extended\")\r\n    implementation(\"a:b\")\r\n}\r\n";
        assert_eq!(
            strip_deprecated_from_gradle(input, needle, &aliases),
            "dependencies {\r\n    implementation(\"a:b\")\r\n}\r\n"
        );
        let untouched = "dependencies {\r\n    implementation(\"a:b\")\r\n}";
        assert_eq!(
            strip_deprecated_from_gradle(untouched, needle, &aliases),
            untouched
        );
    }

    #[test]
    fn retains_shared_lines_and_unrelated_calls_with_comments() {
        let input = r#"dependencies { implementation("androidx.compose.material:material-icons-core"); implementation("keep:me") }
    implementation("keep:me") // previously "androidx.compose.material:material-icons-core"
"#;
        assert_eq!(
            strip_deprecated_from_gradle(
                input,
                "androidx.compose.material:material-icons-core",
                &HashSet::new()
            ),
            input
        );
    }

    #[test]
    fn removes_version_catalog_alias_reference_extended() {
        let input = r#"dependencies {
    implementation(libs.compose.material.icons.extended)
}
"#;
        let aliases = HashSet::from(["compose-material-icons-extended".to_string()]);
        let output = strip_deprecated_from_gradle(
            input,
            "androidx.compose.material:material-icons-extended",
            &aliases,
        );
        assert!(!output.contains("compose.material.icons.extended"));
    }

    #[test]
    fn removes_version_catalog_alias_reference_core() {
        let input = r#"dependencies {
    implementation(libs.compose.material.icons.core)
}
"#;
        let aliases = HashSet::from(["compose-material-icons-core".to_string()]);
        let output = strip_deprecated_from_gradle(
            input,
            "androidx.compose.material:material-icons-core",
            &aliases,
        );
        assert!(!output.contains("compose.material.icons.core"));
    }

    #[test]
    fn detects_catalog_alias_reference_with_dotted_accessor() {
        let aliases = [CatalogAlias {
            alias: "compose-material-icons-core".to_string(),
            coordinate: "androidx.compose.material:material-icons-core".to_string(),
        }];
        let line = "    implementation(libs.compose.material.icons.core)";
        assert!(catalog_ref_on_line(line, &aliases[0]));
    }

    #[test]
    fn removes_both_core_and_extended_dependencies() {
        let input = r#"dependencies {
    implementation(libs.compose.material.icons.core)
    implementation("androidx.compose.material:material-icons-extended")
}
"#;
        let aliases = HashSet::from([
            "compose-material-icons-core".to_string(),
            "compose-material-icons-extended".to_string(),
        ]);

        let after_core = strip_deprecated_from_gradle(
            input,
            "androidx.compose.material:material-icons-core",
            &aliases,
        );
        let output = strip_deprecated_from_gradle(
            &after_core,
            "androidx.compose.material:material-icons-extended",
            &aliases,
        );

        assert!(!output.contains("compose.material.icons.core"));
        assert!(!output.contains("material-icons-extended"));
        assert!(output.contains("dependencies"));
    }

    #[test]
    fn coordinate_from_catalog_body_parses_module_form() {
        let body = r#" module = "androidx.compose.material:material-icons-core" "#;
        assert_eq!(
            coordinate_from_catalog_body(body).as_deref(),
            Some("androidx.compose.material:material-icons-core")
        );
    }
}
