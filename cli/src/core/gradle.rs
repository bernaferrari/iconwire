use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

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
                        detail: format!("version catalog alias: {} → {}", alias.alias, alias.coordinate),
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

pub fn remove_deprecated_dep(project: &Path, coordinate: &str, dry_run: bool) -> Result<Vec<PathBuf>> {
    let mut modified = HashSet::new();
    let needle = coordinate_needle(coordinate);
    let catalog_aliases: HashSet<String> = find_catalog_aliases(project)?
        .into_iter()
        .filter(|entry| entry.coordinate == coordinate || entry.coordinate.contains(&needle))
        .map(|entry| entry.alias)
        .collect();

    for path in gradle_files(project) {
        let content = fs::read_to_string(&path)?;
        let new_content = strip_deprecated_from_gradle(&content, &needle, &catalog_aliases);
        if new_content != content {
            if !dry_run {
                fs::write(&path, &new_content)?;
            }
            modified.insert(path);
        }
    }

    for catalog_path in version_catalog_files(project) {
        let content = fs::read_to_string(&catalog_path)?;
        let new_content = strip_deprecated_from_version_catalog(&content, &needle);
        if new_content != content {
            if !dry_run {
                fs::write(&catalog_path, &new_content)?;
            }
            modified.insert(catalog_path);
        }
    }

    Ok(modified.into_iter().collect())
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
    Ok(Regex::new(&format!(r#"["']({patterns})["']"#))?)
}

fn coordinate_needle(coordinate: &str) -> String {
    DEPRECATED_COORDINATES
        .iter()
        .find(|c| coordinate.contains(**c))
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| coordinate.to_string())
}

fn gradle_files(project: &Path) -> Vec<PathBuf> {
    WalkDir::new(project)
        .into_iter()
        .filter_map(|e| e.ok())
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
    for entry in WalkDir::new(project)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
    {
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
    let entry_re = Regex::new(
        r#"^\s*([A-Za-z0-9_.-]+)\s*=\s*\{([^}]+)\}\s*$"#,
    )?;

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
            if is_block_opener(lines[idx]) {
                let end = find_block_end(&lines, idx);
                for slot in remove.iter_mut().take(end + 1).skip(idx) {
                    *slot = true;
                }
                idx = end + 1;
                continue;
            }
            remove[idx] = true;
        }
        idx += 1;
    }

    join_lines(&lines, &remove)
}

fn strip_deprecated_from_version_catalog(content: &str, needle: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut remove = vec![false; lines.len()];
    let entry_re = Regex::new(r#"^\s*([A-Za-z0-9_.-]+)\s*=\s*\{([^}]+)\}\s*$"#).unwrap();

    for (idx, line) in lines.iter().enumerate() {
        let Some(cap) = entry_re.captures(line) else {
            continue;
        };
        let body = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let coordinate = coordinate_from_catalog_body(body).unwrap_or_default();
        if DEPRECATED_SUBSTRINGS.iter().any(|sub| coordinate.contains(sub) || body.contains(sub))
            && (coordinate.contains(needle) || needle.contains(&coordinate) || body.contains(needle))
        {
            remove[idx] = true;
        }
    }

    join_lines(&lines, &remove)
}

fn line_references_deprecated(line: &str, needle: &str, catalog_aliases: &HashSet<String>) -> bool {
    if DEPRECATED_SUBSTRINGS
        .iter()
        .any(|sub| line.contains(sub) && (line.contains(needle) || needle.contains(sub)))
    {
        return true;
    }

    catalog_aliases.iter().any(|alias| catalog_ref_on_line(line, &CatalogAlias {
        alias: alias.clone(),
        coordinate: needle.to_string(),
    }))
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

fn join_lines(lines: &[&str], remove: &[bool]) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if remove.get(idx).copied().unwrap_or(false) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    while out.ends_with("\n\n\n") {
        out.pop();
    }
    out.trim_end().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(!output.contains("material-icons-extended"));
        assert!(output.contains("material3"));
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
        let aliases = vec![CatalogAlias {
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
            &input,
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