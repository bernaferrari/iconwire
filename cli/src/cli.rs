use clap::{Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::core::symbols::{IconStyle, OutputMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    /// Local Kotlin ImageVector files (default IconWire backend)
    Vector,
    /// Android VectorDrawable XML resources
    Xml,
    /// Compose Multiplatform ImageVectors from compose-icons
    Library,
}

impl From<Backend> for OutputMode {
    fn from(backend: Backend) -> Self {
        match backend {
            Backend::Vector => Self::Vector,
            Backend::Xml => Self::Xml,
            Backend::Library => Self::Library,
        }
    }
}

#[derive(Clone, Copy, Default, ValueEnum, PartialEq, Eq)]
pub enum IconSource {
    /// Built-in Material Icons
    #[default]
    Icons,
    /// Material Symbols from compose-icons or material_symbols_icons
    Symbols,
}

#[derive(clap::Args)]
pub struct FlutterOptions {
    /// Root containing the Flutter pubspec
    #[arg(long, short, default_value = ".")]
    pub project: PathBuf,
    /// Emit JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(clap::Args)]
pub struct FlutterApply {
    #[command(flatten)]
    pub options: FlutterOptions,
    /// Show the complete plan without changing the project
    #[arg(long, conflicts_with = "auto_yes")]
    pub dry_run: bool,
    /// Apply the plan to a clean Git worktree
    #[arg(long)]
    pub auto_yes: bool,
}

#[derive(Subcommand)]
pub enum FlutterCommand {
    /// Inspect the Flutter package and its generated icon files
    #[command(name = "config", visible_alias = "info")]
    Info(FlutterOptions),
    /// Compute an editor insertion from JSON on stdin
    Editor(FlutterOptions),
    /// Find references to Flutter Material Icons and Material Symbols
    Scan(FlutterOptions),
    /// Add Material Symbols as vector icon widgets, such as HomeIcon
    Import {
        #[arg(required = true)]
        names: Vec<String>,
        #[arg(long, default_value = "outlined")]
        style: IconStyle,
        #[arg(long)]
        filled: bool,
        #[arg(long, default_value_t = 24, value_parser = clap::value_parser!(u32).range(20..=48))]
        size: u32,
        #[command(flatten)]
        apply: FlutterApply,
    },
    /// Preview or migrate Flutter Material Icons or Symbols to standalone Dart files
    Migrate {
        /// Limit migration to one source (by default both sources are included)
        #[arg(long = "from")]
        source: Option<IconSource>,
        /// Migrate only the selected Flutter constant names
        #[arg(long = "only")]
        names: Vec<String>,
        /// Override a mapping as SOURCE_NAME=SYMBOL_NAME
        #[arg(long = "map")]
        mappings: Vec<String>,
        #[command(flatten)]
        apply: FlutterApply,
    },
    /// Print the path used to configure the native Dart analyzer lint
    LintPath,
}

#[derive(Subcommand)]
pub enum Command {
    /// Diagnose project, toolchain, Git and cache readiness without downloading anything
    Doctor {
        #[arg(long, default_value = ".")]
        project: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Resolve a Compose symbol to its code and destination without writing files
    Resolve {
        name: String,
        #[arg(long, default_value = ".")]
        project: PathBuf,
        #[arg(long, default_value = "outlined")]
        style: IconStyle,
        #[arg(long)]
        filled: bool,
        #[arg(long, default_value = "24")]
        size: u32,
        #[arg(long)]
        json: bool,
    },
    /// Return cached variable-font outlines by hexadecimal code point as JSON
    Glyphs {
        #[arg(required = true)]
        codes: Vec<String>,
        #[arg(long, default_value = "outlined")]
        style: IconStyle,
        #[arg(long)]
        filled: bool,
        #[arg(long, default_value = "24")]
        size: u32,
    },
    /// Run Flutter-specific commands or explicitly target Flutter
    Flutter {
        #[command(subcommand)]
        command: FlutterCommand,
    },

    /// Run Compose-specific commands or explicitly target Compose
    Compose {
        #[command(subcommand)]
        command: ProjectCommand,
    },

    #[command(flatten)]
    Project(ProjectCommand),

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

    /// Search Material Symbols with prefix, subsequence, and typo matching
    Search {
        /// Search text (for example: "arrfor" or "serach")
        query: String,

        /// Maximum number of matches
        #[arg(short, long, default_value = "20")]
        limit: usize,

        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Emit the stable machine-readable workflow contract for coding agents
    Agent {
        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,
    },
}

#[derive(Subcommand)]
pub enum ProjectCommand {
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

    /// Import Material Symbols into the project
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

        /// Import Android VectorDrawable XML instead of Compose ImageVectors
        #[arg(long, conflicts_with_all = ["font", "vector", "library"])]
        xml: bool,

        /// Install the legacy local variable-font implementation
        #[arg(long, conflicts_with_all = ["xml", "vector", "library"])]
        font: bool,

        /// Generate Compose ImageVectors even when config selects another mode
        #[arg(long, conflicts_with_all = ["xml", "font", "library"])]
        vector: bool,

        /// Reference Compose Multiplatform ImageVectors from compose-icons
        #[arg(long, conflicts_with_all = ["xml", "font", "vector"])]
        library: bool,

        /// Wire XML or font icons directly instead of generating a Kotlin file per icon
        #[arg(long, alias = "no-app-icons")]
        no_icon_files: bool,

        /// Print the Flutter import plan as JSON
        #[arg(long)]
        json: bool,

        /// Preview generated files and dependencies without writing
        #[arg(long)]
        dry_run: bool,
        /// Skip confirmation, retaining the clean Git gate
        #[arg(short, long)]
        auto_yes: bool,
        /// Explicitly bypass Git safety and confirmation
        #[arg(long)]
        force: bool,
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

        /// Also fetch the icons and generate their Kotlin files
        #[arg(long)]
        import: bool,

        /// Default style for icons without explicit style
        #[arg(long)]
        default_style: Option<IconStyle>,
    },

    /// Migrate deprecated icon references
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
        #[arg(long)]
        default_style: Option<IconStyle>,

        /// Destination for the migrated icons (otherwise use project configuration)
        #[arg(long = "to")]
        backend: Option<Backend>,

        /// Select the source (default: both in Flutter, icons in Compose)
        #[arg(long = "from")]
        source: Option<IconSource>,

        /// Migrate only the selected Flutter constant names
        #[arg(long = "only")]
        names: Vec<String>,

        /// Override a Flutter mapping as SOURCE_NAME=SYMBOL_NAME
        #[arg(long = "map")]
        mappings: Vec<String>,

        /// Print a migration plan as JSON (Compose requires --dry-run)
        #[arg(long)]
        json: bool,
    },

    /// Regenerate IconWire's Compose icon files with the vector, XML, or library backend
    Switch {
        /// Destination backend
        backend: Backend,

        /// Project root directory
        #[arg(short, long, default_value = ".")]
        project: PathBuf,

        /// Preview every change without writing files or downloading assets
        #[arg(long)]
        dry_run: bool,

        /// Skip git clean check and confirmation prompts
        #[arg(long)]
        force: bool,

        /// Skip confirmation prompt (still checks git unless --force)
        #[arg(short, long)]
        auto_yes: bool,

        /// Delete old managed XML files after a successful XML-to-vector/library switch
        #[arg(long)]
        cleanup_source: bool,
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

        /// Skip git clean check and confirmation prompt
        #[arg(long)]
        force: bool,

        /// Skip confirmation prompt (still requires a clean git tree)
        #[arg(short, long)]
        auto_yes: bool,
    },
}
