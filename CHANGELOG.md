# Changelog

All notable changes to IconWire are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the [stability policy](docs/stability.md).

## [Unreleased]

### Added

- Android Studio’s symbol browser uses native search and insertion controls, title bar filters for favorites and recent inserts, and three gallery layouts.
- A more compact VS Code symbol browser with a single toolbar, responsive grid, and selection preview.
- Compose migration previews with `--dry-run --json`, shared editor symbol resolution, and `iconwire doctor`.
- Release editor packages with bundled CLIs, a Homebrew formula, VS Code favorites and recently inserted symbols, and Android Studio previews using variable-font outlines.
- Recovery from failed Compose writes, dependency-only migrations, and incomplete scan warnings in both editors. Offline Flutter setup now runs Dart package resolution in offline mode.
- `--offline` global flag and `ICONWIRE_OFFLINE=1`. Offline runs use only cached downloads and fail before writing anything when an asset is missing.
- Android drawable XML downloads are now cached like Kotlin vectors, fonts, and codepoints.
- Downloads use connection and request timeouts and retry connection failures, timeouts, HTTP 429, and HTTP 5xx responses.
- `scan` and `migrate` find icons used through a Material star import, such as `import androidx.compose.material.icons.outlined.*` with `Icon(Settings, …)`. A bare name counts only when it is a Material Symbol (the names are downloaded on first use if they aren't cached), the file has a single Material star import, and nothing in the file or package declares or imports the same name. The star import itself is kept. When the names are unavailable, such as offline with a cold cache, the scan reports a warning on stderr and in the new `warnings` field of `scan --json` instead of silently skipping those icons.

### Fixed

- An unterminated string literal no longer hides every icon reference after it from `scan` and `migrate`.
- Cache files are written atomically, so an interrupted download can no longer leave a truncated font or icon that later runs reuse.
- Android Studio: inserting an icon now adds its import when the file already imports a longer name, such as `HomeWork` for `Home`.
- Android Studio: the caret action no longer treats app-defined objects such as `AppIcons.Filled.Home` as Material Icons.
- Android Studio: the plugin honours `ICONWIRE_CACHE_DIR` and `ICONWIRE_OFFLINE`, so it shares the CLI's cache.
- Android Studio: Git status reports the new path for renamed files.
- Removing a deprecated dependency written across lines, such as `implementation(` / `"…:material-icons-extended"` / `)`, now removes the whole call instead of leaving an empty `implementation()` that breaks the Gradle build.
- Gradle files keep their CRLF line endings and missing final newline, and files without a deprecated dependency are no longer rewritten.
- Generated imports are no longer inserted inside a string or comment that contains an `import` line, and they use the file's CRLF line endings.
- Projects inside a folder named `build` (for example `~/build/app`) are scanned again; they previously reported no icons. Source packages named `build` or `target` are scanned too, so `cleanup` no longer deletes drawables that only those files use.
- Dependency removal and scanning skip `node_modules`, so React Native and Kotlin Multiplatform projects no longer have Gradle files inside dependencies edited.
- VS Code: concurrent scans no longer share a temporary export file, which could drop diagnostics.
- Removing stale Material imports no longer deletes matching text inside a string or comment, and an `import` line inside a string no longer counts as an existing import.
- Source, Gradle, and generated files are written atomically, through symlinks, and with their permissions kept, so an interrupted run cannot leave a half-written file.
- Library-mode dependency sync keeps CRLF line endings and no longer rewrites a build file it doesn't change.
- `cleanup` and the dependency-removal guard read files in other encodings, such as Latin-1 Java, instead of stopping with an error.

### Changed

- `iconwire.toml` is now validated: unknown or removed settings fail with a message that suggests the right key (for example, `generate_app_icons` → `generate_icon_files`), instead of being silently ignored.
- The CLI no longer panics on unexpected input; former `unwrap` and `expect` paths now return errors or skip the affected match.
- The Flutter helper is split into focused libraries under `cli/flutter_support/lib/src/`.
- Compose `scan --json` reports `column` in UTF-16 code units, matching the Flutter report and editors. Lines with emoji or other characters outside the Basic Multilingual Plane before an icon previously put VS Code warnings in the wrong place.

## [0.0.1] - 2026-12-01

First public release: the `iconwire` CLI for Compose and Flutter, the VS Code extension, and the Android Studio plugin.

### Removed since the pre-release builds

- Flutter `SymbolIconData` constants, font-based `IconData` files, and the `lib/iconwire_icons.dart` exclusion.
- The `generate_app_icons` and `compose-icons` configuration aliases.

[Unreleased]: https://github.com/bernaferrari/iconwire/compare/v0.0.1...HEAD
[0.0.1]: https://github.com/bernaferrari/iconwire/releases/tag/v0.0.1
