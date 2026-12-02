use std::collections::BTreeSet;

use regex::Regex;

use crate::core::icon_files::IconEntry;
use crate::core::symbols::IconStyle;

pub const DEPENDENCY_MARKER: &str = "iconwire: compose-icons";

const SYMBOL_STYLES: [Variant; 6] = [
    Variant {
        style: IconStyle::Outlined,
        filled: false,
    },
    Variant {
        style: IconStyle::Outlined,
        filled: true,
    },
    Variant {
        style: IconStyle::Rounded,
        filled: false,
    },
    Variant {
        style: IconStyle::Rounded,
        filled: true,
    },
    Variant {
        style: IconStyle::Sharp,
        filled: false,
    },
    Variant {
        style: IconStyle::Sharp,
        filled: true,
    },
];

pub(crate) struct ImportedSymbol<'a> {
    pub variant: Variant,
    pub property: &'a str,
    pub local_name: &'a str,
}

pub(crate) struct SymbolImports {
    root: Regex,
    property: Regex,
}

impl SymbolImports {
    pub fn new() -> Result<Self, regex::Error> {
        let prefix = r"^\s*import[ \t]+com\.composables\.icons\.materialsymbols\.";
        let alias = r"(?:[ \t]+as[ \t]+([A-Za-z_][A-Za-z0-9_]*|`[A-Za-z0-9_]+`))?[ \t]*;?\s*$";
        Ok(Self {
            root: Regex::new(&format!("{prefix}MaterialSymbols{alias}"))?,
            property: Regex::new(&format!(
                r"{prefix}([a-z]+)\.([A-Z][A-Za-z0-9_]*|`[A-Za-z0-9_]+`|\*){alias}"
            ))?,
        })
    }

    pub fn receiver<'a>(&self, line: &'a str) -> Option<&'a str> {
        let captures = self.root.captures(line)?;
        Some(
            captures
                .get(1)
                .map_or("MaterialSymbols", |name| name.as_str()),
        )
    }

    pub fn import<'a>(&self, line: &'a str) -> Option<ImportedSymbol<'a>> {
        let captures = self.property.captures(line)?;
        let variant = SYMBOL_STYLES
            .into_iter()
            .find(|style| style.package_segment() == &captures[1])?;
        let property = captures.get(2)?.as_str();
        Some(ImportedSymbol {
            variant,
            property,
            local_name: captures.get(3).map_or(property, |alias| alias.as_str()),
        })
    }
}

pub(crate) fn variant_for_receiver(receiver: &str) -> Option<Variant> {
    SYMBOL_STYLES
        .into_iter()
        .find(|variant| variant.receiver() == receiver)
}

pub(crate) fn remove_unused_symbol_imports(content: &str) -> Result<String, regex::Error> {
    let imports = SymbolImports::new()?;
    let masked = crate::core::scanner::mask_kotlin_non_code(content);
    let names = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*|`[A-Za-z0-9_]+`")?;
    let used: BTreeSet<_> = masked
        .lines()
        .filter(|line| line.split_whitespace().next() != Some("import"))
        .flat_map(|line| names.find_iter(line).map(|name| name.as_str()))
        .collect();
    Ok(content
        .split_inclusive('\n')
        .zip(masked.split_inclusive('\n'))
        .filter_map(|(line, code)| {
            let name = imports.receiver(code).or_else(|| {
                imports.import(code).map(|item| {
                    if item.local_name == "*" {
                        item.variant.receiver()
                    } else {
                        item.local_name
                    }
                })
            });
            if name.is_some_and(|name| !used.contains(name)) {
                return None;
            }
            Some(line)
        })
        .collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Variant {
    pub style: IconStyle,
    pub filled: bool,
}

impl Variant {
    pub fn package_segment(self) -> &'static str {
        match (self.style, self.filled) {
            (IconStyle::Outlined, false) => "outlined",
            (IconStyle::Outlined, true) => "outlinedfilled",
            (IconStyle::Rounded, false) => "rounded",
            (IconStyle::Rounded, true) => "roundedfilled",
            (IconStyle::Sharp, false) => "sharp",
            (IconStyle::Sharp, true) => "sharpfilled",
        }
    }

    pub fn receiver(self) -> &'static str {
        match (self.style, self.filled) {
            (IconStyle::Outlined, false) => "Outlined",
            (IconStyle::Outlined, true) => "OutlinedFilled",
            (IconStyle::Rounded, false) => "Rounded",
            (IconStyle::Rounded, true) => "RoundedFilled",
            (IconStyle::Sharp, false) => "Sharp",
            (IconStyle::Sharp, true) => "SharpFilled",
        }
    }

    pub fn artifact(self) -> &'static str {
        match (self.style, self.filled) {
            (IconStyle::Outlined, false) => "icons-material-symbols-outlined-cmp",
            (IconStyle::Outlined, true) => "icons-material-symbols-outlined-filled-cmp",
            (IconStyle::Rounded, false) => "icons-material-symbols-rounded-cmp",
            (IconStyle::Rounded, true) => "icons-material-symbols-rounded-filled-cmp",
            (IconStyle::Sharp, false) => "icons-material-symbols-sharp-cmp",
            (IconStyle::Sharp, true) => "icons-material-symbols-sharp-filled-cmp",
        }
    }
}

pub fn variant(entry: &IconEntry) -> Variant {
    Variant {
        style: entry.style,
        filled: entry.filled,
    }
}

pub fn dependencies(icons: &[IconEntry], version: &str) -> Vec<String> {
    icons
        .iter()
        .filter(|entry| !entry.auto_mirrored)
        .map(variant)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|variant| format!("com.composables:{}:{version}", variant.artifact()))
        .collect()
}

/// compose-icons keeps underscores and only uppercases the first character.
pub fn property_name(symbol_name: &str) -> String {
    let mut chars = symbol_name.chars();
    let value = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
        None => String::new(),
    };
    if value.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("`{value}`")
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_library_api_names_exactly() {
        assert_eq!(property_name("arrow_back"), "Arrow_back");
        assert_eq!(property_name("1k"), "`1k`");
        let variant = Variant {
            style: IconStyle::Rounded,
            filled: true,
        };
        assert_eq!(variant.package_segment(), "roundedfilled");
        assert_eq!(variant.receiver(), "RoundedFilled");
        assert_eq!(
            variant.artifact(),
            "icons-material-symbols-rounded-filled-cmp"
        );
    }
}
