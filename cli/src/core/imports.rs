use regex::Regex;

/// Add imports for generated icons and remove `material.icons` imports that
/// `probe` (the source without the replaced references) no longer uses.
pub fn fix_kotlin_imports(content: &str, probe: &str, new_imports: &[String]) -> String {
    let missing: Vec<_> = new_imports
        .iter()
        .filter(|import| !content.lines().any(|line| line.trim() == import.as_str()))
        .map(String::as_str)
        .collect();
    let with_imports = if missing.is_empty() {
        content.to_owned()
    } else {
        insert_imports(content, &missing.join("\n"))
    };
    let stale = stale_material_icon_imports(probe);
    with_imports
        .split_inclusive('\n')
        .filter(|line| !stale.contains(line.trim()))
        .collect()
}

pub fn insert_imports(content: &str, import_line: &str) -> String {
    let import_re = Regex::new(r"(?m)^import[^\S\r\n]+[^\r\n]*\r?\n?").unwrap();
    if let Some(last) = import_re.find_iter(content).last() {
        let mut out = String::with_capacity(content.len() + import_line.len() + 2);
        out.push_str(&content[..last.end()]);
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(import_line);
        out.push('\n');
        out.push_str(&content[last.end()..]);
        return out;
    }
    let package_re = Regex::new(r"(?m)^package[^\S\r\n]+[^\r\n]+").unwrap();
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

fn stale_material_icon_imports(content: &str) -> std::collections::HashSet<String> {
    let body = strip_import_lines(&crate::core::scanner::mask_kotlin_non_code(content));
    let import_re = Regex::new(r"^import\s+androidx\.compose\.material\.icons(?:\.[A-Za-z_][A-Za-z0-9_]*)*\.([A-Za-z_][A-Za-z0-9_]*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?;?$").unwrap();
    content
        .lines()
        .map(str::trim)
        .filter(|line| {
            let Some(cap) = import_re.captures(line) else {
                return false;
            };
            let symbol = cap.get(2).unwrap_or_else(|| cap.get(1).unwrap()).as_str();
            !Regex::new(&format!(r"\b{}\b", regex::escape(symbol)))
                .unwrap()
                .is_match(&body)
        })
        .map(str::to_owned)
        .collect()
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

    fn fix(content: &str, probe: &str, imports: &[&str]) -> String {
        let imports: Vec<_> = imports.iter().map(|line| line.to_string()).collect();
        fix_kotlin_imports(content, probe, &imports)
    }

    #[test]
    fn adds_icon_imports_after_existing_imports() {
        let input = "package com.example.app\n\nimport androidx.compose.material3.Icon\n\nfun main() {\n    Icon(Home, null)\n}\n";
        let output = fix(input, input, &["import com.example.app.ui.icons.Home"]);
        assert!(output.contains(
            "import androidx.compose.material3.Icon\nimport com.example.app.ui.icons.Home\n"
        ));
    }

    #[test]
    fn removes_material_imports_the_probe_no_longer_uses() {
        let content = "package com.example.app\n\nimport androidx.compose.material.icons.Icons\nimport androidx.compose.material.icons.filled.Home\n\nval icon = Home\n";
        let probe = "package com.example.app\n\nimport androidx.compose.material.icons.Icons\nimport androidx.compose.material.icons.filled.Home\n\nval icon = \n";
        let output = fix(content, probe, &["import com.example.app.ui.icons.Home"]);
        assert!(!output.contains("material.icons"));
        assert!(output.contains("import com.example.app.ui.icons.Home"));
    }

    #[test]
    fn keeps_import_when_symbol_still_used_in_icon_call() {
        let input = "package com.example.app\n\nimport androidx.compose.material.icons.filled.Home\n\nfun main() {\n    Icon(Home, contentDescription = null)\n}\n";
        let output = fix(input, input, &[]);
        assert!(output.contains("import androidx.compose.material.icons.filled.Home"));
    }

    #[test]
    fn removes_import_when_name_only_appears_in_string_literal() {
        let input = "package com.example.app\n\nimport androidx.compose.material.icons.filled.Favorite\n\nfun main() {\n    FavoriteIcon(contentDescription = \"Favorite\")\n}\n";
        let output = fix(input, input, &[]);
        assert!(!output.contains("material.icons"));
    }

    #[test]
    fn does_not_duplicate_existing_imports() {
        let input = "package app\nimport app.icons.Home\nval a = Home\n";
        assert_eq!(fix(input, input, &["import app.icons.Home"]), input);
    }
}
