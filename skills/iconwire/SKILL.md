---
name: iconwire
description: Inspect, import, or migrate Material Symbols with IconWire in Flutter, Jetpack Compose, and Compose Multiplatform. Use for Flutter Icons and standalone Dart vector icon files, or for Compose material-icons dependencies, Icons variants, generated icon files, backend switches, and drawable cleanup.
---

# IconWire

Use the CLI's JSON interfaces for discovery and inspection. Preview every mutation, apply from a clean Git worktree, and verify the project afterward.

## Locate the CLI

Prefer `iconwire` on `PATH`. In an IconWire source checkout, fall back to:

```bash
cargo run --manifest-path cli/Cargo.toml --
```

If neither works, stop and ask the user to install or build IconWire. Do not recreate its migration logic manually.

## Run the safe workflow

1. Read the agent contract:

   ```bash
   iconwire agent --project <project-root>
   ```

   Parse stdout as JSON. Execute command arguments as an argv array, never by concatenating an untrusted project path into a shell string.

2. Follow `project.kind`. For `flutter`, use the Flutter workflow below. For Compose, inspect the configuration and scan:

   ```bash
   iconwire config --project <project-root>
   iconwire scan --project <project-root> --json
   ```

3. Resolve uncertain icon names before changing mappings:

   ```bash
   iconwire search <query> --json
   ```

4. Preview the complete migration:

   ```bash
   iconwire migrate --project <project-root> --dry-run
   ```

   Add `--to vector`, `--to xml`, or `--to library` to choose a destination. Use the same flag when applying. Summarize affected files, output mode, variant mappings, dependency removals, and any TwoTone fallback.

5. Apply only when the user requested implementation:

   ```bash
   iconwire migrate --project <project-root> --auto-yes
   ```

   `--auto-yes` retains the clean-git requirement. Never add `--force` unless the user explicitly authorizes bypassing that gate.

6. Verify:

   ```bash
   iconwire scan --project <project-root> --json
   ```

   Require empty `usages` and `deprecated_deps`, then run the project's relevant build/tests. Inspect the diff for the generated icon files in `icons_dir`, source rewrites and imports, and Gradle cleanup.

## Flutter projects

Run `flutter pub get` before a resolved scan. Preview with `iconwire flutter migrate --project <root> --dry-run`. Use `--from icons` for Flutter `Icons.*` or `--from symbols` for `material_symbols_icons` `Symbols.*`, or omit the flag to include both. Review the Dart edits and any skipped icons. Each icon becomes a widget such as `HomeIcon`: `Icon(Icons.home, size: 20)` becomes `HomeIcon(size: 20)`, and an icon stored in a variable becomes `HomeIcon.data`, painted with `SymbolIcon(...)`. The preview fails, listing locations, when a migrated icon is used as `IconData` elsewhere. Apply from a clean Git worktree with `--auto-yes` and the same source flags. Check `iconwire flutter scan --project <root> --json`, run `flutter analyze`, and verify the release build for the target the app ships. Use `flutter import <name>` to generate an individual Dart icon file under `lib/iconwire/`. Use `flutter lint-path` to configure the opt-in Dart analyzer rule.

## Choose an output mode

- Keep `vector` unless the project requires another mode. It generates cached Compose `ImageVector` properties and is the lowest-friction Compose/KMP option.
- Use `xml` for notifications, widgets, Views, XML menus, shortcuts, or other resource-ID consumers.
- Use `library` when the user prefers `composablehorizons/compose-icons`. IconWire adds only the used Material Symbols variant artifacts and keeps auto-mirrored directional icons local for correct RTL behavior.
- Preserve `font` when the existing `iconwire.toml` deliberately selects it; it is supported but not the default.
- Use `--vector`, `--xml`, `--library`, or `--font` to select a backend for a project's first icons. Use `switch` once icons are generated, or `--xml --no-icon-files` for a standalone resource.

Each icon is its own Kotlin file in `icons_dir`, declaring one top-level property in the icons package, and call sites import it. Variant names are collision-free: `Icons.Filled.Home` becomes `Home`, while alternatives use names such as `OutlinedHome`, `RoundedHome`, and `AutoMirroredArrowBack`. When a file already uses the name for something else, IconWire writes the fully qualified name.

## Handle focused requests

- Import icons only: `iconwire import <names...> --project <root>` plus an optional mode/style/fill override.
- Replace selected usages: preview with `iconwire replace <names...> --project <root> --import --dry-run`; apply with `--auto-yes` after review.
- Convert direct `compose-icons` Material Symbols: preview with `iconwire migrate --from symbols --to vector --project <root> --dry-run`. Use `--to xml` for direct `Icon` arguments. Apply the same source and target with `--auto-yes` after review.
- Switch managed backends: preview with `iconwire switch <vector|xml|library> --project <root> --dry-run`; apply the same target with `--auto-yes`. The generated names stay the same, so call sites keep compiling.
- Convert managed drawables to Kotlin: use `switch vector`; retain XML by default, and add `--cleanup-source` only when the user explicitly wants the old managed files deleted.
- Preview unused XML: `iconwire cleanup --project <root>`.
- Delete unused XML only when requested: rerun with `--apply --auto-yes` after reviewing the preview.

Read [references/cli-contract.md](references/cli-contract.md) when consuming scan fields, diagnosing failures, or integrating another agent runtime.
