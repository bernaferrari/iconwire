use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

use crate::core::symbols::{
    github_svg_url, github_xml_url, google_kotlin_url, IconStyle, USER_AGENT,
};

pub struct Fetcher {
    client: reqwest::blocking::Client,
}

impl Fetcher {
    pub fn new() -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self { client })
    }

    pub fn client(&self) -> &reqwest::blocking::Client {
        &self.client
    }

    pub fn fetch_kotlin_image_vector(
        &self,
        icon_name: &str,
        style: IconStyle,
        filled: bool,
        size: u32,
    ) -> Result<String> {
        let cache_path = kotlin_vector_cache_path(icon_name, style, filled, size)?;
        if cache_path.is_file() {
            let cached = fs::read_to_string(&cache_path)
                .with_context(|| format!("Failed to read {}", cache_path.display()))?;
            return extract_image_vector_builder(&cached);
        }

        let url = google_kotlin_url(icon_name, style, filled, size);
        let response = self
            .client
            .get(&url)
            .send()
            .with_context(|| format!("Failed to fetch {url}"))?;
        let status = response.status();
        if !status.is_success() {
            bail!("Icon '{icon_name}' not found at {url} (HTTP {status})");
        }
        let source = response
            .text()
            .with_context(|| format!("Failed to read response from {url}"))?;
        let builder = extract_image_vector_builder(&source)?;
        if let Some(parent) = cache_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&cache_path, &source)
            .with_context(|| format!("Failed to write {}", cache_path.display()))?;
        Ok(builder)
    }

    pub fn fetch_vector_drawable(
        &self,
        icon_name: &str,
        style: IconStyle,
        filled: bool,
        size: u32,
    ) -> Result<String> {
        let url = github_xml_url(icon_name, style, filled, size);
        let response = self
            .client
            .get(&url)
            .send()
            .with_context(|| format!("Failed to fetch {url}"))?;

        if response.status().is_success() {
            return response
                .text()
                .with_context(|| format!("Failed to read response from {url}"));
        }

        // Fallback: try SVG and convert to basic VectorDrawable
        let svg_url = github_svg_url(icon_name, style, filled);
        let svg_response = self.client.get(&svg_url).send();
        if let Ok(resp) = svg_response {
            if resp.status().is_success() {
                let svg = resp.text()?;
                return Ok(svg_to_vector_drawable(&svg, size));
            }
        }

        bail!(
            "Icon '{}' not found at {} (HTTP {})",
            icon_name,
            url,
            response.status()
        )
    }

    pub fn write_drawable(
        &self,
        drawable_dir: &Path,
        drawable_name: &str,
        icon_name: &str,
        style: IconStyle,
        filled: bool,
        size: u32,
    ) -> Result<std::path::PathBuf> {
        fs::create_dir_all(drawable_dir)
            .with_context(|| format!("Failed to create {}", drawable_dir.display()))?;

        let xml = self.fetch_vector_drawable(icon_name, style, filled, size)?;
        let cleaned = clean_vector_drawable(&xml);
        let out_path = drawable_dir.join(format!("{drawable_name}.xml"));
        fs::write(&out_path, &cleaned)
            .with_context(|| format!("Failed to write {}", out_path.display()))?;
        Ok(out_path)
    }
}

pub fn kotlin_vector_cache_path(
    icon_name: &str,
    style: IconStyle,
    filled: bool,
    size: u32,
) -> Result<std::path::PathBuf> {
    let root = if let Some(directory) = std::env::var_os("ICONWIRE_CACHE_DIR") {
        std::path::PathBuf::from(directory)
    } else {
        dirs::cache_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine cache directory"))?
            .join("iconwire")
    };
    let variant = if filled { "filled" } else { "unfilled" };
    Ok(root
        .join("vectors")
        .join(style.as_str())
        .join(format!("{size}dp"))
        .join(variant)
        .join(format!("{icon_name}.kt")))
}

/// Extract the self-contained builder expression from Google's generated Kotlin file.
/// Keeping the endpoint's package and property declarations out of generated projects
/// prevents namespace collisions and lets IconWire generate one stable property per icon.
pub fn extract_image_vector_builder(source: &str) -> Result<String> {
    let start = source.find("ImageVector.Builder(").ok_or_else(|| {
        anyhow::anyhow!("Google renderer response did not contain ImageVector.Builder")
    })?;
    let relative_end = source[start..]
        .find(".build()")
        .ok_or_else(|| anyhow::anyhow!("Google renderer response did not contain .build()"))?;
    let end = start + relative_end + ".build()".len();
    Ok(source[start..end].trim().to_string())
}

pub fn enable_vector_auto_mirroring(path: &Path) -> Result<()> {
    let content =
        fs::read_to_string(path).with_context(|| format!("Failed to read {}", path.display()))?;
    if content.contains("android:autoMirrored=") {
        return Ok(());
    }
    let updated = content.replacen("<vector ", "<vector android:autoMirrored=\"true\"\n    ", 1);
    fs::write(path, updated).with_context(|| format!("Failed to write {}", path.display()))
}

fn clean_vector_drawable(xml: &str) -> String {
    // Remove android:tint for Compose-first projects (tint applied in code)
    xml.replace("android:tint=\"?attr/colorControlNormal\"\n", "")
        .replace("    android:tint=\"?attr/colorControlNormal\">\n", ">\n")
        .replace(" android:tint=\"?attr/colorControlNormal\"", "")
}

/// Minimal SVG → VectorDrawable converter for Material Symbols fallback.
fn svg_to_vector_drawable(svg: &str, size: u32) -> String {
    let viewport = extract_svg_attr(svg, "viewBox").unwrap_or_else(|| "0 0 24 24".into());
    let path_data = extract_path_data(svg).unwrap_or_default();

    format!(
        r#"<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="{size}dp"
    android:height="{size}dp"
    android:viewportWidth="{vp_w}"
    android:viewportHeight="{vp_h}">
  <path
      android:fillColor="@android:color/white"
      android:pathData="{path_data}"/>
</vector>"#,
        size = size,
        vp_w = viewport.split_whitespace().nth(2).unwrap_or("24"),
        vp_h = viewport.split_whitespace().nth(3).unwrap_or("24"),
        path_data = path_data,
    )
}

fn extract_svg_attr(svg: &str, attr: &str) -> Option<String> {
    let pattern = format!("{attr}=\"");
    let start = svg.find(&pattern)? + pattern.len();
    let end = svg[start..].find('"')? + start;
    Some(svg[start..end].to_string())
}

fn extract_path_data(svg: &str) -> Option<String> {
    let d_marker = "d=\"";
    let start = svg.find(d_marker)? + d_marker.len();
    let end = svg[start..].find('"')? + start;
    Some(svg[start..end].to_string())
}

pub fn build_symbol_index(
    client: &reqwest::blocking::Client,
    refresh: bool,
) -> Result<crate::core::symbols::SymbolIndex> {
    crate::core::font::build_symbol_index_from_font(client, refresh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_builder_from_google_kotlin_response() {
        let source = r#"package com.example.test

public val tune: ImageVector
  get() {
    _tune =
      ImageVector.Builder(
          name = "tune",
          defaultWidth = 24.dp,
        )
        .apply {
          path(fill = SolidColor(Color.Black)) { moveTo(1f, 2f) }
        }
        .build()
    return _tune!!
  }
"#;
        let builder = extract_image_vector_builder(source).unwrap();
        assert!(builder.starts_with("ImageVector.Builder("));
        assert!(builder.contains("moveTo(1f, 2f)"));
        assert!(builder.ends_with(".build()"));
        assert!(!builder.contains("return _tune"));
    }
}
