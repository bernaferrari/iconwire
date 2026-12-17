<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.png">
    <img src="docs/images/banner.png" width="760" alt="Material Symbols as source code for Flutter, Jetpack Compose, and Compose Multiplatform.">
  </picture>
</p>

<p align="center"><img src="vscode/media/iconwire.png" width="32" align="absmiddle" alt=""> <strong>IconWire</strong></p>

<p align="center">
  <a href="https://iconwire.vercel.app/">Browse icons</a> ·
  <a href="https://plugins.jetbrains.com/plugin/37413-iconwire">Android Studio</a> ·
  <a href="https://marketplace.visualstudio.com/items?itemName=bernaferrari.iconwire">VS Code</a>
</p>

<p align="center">
  <a href="https://plugins.jetbrains.com/plugin/37413-iconwire"><img src="https://img.shields.io/jetbrains/plugin/v/37413?label=JetBrains%20Marketplace" alt="JetBrains Marketplace version"></a>
  <a href="https://marketplace.visualstudio.com/items?itemName=bernaferrari.iconwire"><img src="https://vsmarketplacebadges.dev/version/bernaferrari.iconwire.svg?label=VS%20Code%20Marketplace" alt="VS Code Marketplace version"></a>
</p>

Insert a Material Symbol at your cursor, or migrate an app full of `Icons.*` references. By default, IconWire generates a Dart widget or Kotlin `ImageVector` for each symbol you use. Commit the files with your app. You don’t need an icon font, an extra icon library, or IconWire at runtime.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/editors-dark.png">
    <img src="docs/images/editors-light.png" width="760" alt="Android Studio’s Material Symbols gallery beside VS Code’s search results for arrow, with Arrow Forward ready to insert.">
  </picture>
</p>

## Install

