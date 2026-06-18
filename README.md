# IconWire

Migrate deprecated `material-icons-*` dependencies to local **Material Symbols** — with a Rust CLI and an Android Studio plugin.

## Why

Google removed `androidx.compose.material:material-icons-core` and `-extended` from Material 3. IconWire automates the migration by installing Material Symbols variable fonts and generating `AppIcons.kt` helpers.

## Quick start

### 1. Project config (required for Android projects)

```bash
cp iconwire.toml.example iconwire.toml
```

Edit `module = ":app"` and paths to match your project. Paths in `app_icons_path` are **module-relative** when `module` is set.

### 2. CLI

```bash
cd cli
cargo install --path .
```

Requires Rust toolchain and network access on first run (downloads fonts + codepoints).

### 3. Plugin

```bash
cd plugin
./gradlew buildPlugin
```

Install `plugin/build/distributions/IconWire-0.1.0.zip` via **Settings → Plugins → Install from Disk**.

Targets **Android Studio 2026.1+** (`sinceBuild 261`). Configure CLI path in **Settings → IconWire** if not on PATH.

### 4. VS Code

```bash
cd vscode
npm install && npm run compile
```

Open the `vscode/` folder and press **F5** to launch the Extension Development Host, or package with `npx vsce package`. See [vscode/README.md](vscode/README.md).

Requires the CLI on PATH. Provides diagnostics, quick-fix migration, and a full Material Symbols browser in the activity bar.

## Architecture

```
iconwire/
├── cli/                        # Rust CLI — scan, import, replace, migrate
├── plugin/                     # Android Studio plugin — symbol browser + IDE actions
├── vscode/                     # VS Code extension — diagnostics, quick fixes, symbol browser
├── fixtures/sample-compose-app/ # Smoke-test fixture project
└── scripts/smoke-test.sh       # End-to-end CLI verification
```

Both tools share the same font-first approach: one codepoints file + three variable fonts (~4,200 icons, 4 HTTP requests). Cached at `~/.cache/iconwire/fonts/`.

## CLI commands

```bash
# Pre-download symbol index + fonts (first run / CI)
iconwire bootstrap

# Scan for deprecated Icons.* usage
iconwire scan --project .
iconwire scan --project . --json          # machine-readable stdout

# Install font + generate AppIcons.kt for specific icons
iconwire import home favorite --style outlined

# Legacy XML mode
iconwire import home --xml --style outlined --size 24

# Replace usages (preview, apply, or force)
iconwire replace Home --dry-run
iconwire replace --all --import --auto-yes
iconwire replace --all --force --import

# Full migration pipeline
iconwire migrate --dry-run
iconwire migrate --auto-yes          # requires clean git
iconwire migrate --force

# Refresh symbol index
iconwire index --refresh

# Export resolved config as JSON (plugin uses this for config parity)
iconwire config --project .
iconwire config --export /tmp/iconwire-config.json

# Remove unused ic_* XML drawables (legacy XML imports only)
iconwire cleanup --apply
```

For per-icon approval in the terminal:

```bash
iconwire migrate --interactive
iconwire replace Home --interactive --import
```

## Plugin features

### Material Symbols tool window
- Search 4,000+ icons (shows popular icons until you type)
- **List / Grid** toggle for browsing symbols
- Live font preview with style/filled/size filters
- **Insert at Cursor** — PSI-aware insert with automatic `AppIcons` import
- **Import & Insert** — runs CLI to install font + generate `AppIcons.kt`, then inserts

### Tools → IconWire
- **Scan** — table of all usages + deprecated Gradle deps
- **Replace / Migrate** — Preview, **Step Through** (IDE checklist), Apply, or Force
- **Cleanup** — remove unused `ic_*` XML files from legacy imports
- **Refresh Symbol Index**

**Step Through** runs a scan, shows a checklist of every `Icons.*` reference, then applies only the icons you approve — no terminal required.

## Safety modes

| Flag | Behavior |
|------|----------|
| `--dry-run` | Preview all changes, write nothing |
| `--interactive` | Approve each icon in the terminal |
| `--auto-yes` | Skip prompts; **requires clean git** |
| `--force` | Skip git check and prompts |

In the plugin, choosing **Force Apply** (or **Force Apply** on the git warning dialog) passes `--force` to the CLI.

## How migration works (font mode)

1. **Scan** — finds `Icons.Filled.Home`, FQN references, and aliased imports (`import …Home` + `Icon(Home)`)
2. **Install** — copies variable fonts to `res/font/`
3. **Generate** — writes `AppIcons.kt` with `MaterialSymbol()` composables (FILL axis for filled icons)
4. **Wire** — `Icons.Filled.Home` → `AppIcons.HomeIcon(filled = true)`
5. **Cleanup** — removes deprecated `material-icons-*` Gradle dependencies

## Configuration (`iconwire.toml`)

| Key | Purpose |
|-----|---------|
| `module` | Gradle module (e.g. `:app`) |
| `app_icons_path` | Where to write `AppIcons.kt` (module-relative) |
| `font_dir` / `drawable_dir` | Resource directories |
| `output_mode` | `"font"` (default) or `"xml"` |
| `generate_app_icons` | Write `AppIcons.kt` on import/migrate |
| `icon_mappings` | Override Compose name → symbol name |
| `ignore_icons` | Skip specific symbols during migration |

## Development

```bash
# Rust tests + clippy + smoke test
cd cli && cargo test && cargo clippy -- -D warnings
./scripts/smoke-test.sh

# Plugin tests + build
cd plugin && ./gradlew test buildPlugin

# VS Code extension compile
cd vscode && npm install && npm run compile
```

CI runs on every push/PR. Tag `v*` to trigger a GitHub Release with the CLI binary and plugin zip.

## License

MIT