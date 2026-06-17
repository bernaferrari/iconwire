use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

use crate::core::symbols::{github_xml_url, github_svg_url, IconStyle};

pub struct Fetcher {
    client: reqwest::blocking::Client,
}

impl Fetcher {
    pub fn new() -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("iconwire/0.1.0")
            .build()?;
        Ok(Self { client })
    }

    pub fn client(&self) -> &reqwest::blocking::Client {
        &self.client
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