Install the extension for your editor or [download the standalone CLI](https://github.com/bernaferrari/iconwire/releases/latest).

| Tool | Works with | Installation |
| --- | --- | --- |
| Android Studio | Compose | Find [IconWire](https://plugins.jetbrains.com/plugin/37413-iconwire) in **Settings → Plugins → Marketplace**. |
| VS Code | Flutter and Compose | Install [IconWire](https://marketplace.visualstudio.com/items?itemName=bernaferrari.iconwire) from **Extensions**. |
| CLI | Flutter and Compose | Download the binary for your platform, rename it to `iconwire` (`iconwire.exe` on Windows), and put it on your `PATH`. On macOS and Linux, run `chmod +x iconwire` first. |

Both marketplace extensions include the CLI for macOS (Apple silicon and Intel), Linux x64, and Windows x64.

<details>
<summary>Build from source</summary>

From the repository root, install the CLI with stable Rust.

```sh
cargo install --locked --path cli
iconwire --version
```

Build the Android Studio ZIP with `cd plugin && ./gradlew buildPlugin` or the VS Code package with `cd vscode && npm ci && npm run package` from the repository root. If your editor can’t find the CLI, set its full path in the IconWire settings.

</details>

## Add an icon

Open your Gradle project or Flutter package. For Flutter, use Dart 3.11 or newer and run `flutter pub get` first.

**In an editor**, open **Material Symbols** in Android Studio or **IconWire** in VS Code. Search for `home`, choose a variant, then use the insert button. IconWire adds the import and inserts the reference at your cursor.

**In a terminal**, run these commands from the project root. The CLI generates files and leaves placement in your UI to you.

```sh
iconwire search "arrow back"
iconwire import home --dry-run
```

Review the destination, then run `iconwire import home --auto-yes` from a clean Git worktree. Use `--project <path>` to target another root.

### Flutter

From `lib/main.dart`, import the generated widget. It inherits size and color from `IconTheme` and accepts explicit overrides.

```dart
import 'iconwire/home.dart';

// Inside a widget tree
const HomeIcon(size: 24, semanticLabel: 'Home')
```

The first import also creates `lib/iconwire/symbol_icon.dart`, shared by all generated widgets. [Flutter guide](docs/flutter.md)

### Jetpack Compose and Compose Multiplatform

Use the generated vector in a Compose `Icon`. The package below assumes the namespace `com.example` and the default `ui/icons` folder.

```kotlin
import com.example.ui.icons.OutlinedHome

// Inside a composable
Icon(OutlinedHome, contentDescription = "Home")
```

Compose also supports [Android XML and compose-icons](docs/compose.md#choose-an-output-mode).

### Choose a style

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/variants-dark.png">
    <img src="docs/images/variants-light.png" width="760" alt="Chat in Outlined, Rounded, and Sharp styles, each unfilled on the left and filled on the right. Compare the bubble corners, tail, and line ends.">
  </picture>
</p>

The default is Outlined with no fill. Use `--style rounded` or `--style sharp` to change the shape. Add `--filled` to any style and use `--size` to set the optical size.

## Migrate existing icons

Start with a scan and preview. Neither command edits your project.

```sh
iconwire scan
iconwire migrate --dry-run
```

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/migration-dark.png">
    <img src="docs/images/migration-light.png" width="760" alt="Flutter changes Icon(Icons.home) to HomeIcon() with a relative Dart import. Compose changes Icon(Icons.Outlined.Settings, …) to Icon(OutlinedSettings, …) with a local Kotlin import.">
  </picture>
</p>

Check the proposed replacements, skipped references, and dependency removals. Resolve scan warnings before applying. Once the preview looks right and Git is clean, run `iconwire migrate --auto-yes`, review `git diff`, and run your app’s tests.

- [Flutter migrations](docs/flutter.md#migrate-existing-references) also cover `Symbols.*` from `material_symbols_icons`.
- [Compose migrations](docs/compose.md#migrate-material-icons) cover deprecated Material Icons. You can also [move compose-icons references into your project](docs/compose.md#move-material-symbols-into-your-project) or [switch an existing IconWire backend](docs/compose.md#switch-the-backend).

<details>
<summary>Try a preview on the included Compose sample</summary>

From this repository’s root, run the following command with the CLI built from `main`.

```sh
iconwire migrate --project fixtures/sample-compose-app --dry-run
```

The [sample](fixtures/sample-compose-app) contains eight references to six distinct icons. The preview shows how filled and outlined variants become separate files and identifies two deprecated Gradle dependencies.

</details>

## Project setup and offline use

IconWire detects Flutter from the SDK dependency in `pubspec.yaml`. In a mixed repository, select the target explicitly with `iconwire flutter scan` or `iconwire compose scan`. Use [iconwire.toml](iconwire.toml.example) to configure the Compose module, output folder, or symbol mappings.

Run `iconwire index` online to cache the catalog and fonts. Exercise the commands you plan to use while connected so any additional assets and Dart packages are cached. Use `--offline` or `ICONWIRE_OFFLINE=1` to prevent downloads. Set `ICONWIRE_CACHE_DIR` to choose the cache location.

On `main`, `iconwire doctor --project .` checks project setup, Git status, and cache readiness without downloading anything.

## Use IconWire with a coding agent

Run `iconwire agent --project .` for a JSON description of the project and supported commands. From a checkout, run `./scripts/install-agent-skill.sh` to install the [IconWire skill](skills/iconwire/SKILL.md) for Codex. The [CLI contract](skills/iconwire/references/cli-contract.md) documents scan results, warnings, and structured migration previews.

## Contribute

[Development and testing](docs/development.md) · [Changelog](CHANGELOG.md) · [Stability policy](docs/stability.md) · [Report an issue](https://github.com/bernaferrari/iconwire/issues)

## License

IconWire is [MIT licensed](LICENSE). Material Symbols are licensed under [Apache 2.0](cli/flutter_support/MATERIAL_SYMBOLS_LICENSE).
