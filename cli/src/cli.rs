use clap::Subcommand;
use std::path::PathBuf;

use crate::core::symbols::IconStyle;

#[derive(Subcommand)]
pub enum Command {
    /// Scan project for deprecated icon library usage
    Scan {
        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Gradle module name (e.g. :app)
        #[arg(short, long)]
        module: Option<String>,

        /// Export findings to JSON
        #[arg(long)]
        export: Option<PathBuf>,

        /// Print scan report as JSON to stdout (no human-readable output)
        #[arg(long)]
        json: bool,
    },

    /// Import Material Symbols (font by default, or XML with --xml)
    Import {
        /// Icon names (snake_case or PascalCase)
        icons: Vec<String>,

        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Icon style variant
        #[arg(short, long, default_value = "outlined")]
        style: IconStyle,

        /// Use filled variant (fill1)
        #[arg(long)]
        filled: bool,

        /// Optical size in dp
        #[arg(long, default_value = "24")]
        size: u32,

        /// Target drawable directory (auto-detected if omitted)
        #[arg(long)]
        drawable_dir: Option<PathBuf>,

        /// Import VectorDrawable XML instead of the variable font
        #[arg(long)]
        xml: bool,

        /// Skip AppIcons.kt generation (overrides iconwire.toml)
        #[arg(long)]
        no_app_icons: bool,
    },

    /// Replace deprecated icon usages in code (one, some, or all icons)
    Replace {
        /// Icon compose names (e.g. Home, ArrowBack) or symbol names (arrow_back)
        icons: Vec<String>,

        /// Replace every deprecated Icons.* usage found in the project
        #[arg(long)]
        all: bool,

        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Preview changes without writing files
        #[arg(long)]
        dry_run: bool,

        /// Approve each icon replacement individually
        #[arg(long)]
        interactive: bool,

        /// Skip git clean check and all confirmation prompts
        #[arg(long)]
        force: bool,

        /// Skip confirmation prompts (still checks git unless --force)
        #[arg(short, long)]
        auto_yes: bool,

        /// Also download VectorDrawables and update AppIcons.kt
        #[arg(long)]
        import: bool,

        /// Default style for icons without explicit style
        #[arg(long, default_value = "outlined")]
        default_style: IconStyle,
    },

    /// Full migration: scan → fetch → wire → cleanup
    Migrate {
        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Preview changes without writing files
        #[arg(long)]
        dry_run: bool,

        /// Approve each icon replacement individually
        #[arg(long)]
        interactive: bool,

        /// Skip git clean check and all confirmation prompts
        #[arg(long)]
        force: bool,

        /// Skip confirmation prompts (still checks git unless --force)
        #[arg(short, long)]
        auto_yes: bool,

        /// Default style for icons without explicit style
        #[arg(long, default_value = "outlined")]
        default_style: IconStyle,
    },

    /// Build or refresh the Material Symbols icon index
    Index {
        /// Force refresh from GitHub
        #[arg(long)]
        refresh: bool,

        /// Output path for index JSON
        #[arg(long)]
        output: Option<PathBuf>,
    },

    /// Download/cache symbol index + fonts (auto-run when missing)
    Bootstrap {
        /// Force re-download even if cache exists
        #[arg(long)]
        refresh: bool,
    },

    /// Show or export resolved project configuration
    Config {
        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Export config to JSON (stdout if omitted)
        #[arg(long)]
        export: Option<PathBuf>,
    },

    /// Remove unused imported drawables
    Cleanup {
        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Actually delete files (default is dry-run)
        #[arg(long)]
        apply: bool,
    },
}