//! Extracts Material Symbols glyph outlines from the cached variable fonts.

use anyhow::{ensure, Context, Result};
use std::fmt::Write;
use ttf_parser::{Face, OutlineBuilder, Tag};

/// Side of the square viewport that generated path data uses.
pub const VIEWPORT: f32 = 24.0;

/// One glyph instance: a code point at a fill and optical size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphRequest {
    pub codepoint: u32,
    pub filled: bool,
    pub optical_size: u32,
}

/// Returns the glyph outline as absolute `M`/`L`/`Q`/`C`/`Z` commands in a
/// 24×24 viewport with the origin at the top left, matching the box Flutter's
/// `Icon` paints a Material Symbols glyph into. Weight 400 and grade 0 are used.
pub fn path_data(font: &[u8], glyph: GlyphRequest) -> Result<String> {
    let mut face = Face::parse(font, 0).context("Invalid Material Symbols font")?;
    for (axis, value) in [
        (b"FILL", if glyph.filled { 1.0 } else { 0.0 }),
        (b"GRAD", 0.0),
        (b"opsz", glyph.optical_size.clamp(20, 48) as f32),
        (b"wght", 400.0),
    ] {
        ensure!(
            face.set_variation(Tag::from_bytes(axis), value).is_some(),
            "The Material Symbols font has no {} axis",
            String::from_utf8_lossy(axis)
        );
    }
    let id = char::from_u32(glyph.codepoint)
        .and_then(|character| face.glyph_index(character))
        .with_context(|| {
            format!(
                "The Material Symbols font is missing U+{:X}. Pick another Material Symbol.",
                glyph.codepoint
            )
        })?;
    let em = f32::from(face.units_per_em());
    let mut writer = PathWriter {
        out: String::new(),
        contour: String::new(),
        drawn: false,
        current: (0.0, 0.0),
        scale: VIEWPORT / em,
        // Material Symbols glyphs fill the em square above the baseline.
        top: em,
    };
    face.outline_glyph(id, &mut writer)
        .with_context(|| format!("U+{:X} has no outline", glyph.codepoint))?;
    writer.finish_contour();
    ensure!(
        !writer.out.is_empty(),
        "U+{:X} has no outline",
        glyph.codepoint
    );
    Ok(writer.out)
}

struct PathWriter {
    out: String,
    contour: String,
    /// Whether the open contour has a segment that moves the pen.
    drawn: bool,
    current: (f32, f32),
    scale: f32,
    top: f32,
}

impl PathWriter {
    fn command(&mut self, name: char, points: &[(f32, f32)]) {
        if !self.contour.is_empty() {
            self.contour.push(' ');
        }
        self.contour.push(name);
        for &(x, y) in points {
            let x = x * self.scale;
            let y = (self.top - y) * self.scale;
            let _ = write!(self.contour, " {} {}", number(x), number(y));
        }
    }

    /// Variable-font interpolation leaves zero-length segments and collapsed
    /// contours. Skips both so the generated source stays small.
    fn segment(&mut self, name: char, points: &[(f32, f32)]) {
        if points.iter().all(|&point| point == self.current) {
            return;
        }
        self.current = points[points.len() - 1];
        self.drawn = true;
        self.command(name, points);
    }

    fn finish_contour(&mut self) {
        if self.drawn {
            if !self.out.is_empty() {
                self.out.push(' ');
            }
            self.out.push_str(&self.contour);
        }
        self.contour.clear();
        self.drawn = false;
    }
}

/// Formats a coordinate with at most three decimals and no trailing zeros.
fn number(value: f32) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    let text = format!("{:.3}", if rounded == 0.0 { 0.0 } else { rounded });
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl OutlineBuilder for PathWriter {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish_contour();
        self.current = (x, y);
        self.command('M', &[(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.segment('L', &[(x, y)]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.segment('Q', &[(x1, y1), (x, y)]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.segment('C', &[(x1, y1), (x2, y2), (x, y)]);
    }

    fn close(&mut self) {
        self.command('Z', &[]);
        self.finish_contour();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_compact_numbers() {
        assert_eq!(number(12.0), "12");
        assert_eq!(number(-0.0001), "0");
        assert_eq!(number(1.23456), "1.235");
        assert_eq!(number(-2.5), "-2.5");
    }

    #[test]
    fn extracts_cached_outline_when_available() {
        let Ok(path) =
            crate::core::font::font_cache_path(crate::core::symbols::IconStyle::Outlined)
        else {
            return;
        };
        // Runs only where a real font is cached; test caches hold stubs.
        let Ok(font) = std::fs::read(path) else {
            return;
        };
        if Face::parse(&font, 0).is_err() {
            return;
        }
        let request = |filled, optical_size| GlyphRequest {
            codepoint: 0xe9b2, // home
            filled,
            optical_size,
        };
        let outline = path_data(&font, request(false, 24)).unwrap();
        assert!(
            outline.starts_with("M ") && outline.ends_with('Z'),
            "{outline}"
        );
        assert_eq!(
            outline,
            "M 6 19 L 9 19 L 9 13 L 15 13 L 15 19 L 18 19 L 18 10 L 12 5.5 L 6 10 L 6 19 Z \
             M 4 21 L 4 9 L 12 3 L 20 9 L 20 21 L 13 21 L 13 15 L 11 15 L 11 21 L 4 21 Z"
        );
        let coordinates: Vec<f32> = outline
            .split(' ')
            .filter_map(|token| token.parse().ok())
            .collect();
        assert!(coordinates.iter().all(|value| (0.0..=24.0).contains(value)));
        assert_ne!(outline, path_data(&font, request(true, 24)).unwrap());
        assert_ne!(outline, path_data(&font, request(false, 48)).unwrap());
    }
}
