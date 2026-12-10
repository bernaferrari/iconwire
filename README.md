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
- **Preview changes.** Use `--dry-run` to review edits before applying them from a clean Git worktree.
- **Works where you do:** VS Code, Android Studio, the terminal, or a coding agent.

![How it works: 1. Find: typo-tolerant search with real names, shown searching "arrow". 2. Preview: iconwire migrate --dry-run lists each replacement, such as Icons.Outlined.Settings to OutlinedSettings. 3. Apply: one Kotlin file per icon is generated in ui/icons, references are rewritten, and deprecated icon dependencies are removed from build.gradle.kts.](docs/images/how-it-works.png)

## Add an icon

Run the same commands from your Flutter package root or Compose Gradle project root. Use `--project <path>` to target a different root.

```sh
iconwire import home --dry-run
```

Review the generated file in the preview, then apply with `iconwire import home --auto-yes` from a clean Git worktree.

IconWire detects Flutter from the SDK dependency in `pubspec.yaml`. To select a platform explicitly, use either command below.

```sh
iconwire flutter import home --dry-run
iconwire compose import home --dry-run
```

Both prefixes also support `scan`, `migrate`, and `config`.

### Flutter

Use Dart 3.11 or later. The import creates `lib/iconwire/home.dart` with a `HomeIcon` widget. It accepts `size` and `color` and follows `IconTheme`. [Flutter guide →](docs/flutter.md)

```dart
import 'iconwire/home.dart';

const HomeIcon()
```

### Jetpack Compose and Compose Multiplatform

The import creates `ui/icons/OutlinedHome.kt` in your Kotlin source set. Compose uses `ImageVector` by default. Use `--xml` or `--library` to choose another backend, or `iconwire compose switch` to change it later. [Compose guide →](docs/compose.md)

```kotlin
import com.example.ui.icons.OutlinedHome

Icon(OutlinedHome, contentDescription = "Home")
```

### In your editor

Open the IconWire panel in [VS Code](vscode/README.md) or [Android Studio](plugin/README.md), search, and insert. IconWire writes the icon file and adds the import.

<p align="center">
  <img src="vscode/images/symbol-browser.png" alt="The IconWire symbol browser in VS Code, dark and light themes: icons labelled with readable names, search matches highlighted, and a details panel with Insert Icon." width="680">
</p>

## Migrate existing icons

From your project root, scan for icon references and preview the migration. For Flutter, run `flutter pub get` first.

```sh
iconwire scan
iconwire migrate --dry-run
```

Review the preview, then replace `--dry-run` with `--auto-yes` to apply from a clean Git worktree. In VS Code or Android Studio, use **Migrate Icons…** from the IconWire settings.

| From | To |
| --- | --- |
| Flutter `Icons.*`, or `Symbols.*` from `material_symbols_icons` | Individual Dart files |
| Compose Material Icons | Kotlin vectors, Android drawable XML, or `compose-icons` |
| `compose-icons` Material Symbols | Kotlin vectors or Android drawable XML |
| Icons IconWire already generated | Any other Compose backend |

The guides cover what the migration rewrites and what needs a manual look: [Flutter](docs/flutter.md#migrate-existing-references) · [Compose](docs/compose.md#migrate-material-icons).

## Install

Download the CLI, the VS Code extension, and the Android Studio plugin from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest).

IconWire downloads each icon once and caches it in your user cache directory (set `ICONWIRE_CACHE_DIR` to move it). For CI runners or machines without network access, pass `--offline` or set `ICONWIRE_OFFLINE=1`. IconWire then uses only cached files and stops before writing anything if one is missing.

## Use IconWire with a coding agent

`iconwire agent --project .` prints JSON describing your project and the exact commands to preview and apply changes. Install the bundled skill with `./scripts/install-agent-skill.sh`. [Agent skill](skills/iconwire/SKILL.md) · [CLI JSON contract](skills/iconwire/references/cli-contract.md)

## Contribute

See [development and release packaging](docs/development.md), the [changelog](CHANGELOG.md), and the [stability policy](docs/stability.md). When reporting a bug, include your CLI version, editor or SDK version, and a small example. [Open an issue](https://github.com/bernaferrari/iconwire/issues)

## License

IconWire is [MIT](LICENSE). Material Symbols are Apache 2.0 ([license](cli/flutter_support/MATERIAL_SYMBOLS_LICENSE)).
