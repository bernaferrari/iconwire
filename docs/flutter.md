# Add and migrate Flutter icons

Use the [IconWire CLI](../README.md#install) or [VS Code extension](../vscode/README.md) in a Flutter package. Put the Flutter SDK's `bin` directory on `PATH`. IconWire requires Dart 3.11 or later. If your editor runs with a different environment, set `ICONWIRE_DART` to the full path of the `dart` executable and restart the editor.

IconWire detects Flutter from the SDK dependency in `pubspec.yaml`. Run `flutter pub get` before scanning or migrating. In a Dart pub workspace, run each CLI command from the Flutter package you want to change, or pass `--project` with that package's path. Use `iconwire flutter` to select Flutter explicitly. Run `iconwire flutter config` to inspect the package and generated icons.

## Add a symbol

```sh
iconwire search "arrow back"
iconwire import home --dry-run
iconwire import home --auto-yes
```

To add several symbols with the same variant, select an icon in the VS Code sidebar and choose **Add multiple…**. Select the symbols, review the file list, and choose **Add symbols**. The CLI accepts the same batch as `iconwire import home search favorite --dry-run`. Apply the batch from a clean Git worktree with `--auto-yes`.

Read the preview before applying. The apply command requires a clean Git worktree. The default is outlined, unfilled, with an optical size of 24. Use `--style rounded`, `--style sharp`, `--filled`, or `--size` from 20 to 48 to select a variant. The optical size tunes the glyph's design for its intended display size. Set the widget's `size` separately.

Each icon is a widget in its own Dart file. `home` becomes `HomeIcon` in `lib/iconwire/home.dart`, or in `lib/iconwire/filled/home.dart` with `--filled`. Import it and use it anywhere a widget goes:

```dart
import '../iconwire/filled/home.dart';

const HomeIcon()
HomeIcon(size: 20, color: Colors.teal, semanticLabel: 'Home')
IconButton(icon: const HomeIcon(), onPressed: goHome)
```

An icon widget takes the same `size`, `color`, `semanticLabel`, and `textDirection` as `Icon`, falls back to the ambient `IconTheme` size, color, and opacity, scales with text when the theme asks for it, and mirrors right-to-left icons. IconWire extracts the outline from the Material Symbols font at the style, fill, and optical size you chose, with weight 400 and grade 0. It adds no font assets, no `pubspec.yaml` entries, and no package dependencies to your app.

The icon widgets share a small base class, `SymbolIcon`, in `lib/iconwire/symbol_icon.dart`, which IconWire writes with the first icon. To keep an icon as a value, for example in a list of destinations, use its outline: `HomeIcon.data`. Paint a value with `SymbolIcon(data)`.

A few symbols would clash with Flutter widgets of the same name, so they get `Symbol` in their name: `image` becomes `ImageSymbolIcon`, and `expand` becomes `ExpandSymbolIcon`.

## Choose a file layout

Add an `[flutter]` section to `iconwire.toml` at the Flutter package root. In VS Code, **IconWire: Open Flutter Settings** opens the file or starts a draft with the defaults.

```toml
[flutter]
file_layout = "style_directories"
file_case = "snake_case"
```

| `file_layout` | Outlined Home | Filled outlined Home |
| --- | --- | --- |
| `compact` (default) | `lib/iconwire/home.dart` | `lib/iconwire/filled/home.dart` |
| `style_directories` | `lib/iconwire/outlined/home.dart` | `lib/iconwire/outlined_filled/home.dart` |
| `flat_prefix` | `lib/iconwire/outlined_home.dart` | `lib/iconwire/outlined_filled__home.dart` |

`file_case` sets the filename: `snake_case` (the default), `camel_case`, `pascal_case`, or `screaming_snake_case`. For example, `file_layout = "flat_prefix"` with `file_case = "camel_case"` generates `lib/iconwire/outlinedArrowBack.dart`. The widget is always `ArrowBackIcon`, following [Dart's naming conventions](https://dart.dev/effective-dart/style#identifiers).

The CLI and VS Code use these settings for new files. IconWire also reuses files whose paths differ only by case, so the project works on case-insensitive file systems. A setting that produces a different path can generate an additional file. Commit the configuration so your team uses the same settings.

## Migrate existing references

In VS Code, open the IconWire sidebar and select the gear → **Migrate Icons…**. Choose **Flutter Material Icons**, **Material Symbols**, or **Both**. You can also start from the migration link in `iconwire.toml`.

From a terminal, use the following steps.

1. Scan the package and preview the migration.

   ```sh
   iconwire scan
   iconwire migrate --dry-run
   ```

2. Review the planned source edits, new icon files, and skipped references.
3. Commit or stash other work, then apply the reviewed migration.

   ```sh
   iconwire migrate --auto-yes
   ```

4. Run the scan again. Review any remaining references, run `flutter analyze`, and build the release target you ship.

Use `--from icons` for Flutter's `Icons.*` or `--from symbols` for `material_symbols_icons` `Symbols.*`. With no source flag, the command previews both. To migrate just `Icons.settings`, run `iconwire migrate --from icons --only settings --dry-run`. Repeat `--only` for multiple constants. Use `--map OLD=SYMBOL` to override a mapping and repeat the same flags when applying.

The analyzer follows resolved imports and aliases, including `material_ui`. It adds imports to the owning library for Dart parts and preserves const expressions and right-to-left mirroring. Plain Flutter `Icons` constants map to filled outlined symbols. `Symbols.*` constants map to regular outlined, rounded, or sharp files. Generated outlines use fixed font axes. The preview skips direct uses with explicit font variations, `Icon` arguments that icon widgets lack (such as `weight` or `shadows`), TwoTone variants, and names without an exact match.

`Icon(Icons.home, size: 20)` becomes `HomeIcon(size: 20)`. An icon kept in a variable, such as `const back = Icons.arrow_back;`, becomes `ArrowBackIcon.data`, and each `Icon(back)` becomes `SymbolIcon(back)`. If a migrated icon also flows somewhere that needs `IconData`, such as `const IconData add = Icons.add;` or a widget parameter typed `IconData`, the preview fails and lists those lines. Change them by hand, or leave the icon out with `--only`. Review usages that get variation settings from an `IconTheme` or a wrapper before applying. Adaptive and animated icon APIs require manual migration. After migrating Material Symbols, check for remaining package references before removing `material_symbols_icons` yourself.

A preview can populate IconWire's tool cache. Project files are written only when you apply.

## Enable the optional Dart lint

Run `iconwire flutter lint-path`. Add the printed absolute path to the top-level `plugins` section of your existing `analysis_options.yaml`:

```yaml
plugins:
  iconwire_flutter:
    path: /absolute/path/printed/by/iconwire
    diagnostics:
      prefer_material_symbols: true
```

Restart the Dart analysis server. To enforce the lint from a terminal, run `dart analyze --fatal-infos`. If the analyzer requests plugin trust, review the configured plugin path and follow the prompt. To suppress a single occurrence, use `// ignore: iconwire_flutter/prefer_material_symbols`. For a shared CI setup, point `path` at a copy of `cli/flutter_support` available to every developer and CI runner. [Dart analyzer plugin configuration](https://dart.dev/tools/analyzer-plugins)

## Troubleshooting

### Git changes block a new icon

Adding a new icon writes generated Dart files under `lib/iconwire/`. Save your edits, then commit or stash the changes before inserting. An icon whose file already exists can be inserted while you edit.

### An icon file from an older IconWire is rejected

IconWire won't overwrite icon files from earlier versions. For each icon, remove the old generated Dart file and commit that removal, then preview and import it again. Change `SymbolIcon(home)` or `Icon(home)` usages to `HomeIcon()`.

Versions that generated `const IconData` files also added fonts in `assets/iconwire/` and `pubspec.yaml`. Keep the shared `IconWireSymbols` font entries and `assets/iconwire/` until the last font-backed icon has been replaced and the app builds.

### The analyzer reports `ambiguous_import`

IconWire adds an import prefix when another import already brings the icon's name into scope. To repair an older ambiguous reference, give the generated file import a prefix and qualify the icon reference:

```dart
import 'iconwire/home.dart' as symbols;

const homeIcon = symbols.HomeIcon();
```

Run `flutter analyze` again to verify the fix. [Dart's `ambiguous_import` diagnostic](https://dart.dev/tools/diagnostics/ambiguous_import)
