# IconWire for VS Code

Material Symbols browser, diagnostics, and migration quick-fixes — powered by the [iconwire](../README.md) Rust CLI.

## Prerequisites

1. Install the CLI:

```bash
cd cli
cargo install --path .
```

2. Add `iconwire.toml` to your project root (copy from `iconwire.toml.example`).

3. On first use, refresh the symbol index (downloads fonts + codepoints):

**Command Palette → IconWire: Refresh Symbol Index**

## Features

### Material Symbols browser (activity bar)
- Search 4,000+ icons with live variable-font preview
- Outlined / Rounded / Sharp + filled toggle + size
- **Insert at Cursor** — writes `AppIcons.HomeIcon()` into the active Kotlin file
- **Import & Insert** — runs `iconwire import` then inserts

### Diagnostics + quick fixes
- Squiggles on deprecated `Icons.*`, FQN, and aliased import usages
- Lightbulb: **Migrate to Material Symbol** (runs `iconwire replace <Icon> --import`)
- Warns on deprecated `material-icons-*` Gradle deps and version-catalog entries

### Commands
| Command | Action |
|---------|--------|
| `IconWire: Scan for Deprecated Icons` | Refresh diagnostics |
| `IconWire: Preview Full Migration` | `iconwire migrate --dry-run` |
| `IconWire: Migrate All Icons` | Full migration |
| `IconWire: Open Material Symbols Browser` | Focus sidebar |
| `IconWire: Refresh Symbol Index` | Download/update index |

## Settings

| Setting | Default | Description |
|---------|---------|-------------|
| `iconwire.cliPath` | `""` | Path to CLI binary (auto-detected if empty) |
| `iconwire.scanOnSave` | `true` | Re-scan Kotlin files on save |
| `iconwire.defaultStyle` | `outlined` | Browser default style |
| `iconwire.defaultSize` | `24` | Browser default size |
| `iconwire.preferFilled` | `false` | Browser filled toggle default |

## Development

```bash
cd vscode
npm install
npm run compile
```

Press **F5** in VS Code to launch the Extension Development Host.

## Architecture

```
VS Code Extension (TypeScript)
  ├── diagnostics  ← iconwire scan --export
  ├── code actions ← iconwire replace <Icon> --import
  ├── symbol panel ← iconwire index --output + cached fonts
  └── migrate cmds ← iconwire migrate [--dry-run]
```

No custom LSP — the Rust CLI is the single source of truth.