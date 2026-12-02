<p align="center">
  <img src="docs/images/banner.png" alt="IconWire: Material Symbols, wired into your code. A migrate preview turns Icon(Icons.Outlined.Settings) into Icon(OutlinedSettings) in Jetpack Compose and Icon(Icons.home) into SymbolIcon(home) in Flutter, with no new dependencies." width="100%">
</p>

<p align="center">
  <a href="https://github.com/bernaferrari/iconwire/releases/latest"><b>Download</b></a> ·
  <a href="vscode/README.md">VS Code</a> ·
  <a href="plugin/README.md">Android Studio</a> ·
  <a href="#install">CLI</a> ·
  <a href="#use-iconwire-with-a-coding-agent">Coding agents</a>
</p>

# IconWire

Browse 4,300+ Material Symbols, drop them into Flutter or Compose as code you own, and migrate every legacy `Icons.*` reference. Every project-wide change is previewed before anything is written, and applied only on a clean Git tree.

![How it works: 1. Find: typo-tolerant search with real names, shown searching "arrow". 2. Preview: iconwire migrate --dry-run lists each replacement, such as Icons.Outlined.Settings to OutlinedSettings. 3. Apply: one Kotlin file per icon is generated in ui/icons, references are rewritten, and deprecated icon dependencies are removed from build.gradle.kts.](docs/images/how-it-works.png)

| Project | Use IconWire in | Generate |
| --- | --- | --- |
| Flutter | VS Code or the CLI | One Dart file per icon, with the outline extracted from the Material Symbols font as a `const` vector, painted by a small `SymbolIcon` widget |
| Jetpack Compose and Compose Multiplatform | VS Code, Android Studio, or the CLI | One Kotlin file per icon: a local `ImageVector`, an Android drawable XML, or a reference to the `compose-icons` library |

<p align="center">
  <img src="vscode/images/symbol-browser.png" alt="The IconWire symbol browser in VS Code, dark and light themes: icons labelled with readable names, search matches highlighted, and a details panel with Insert Icon." width="760">
</p>

## Install

1. Download the CLI for your operating system from the [latest GitHub release](https://github.com/bernaferrari/iconwire/releases/latest). Builds are available for Linux x64, macOS Apple Silicon and Intel, and Windows x64.
2. Rename the binary to `iconwire` on macOS or Linux, or `iconwire.exe` on Windows. On macOS or Linux, run `chmod +x iconwire`. Move it into a directory on your `PATH`.
3. Run `iconwire --version` and `iconwire search home`. The first search may download the symbol index.

For VS Code, also download `iconwire-vscode.vsix` from the same release. Run **Extensions: Install from VSIX…** from the Command Palette and select the file. For Android Studio, download the plugin ZIP and select **Settings → Plugins → gear → Install Plugin from Disk**.

To build the CLI yourself, run `cargo install --path cli --locked` from a source checkout with stable Rust.

## Add an icon to Flutter

In VS Code, open a Dart file, find an icon in the IconWire sidebar, and select **Insert Icon**. IconWire creates the Dart file and adds the import. You can also do this from your Flutter package root with Dart 3.11 or later on `PATH`.

```sh
iconwire flutter import home --dry-run
# Apply after reviewing the preview and checking that Git is clean.
iconwire flutter import home --auto-yes
```

Use the generated constant from a Dart file directly under `lib/`. Each icon file also exports the `SymbolIcon` widget, which follows `IconTheme` like `Icon` does.

```dart
import 'iconwire/home.dart';

const homeIcon = SymbolIcon(home);
```

Each icon is a self-contained vector extracted from the font. IconWire adds no font assets, no `pubspec.yaml` entries, and no package dependencies. You can choose the file layout, filename casing, and constant casing in [Flutter settings](docs/flutter.md#choose-a-file-layout-and-casing).

## Add an icon to Compose

In VS Code or Android Studio, open a Kotlin file, pick an icon in the IconWire panel, and insert it. IconWire writes the icon's file the first time and adds the import. From the CLI, run this at your Gradle project root:

```sh
iconwire import settings --dry-run
# Apply after reviewing the preview and checking that Git is clean.
iconwire import settings --auto-yes
```

IconWire writes `app/src/main/kotlin/ui/icons/OutlinedSettings.kt`, which holds the icon as a Compose `ImageVector`. Import and use it like any other declaration:

```kotlin
import com.example.ui.icons.OutlinedSettings

Icon(OutlinedSettings, contentDescription = "Settings")
```

The name says which variant you get: `OutlinedSettings`, `Settings` (filled), `RoundedSettings`, `SharpFilledSettings`. To pick another module or folder, or to switch to Android XML or `compose-icons` later, see the [Compose guide](docs/compose.md).

## Migrate existing icons

In VS Code, open the IconWire sidebar and select the gear → **Migrate Icons…**. In Android Studio, open **Settings → Tools → IconWire → Migrate Icons…**. Choose the source and destination, review the preview, and apply from a clean Git worktree.

| Source | Destinations |
| --- | --- |
| Flutter `Icons.*` or `Symbols.*` from `material_symbols_icons` | Individual Dart files |
| Compose Material Icons | Kotlin vectors, Android drawable XML, or the `compose-icons` Material Symbols library |
| Direct Compose `compose-icons` Material Symbols | Kotlin vectors or Android drawable XML for direct `Icon` calls |
| Material Symbols already wired by IconWire in Compose | Switch between Kotlin vectors, Android drawable XML, and `compose-icons` |

From the CLI, start with the [Flutter migration guide](docs/flutter.md#migrate-existing-references) or the [Compose migration guide](docs/compose.md#migrate-material-icons). The guides cover project setup, preview commands, and references that need manual attention.

## Use IconWire with a coding agent

Run `iconwire agent --project .` for JSON that describes your project, supported commands, and the arguments to preview and apply changes. Install the bundled skill from a source checkout with `./scripts/install-agent-skill.sh`. [Agent skill](skills/iconwire/SKILL.md) · [CLI JSON contract](skills/iconwire/references/cli-contract.md)

## Contribute

See [development and release packaging](docs/development.md) for local tests and builds. For a bug report, include your CLI version, editor or SDK version, and a small example that reproduces the problem. [GitHub issues](https://github.com/bernaferrari/iconwire/issues)

## License

IconWire uses the [MIT License](LICENSE). Google Material Symbols use the Apache License 2.0. [Material Symbols license](cli/flutter_support/MATERIAL_SYMBOLS_LICENSE)
