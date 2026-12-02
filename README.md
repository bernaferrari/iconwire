<p align="center">
  <img src="docs/images/banner.png" alt="IconWire: Material Symbols, wired into your code. A migrate preview turns Icon(Icons.Outlined.Settings) into Icon(OutlinedSettings) in Jetpack Compose and Icon(Icons.home) into HomeIcon() in Flutter, with no new dependencies." width="100%">
</p>

<p align="center">
  <a href="https://github.com/bernaferrari/iconwire/releases/latest"><b>Download</b></a> ·
  <a href="vscode/README.md">VS Code</a> ·
  <a href="plugin/README.md">Android Studio</a> ·
  <a href="#install">CLI</a> ·
  <a href="#use-iconwire-with-a-coding-agent">Coding agents</a>
</p>

# IconWire

Find any of the 4,300+ Material Symbols, add it to your Flutter or Compose app as code you own, and migrate old `Icons.*` references.

- **Icons live in your repo.** One small vector file per icon, with no icon font or icon library required.
- **Nothing is written blind.** Every change is previewed first and applied only on a clean Git tree.
- **Works where you do:** VS Code, Android Studio, the terminal, or a coding agent.

![How it works: 1. Find: typo-tolerant search with real names, shown searching "arrow". 2. Preview: iconwire migrate --dry-run lists each replacement, such as Icons.Outlined.Settings to OutlinedSettings. 3. Apply: one Kotlin file per icon is generated in ui/icons, references are rewritten, and deprecated icon dependencies are removed from build.gradle.kts.](docs/images/how-it-works.png)

## Add an icon

### Flutter

```sh
iconwire flutter import home --dry-run   # preview
iconwire flutter import home --auto-yes  # apply
```

```dart
import 'iconwire/home.dart';

const HomeIcon()
```

Run it from your package root with Dart 3.11+. `lib/iconwire/home.dart` holds `HomeIcon`, a widget with the icon's outline extracted from the Material Symbols font. It takes `size` and `color` and follows `IconTheme` like `Icon` does. No font assets or `pubspec.yaml` entries. [Flutter guide →](docs/flutter.md)

### Jetpack Compose and Compose Multiplatform

```sh
iconwire import settings --dry-run   # preview
iconwire import settings --auto-yes  # apply
```

```kotlin
import com.example.ui.icons.OutlinedSettings

Icon(OutlinedSettings, contentDescription = "Settings")
```

`ui/icons/OutlinedSettings.kt` holds the icon as an `ImageVector`. The name tells you the variant: `OutlinedSettings`, `Settings` (filled), `RoundedSettings`, `SharpFilledSettings`. Prefer Android XML or the `compose-icons` library? Pick that backend instead, or switch later with `iconwire switch`; the names stay the same. [Compose guide →](docs/compose.md)

### In your editor

Open the IconWire panel in [VS Code](vscode/README.md) or [Android Studio](plugin/README.md), search, and insert. IconWire writes the icon file and adds the import.

<p align="center">
  <img src="vscode/images/symbol-browser.png" alt="The IconWire symbol browser in VS Code, dark and light themes: icons labelled with readable names, search matches highlighted, and a details panel with Insert Icon." width="680">
</p>

## Migrate existing icons

```sh
iconwire migrate --dry-run          # Compose
iconwire flutter migrate --dry-run  # Flutter
```

Review the preview, then run the same command with `--auto-yes`. In VS Code or Android Studio, use **Migrate Icons…** from the IconWire settings.

| From | To |
| --- | --- |
| Flutter `Icons.*`, or `Symbols.*` from `material_symbols_icons` | Individual Dart files |
| Compose Material Icons | Kotlin vectors, Android drawable XML, or `compose-icons` |
| `compose-icons` Material Symbols | Kotlin vectors or Android drawable XML |
| Icons IconWire already generated | Any other Compose backend |

The guides cover what the migration rewrites and what needs a manual look: [Flutter](docs/flutter.md#migrate-existing-references) · [Compose](docs/compose.md#migrate-material-icons).

## Install

Download the CLI, the VS Code extension, and the Android Studio plugin from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest).

## Use IconWire with a coding agent

`iconwire agent --project .` prints JSON describing your project and the exact commands to preview and apply changes. Install the bundled skill with `./scripts/install-agent-skill.sh`. [Agent skill](skills/iconwire/SKILL.md) · [CLI JSON contract](skills/iconwire/references/cli-contract.md)

## Contribute

See [development and release packaging](docs/development.md). When reporting a bug, include your CLI version, editor or SDK version, and a small example. [Open an issue](https://github.com/bernaferrari/iconwire/issues)

## License

IconWire is [MIT](LICENSE). Material Symbols are Apache 2.0 ([license](cli/flutter_support/MATERIAL_SYMBOLS_LICENSE)).
