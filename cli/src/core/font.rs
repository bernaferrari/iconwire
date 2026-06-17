use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::symbols::{IconStyle, SymbolEntry, SymbolIndex, GITHUB_RAW_BASE};

const CODEPOINTS_FILE: &str = "MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].codepoints";

pub fn font_filename(style: IconStyle) -> &'static str {
    match style {
        IconStyle::Outlined => "MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf",
        IconStyle::Rounded => "MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf",
        IconStyle::Sharp => "MaterialSymbolsSharp[FILL,GRAD,opsz,wght].ttf",
    }
}

pub fn project_font_filename(style: IconStyle) -> String {
    format!("material_symbols_{}.ttf", style.as_str())
}

pub fn codepoints_url() -> String {
    format!("{GITHUB_RAW_BASE}/variablefont/{CODEPOINTS_FILE}")
}

pub fn font_url(style: IconStyle) -> String {
    format!(
        "{GITHUB_RAW_BASE}/variablefont/{}",
        font_filename(style)
    )
}

pub fn cache_dir() -> Result<PathBuf> {
    let dir = dirs::cache_dir()
        .ok_or_else(|| anyhow::anyhow!("Could not determine cache directory"))?
        .join("iconwire")
        .join("fonts");
    Ok(dir)
}

pub fn codepoints_cache_path() -> Result<PathBuf> {
    Ok(cache_dir()?.join("codepoints.txt"))
}

pub fn font_cache_path(style: IconStyle) -> Result<PathBuf> {
    Ok(cache_dir()?.join(font_filename(style)))
}

#[derive(Debug, Clone, Default)]
pub struct CodepointIndex {
    pub icons: HashMap<String, String>,
}

impl CodepointIndex {
    pub fn from_codepoints_content(content: &str) -> Self {
        let mut icons = HashMap::new();
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((name, hex)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            icons.insert(name.to_string(), hex.to_lowercase());
        }
        Self { icons }
    }

    pub fn to_symbol_index(&self) -> SymbolIndex {
        let mut names: Vec<_> = self.icons.keys().cloned().collect();
        names.sort();
        let icons: Vec<SymbolEntry> = names
            .into_iter()
            .map(|name| SymbolEntry {
                codepoint: self.icons.get(&name).cloned().unwrap_or_default(),
                name,
                styles: vec![
                    "outlined".into(),
                    "rounded".into(),
                    "sharp".into(),
                ],
            })
            .collect();

        SymbolIndex {
            version: 2,
            updated_at: chrono_lite_now(),
            icons,
        }
    }
}

pub fn parse_codepoints(content: &str) -> CodepointIndex {
    CodepointIndex::from_codepoints_content(content)
}

pub fn kotlin_unicode_literal(hex: &str) -> Result<String> {
    let code = u32::from_str_radix(hex.trim_start_matches("0x"), 16)
        .with_context(|| format!("Invalid codepoint hex: {hex}"))?;
    Ok(format!("\\u{code:04X}"))
}

pub fn download_bytes(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .send()
        .with_context(|| format!("Failed to fetch {url}"))?;
    if !response.status().is_success() {
        bail!("HTTP {} fetching {url}", response.status());
    }
    Ok(response.bytes()?.to_vec())
}

pub fn ensure_codepoints_cached(client: &reqwest::blocking::Client, refresh: bool) -> Result<String> {
    let path = codepoints_cache_path()?;
    if !refresh && path.exists() {
        return Ok(fs::read_to_string(&path)?);
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let content = download_bytes(client, &codepoints_url())?;
    let text = String::from_utf8(content)?;
    fs::write(&path, &text)?;
    Ok(text)
}

pub fn ensure_font_cached(
    client: &reqwest::blocking::Client,
    style: IconStyle,
    refresh: bool,
) -> Result<PathBuf> {
    let path = font_cache_path(style)?;
    if !refresh && path.exists() {
        return Ok(path);
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let bytes = download_bytes(client, &font_url(style))?;
    fs::write(&path, bytes)?;
    Ok(path)
}

pub fn ensure_all_fonts_cached(client: &reqwest::blocking::Client, refresh: bool) -> Result<()> {
    for style in [IconStyle::Outlined, IconStyle::Rounded, IconStyle::Sharp] {
        ensure_font_cached(client, style, refresh)?;
    }
    Ok(())
}

pub fn build_symbol_index_from_font(client: &reqwest::blocking::Client, refresh: bool) -> Result<SymbolIndex> {
    let codepoints = ensure_codepoints_cached(client, refresh)?;
    let index = parse_codepoints(&codepoints).to_symbol_index();
    ensure_all_fonts_cached(client, refresh)?;
    Ok(index)
}

pub fn install_font_to_project(
    project: &Path,
    style: IconStyle,
    module: Option<&str>,
    font_dir: Option<&Path>,
) -> Result<PathBuf> {
    let font_dir = font_dir.map(Path::to_path_buf).unwrap_or_else(|| {
        resolve_font_dir(project, module)
    });
    fs::create_dir_all(&font_dir)?;

    let cached = font_cache_path(style)?;
    if !cached.exists() {
        bail!(
            "Font not cached. Run `iconwire index --refresh` first."
        );
    }

    let dest = font_dir.join(project_font_filename(style));
    fs::copy(&cached, &dest)?;
    Ok(dest)
}

pub fn resolve_font_dir(project: &Path, module: Option<&str>) -> PathBuf {
    if let Some(m) = module {
        let module_path = m.trim_start_matches(':');
        return project.join(module_path).join("src/main/res/font");
    }
    for entry in walkdir::WalkDir::new(project)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if p.ends_with("src/main/res/font") && p.is_dir() {
            return p.to_path_buf();
        }
    }
    project.join("app/src/main/res/font")
}

fn chrono_lite_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!("{secs}")
}