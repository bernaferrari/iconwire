use regex::Regex;

/// Add `AppIcons` import when needed and remove stale `material.icons` imports.
pub fn fix_kotlin_imports(content: &str, app_icons_package: Option<&str>) -> String {
    let needs_app_icons = content.contains("AppIcons.");
    let mut result = if needs_app_icons {
        ensure_app_icons_import(content, app_icons_package)
    } else {
        content.to_string()
    };
    result = remove_stale_material_icon_imports(&result);
    result
}

fn ensure_app_icons_import(content: &str, app_icons_package: Option<&str>) -> String {
    let Some(pkg) = app_icons_package.filter(|p| !p.is_empty()) else {
        return content.to_string();
    };

    let import_line = format!("import {pkg}.AppIcons");
    if content.contains(&import_line) {
        return content.to_string();
    }

    insert_import_after_package(content, &import_line)
}

fn insert_import_after_package(content: &str, import_line: &str) -> String {
    let package_re = Regex::new(r"^package\s+.+$").unwrap();
    if let Some(m) = package_re.find(content) {
        let insert_at = content[m.end()..]
            .find('\n')
            .map(|i| m.end() + i + 1)
            .unwrap_or(content.len());
        let mut out = String::with_capacity(content.len() + import_line.len() + 2);
        out.push_str(&content[..insert_at]);
        if !content[..insert_at].ends_with('\n') {
            out.push('\n');
        }
        out.push_str(import_line);
        out.push('\n');
        out.push_str(&content[insert_at..]);
        return out;
    }

    format!("{import_line}\n{content}")
}

fn remove_stale_material_icon_imports(content: &str) -> String {
    let body = strip_import_lines(content);
    let import_re =
        Regex::new(r"^import\s+androidx\.compose\.material\.icons(?:\.[a-z]+)?\.?([A-Za-z0-9_]*)")
            .unwrap();

    content
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            if !trimmed.starts_with("import androidx.compose.material.icons") {
                return true;
            }
            let Some(cap) = import_re.captures(trimmed) else {
                return true;
            };
            let symbol = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            material_icon_symbol_still_used(&body, symbol)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn material_icon_symbol_still_used(body: &str, symbol: &str) -> bool {
    if symbol.is_empty() || symbol == "Icons" {
        return material_icons_dot_used(body) || body.contains("androidx.compose.material.icons");
    }

    if material_icons_symbol_used(body, symbol) {
        return true;
    }

    let patterns = [
        format!(r"Icon\s*\(\s*{symbol}\b"),
        format!(r"imageVector\s*=\s*{symbol}\b"),
        format!(r"androidx\.compose\.material\.icons\.[a-z]+\.{symbol}\b"),
    ];
    patterns.iter().any(|pattern| {
        Regex::new(pattern)
            .map(|re| re.is_match(body))
            .unwrap_or(false)
    })
}

fn material_icons_dot_used(body: &str) -> bool {
    let re = Regex::new(r"Icons\.(?:Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.").unwrap();
    let starts: Vec<usize> = re.find_iter(body).map(|m| m.start()).collect();
    starts.iter().any(|start| !is_app_icons_prefix(body, *start))
}

fn material_icons_symbol_used(body: &str, symbol: &str) -> bool {
    let re =
        Regex::new(&format!(r"Icons\.(?:Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.{symbol}\b"))
            .unwrap();
    let starts: Vec<usize> = re.find_iter(body).map(|m| m.start()).collect();
    starts.iter().any(|start| !is_app_icons_prefix(body, *start))
}

fn is_app_icons_prefix(body: &str, icons_start: usize) -> bool {
    icons_start >= 3 && &body[icons_start - 3..icons_start] == "App"
}

fn strip_import_lines(content: &str) -> String {
    content
        .lines()
        .filter(|line| !line.trim().starts_with("import "))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_app_icons_import_after_package() {
        let input = r#"package com.example.app

import androidx.compose.material.icons.filled.Home

fun main() {
    AppIcons.HomeIcon()
}
"#;
        let output = fix_kotlin_imports(input, Some("com.example.app.ui.icons"));
        assert!(output.contains("import com.example.app.ui.icons.AppIcons"));
    }

    #[test]
    fn removes_unused_material_icon_imports() {
        let input = r#"package com.example.app

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home

fun main() {
    AppIcons.HomeIcon()
}
"#;
        let output = fix_kotlin_imports(input, Some("com.example.app.ui.icons"));
        assert!(!output.contains("material.icons"));
        assert!(output.contains("import com.example.app.ui.icons.AppIcons"));
    }

    #[test]
    fn keeps_import_when_symbol_still_used_in_icon_call() {
        let input = r#"package com.example.app

import androidx.compose.material.icons.filled.Home

fun main() {
    Icon(Home, contentDescription = null)
}
"#;
        let output = fix_kotlin_imports(input, None);
        assert!(output.contains("import androidx.compose.material.icons.filled.Home"));
    }

    #[test]
    fn removes_import_when_name_only_appears_in_string_literal() {
        let input = r#"package com.example.app

import androidx.compose.material.icons.filled.Favorite

fun main() {
    AppIcons.FavoriteIcon(contentDescription = "Favorite")
}
"#;
        let output = fix_kotlin_imports(input, None);
        assert!(!output.contains("material.icons"));
    }
}