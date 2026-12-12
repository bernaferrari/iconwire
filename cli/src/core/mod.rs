/// Compile a constant regex pattern once and reuse it. Every call site is exercised by
/// tests, so an invalid pattern fails CI rather than a user's run.
macro_rules! static_regex {
    ($pattern:expr) => {{
        static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new($pattern).expect("constant regex pattern")
        });
        &*RE
    }};
}

pub mod apply;
pub mod assets;
pub mod compose_icons;
pub mod fetcher;
pub mod files;
pub mod font;
pub mod git;
pub mod glyph;
pub mod gradle;
pub mod icon_files;
pub mod imports;
pub mod network;
pub mod package_detect;
pub mod scanner;
pub mod symbols;
pub mod walk;
pub mod wiring;
