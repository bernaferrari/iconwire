use regex::Regex;

/// Add imports for generated icons and remove `material.icons` imports that
/// `probe` (the source without the replaced references) no longer uses.
pub fn fix_kotlin_imports(content: &str, probe: &str, new_imports: &[String]) -> String {
    let code = crate::core::scanner::mask_kotlin_non_code(content);
    let missing: Vec<_> = new_imports
        .iter()
        .filter(|import| !code.lines().any(|line| line.trim() == import.as_str()))
        .map(String::as_str)
        .collect();
    let with_imports = if missing.is_empty() {
        content.to_owned()
    } else {
        insert_imports(content, &missing.join("\n"))
    };
    let stale = stale_material_icon_imports(probe);
    if stale.is_empty() {
        return with_imports;
    }
    // Masking keeps line lengths, so the masked line tells whether the text is a real
    // import or the same words inside a string or comment.
    let masked = crate::core::scanner::mask_kotlin_non_code(&with_imports);
    with_imports
        .split_inclusive('\n')
        .zip(masked.split_inclusive('\n'))
        .filter(|(line, code)| !(stale.contains(line.trim()) && code.trim() == line.trim()))
        .map(|(line, _)| line)
        .collect()
}

/// Insert `import_line` (one or more `\n`-separated imports) after the last import,
/// else after the package line, else at the top. Matches are made on the masked
/// source so `import` text inside strings or comments is never an anchor, and the
/// inserted lines use the file's own line ending.
pub fn insert_imports(content: &str, import_line: &str) -> String {
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let block = import_line.lines().collect::<Vec<_>>().join(newline) + newline;
    let masked = crate::core::scanner::mask_kotlin_non_code(content);
    let import_re = static_regex!(r"(?m)^[^\S\r\n]*import[^\S\r\n]+[^\r\n]*\r?\n?");
    let package_re = static_regex!(r"(?m)^[^\S\r\n]*package[^\S\r\n]+[^\r\n]*\r?\n?");
    let anchor = import_re
        .find_iter(&masked)
        .last()
        .or_else(|| package_re.find(&masked))
        .map(|found| found.end());
    let Some(insert_at) = anchor else {
        return format!("{block}{content}");
    };
    let mut out = String::with_capacity(content.len() + block.len() + newline.len());
    out.push_str(&content[..insert_at]);
    if !out.ends_with('\n') {
        out.push_str(newline);
    }
    out.push_str(&block);
    out.push_str(&content[insert_at..]);
    out
}

fn stale_material_icon_imports(content: &str) -> std::collections::HashSet<String> {
    let body = strip_import_lines(&crate::core::scanner::mask_kotlin_non_code(content));
    // Import paths contain no literals, so a masked import line equals the original.
    let import_re = static_regex!(
        r"^import\s+androidx\.compose\.material\.icons(?:\.[A-Za-z_][A-Za-z0-9_]*)*\.([A-Za-z_][A-Za-z0-9_]*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?;?$"
    );
    let masked = crate::core::scanner::mask_kotlin_non_code(content);
    masked
        .lines()
        .map(str::trim)
        .filter(|line| {
            let Some(cap) = import_re.captures(line) else {
                return false;
            };
            let Some(symbol) = cap.get(2).or_else(|| cap.get(1)) else {
                return false;
            };
            // Keep the import if its usage check cannot be built: removing a used import
            // breaks the build, while keeping an unused one only leaves a warning.
            !Regex::new(&format!(r"\b{}\b", regex::escape(symbol.as_str())))
                .map_or(true, |used| used.is_match(&body))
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
    fn ignores_import_lines_inside_strings_and_comments() {
        let input = "package app\n\nimport a.B\n\nval t = \"\"\"\nimport fake.Thing\n\"\"\"\n/*\nimport other.Thing\n*/\n";
        let output = insert_imports(input, "import app.icons.Home");
        assert!(output.starts_with("package app\n\nimport a.B\nimport app.icons.Home\n\nval t"));
    }

    #[test]
    fn inserted_imports_keep_crlf_line_endings() {
        let input = "package app\r\n\r\nimport a.B\r\n\r\nval x = 1\r\n";
        let output = insert_imports(input, "import app.icons.Home\nimport app.icons.Search");
        assert_eq!(
            output,
            "package app\r\n\r\nimport a.B\r\nimport app.icons.Home\r\nimport app.icons.Search\r\n\r\nval x = 1\r\n"
        );
        let no_imports = insert_imports("package app\r\nval x = 1", "import app.icons.Home");
        assert_eq!(
            no_imports,
            "package app\r\nimport app.icons.Home\r\nval x = 1"
        );
        let at_end = insert_imports("package app", "import app.icons.Home");
        assert_eq!(at_end, "package app\nimport app.icons.Home\n");
    }

    #[test]
    fn stale_import_text_inside_a_string_is_kept() {
        let input = "package app\nimport androidx.compose.material.icons.filled.Home\nval doc = \"\"\"\nimport androidx.compose.material.icons.filled.Home\n\"\"\"\n";
        let output = fix(input, input, &[]);
        assert_eq!(
            output,
            "package app\nval doc = \"\"\"\nimport androidx.compose.material.icons.filled.Home\n\"\"\"\n"
        );
    }

    #[test]
    fn does_not_duplicate_existing_imports() {
        let input = "package app\nimport app.icons.Home\nval a = Home\n";
        assert_eq!(fix(input, input, &["import app.icons.Home"]), input);
    }
}
