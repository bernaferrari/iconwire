# Add and migrate Compose icons

Install the [IconWire CLI](../README.md#install) and open the root of your Gradle project. Use the [VS Code extension](../vscode/README.md) or [Android Studio plugin](../plugin/README.md) to work from an editor.

## Set the target module

Copy [the example configuration](../iconwire.toml.example) to `iconwire.toml` at the Gradle project root. Set `module` to the target Gradle module, such as `:app` or `:feature:settings`. Set `app_icons_path` to a Kotlin source path in that module. For shared Compose Multiplatform code, choose the source set where the application uses the icons, such as `src/commonMain/kotlin/com/example/ui/icons/AppIcons.kt`. Commit the configuration before applying changes with IconWire.

`app_icons_path`, `drawable_dir`, and `font_dir` are relative to the configured module. Without `module`, explicit paths are relative to the project root. Use `iconwire config --project .` to inspect the settings and `iconwire scan --json` to check which references and dependencies the migration will cover.

## Add an icon

```sh
iconwire search "arrow back"
iconwire import home --style outlined --dry-run
iconwire import home --style outlined --auto-yes
```

The default `vector` output adds `AppIcons.OutlinedHome` to the generated Kotlin file. Import `AppIcons` from the package shown in that file and pass the property as the `imageVector` in your Compose `Icon` call. Use `--filled` if you want the filled version.

## Migrate Material Icons

```sh
iconwire scan
iconwire migrate --to library --dry-run
iconwire migrate --to library --auto-yes
```

Use `--to library` to migrate to Material Symbols from `compose-icons`. Use `--to vector` for local Kotlin or `--to xml` for Android drawables. When you apply a changed destination, IconWire records it in `iconwire.toml` for future imports. In VS Code or Android Studio, use **Migrate Icons…** in IconWire settings and choose the source and destination.

Review the preview before applying from a clean Git worktree. The migration resolves common `Icons.*` forms, fully qualified references, and import aliases. It preserves icon descriptions and right-to-left auto-mirroring. In vector mode, `Icons.Filled.Home` becomes `AppIcons.Home`. TwoTone icons fall back to outlined Material Symbols.

To migrate one icon first, use `iconwire replace Home --import --dry-run`. Review the changes and repeat the command with `--auto-yes`. Use `iconwire migrate --interactive` for per-icon approval in the terminal.

After applying, rerun `iconwire scan` and build the affected module. Review skipped references and remaining dependencies. Module-scoped migration preserves Gradle dependencies outside the configured module and reports those entries in `out_of_scope_deprecated_deps` in the JSON scan.

## Move Material Symbols into your project

If your source uses `MaterialSymbols.Outlined.Home` or another `compose-icons` variant directly, choose **Material Symbols Library** in the migration picker. From a terminal, preview with `iconwire migrate --from symbols --to vector --dry-run`. Apply with the same options and `--auto-yes` after review.

Use `--to xml` for direct `Icon` arguments. Use Kotlin vectors when the symbol is assigned to an `ImageVector` value or passed through a wrapper. IconWire keeps your declared `compose-icons` dependencies so other source sets can continue using them. Check remaining imports before removing a dependency yourself.

## Choose an output mode

| `output_mode` | Output | Choose it when |
| --- | --- | --- |
| `vector` | Local Kotlin `ImageVector` properties in `AppIcons.kt` | You want Compose vectors in the project. This is the default. |
| `xml` | Android `VectorDrawable` files and Compose painter accessors | Views, notifications, widgets, or XML menus need resource IDs. |
| `library` | `AppIcons` entries backed by `compose-icons` dependencies | You use the published Compose Multiplatform library. Auto-mirrored icons use local Kotlin vectors. |
| `font` | Local variable-font assets and Kotlin helpers | Your project uses IconWire's font-based output. |

The example configuration lists the path and generation settings. Use `icon_mappings` for explicit name overrides, `ignore_icons` for exclusions, and `compose_icons_version` to select the dependency version in library mode. See the [compose-icons source](https://github.com/composablehorizons/compose-icons).

## Switch a managed backend

```sh
iconwire switch vector --dry-run
iconwire switch vector --auto-yes
```

`switch` accepts `vector`, `xml`, and `library`. Use it to turn Material Symbols wired by IconWire into local Kotlin or Android XML, or to switch those files to the library. It keeps the generated symbol names and updates affected Compose calls and configuration. Review the preview before applying. When switching from XML, you can pass `--cleanup-source` to remove old IconWire drawables that have no remaining references.

If you need one standalone Android drawable, preview `iconwire import home --xml --no-app-icons --dry-run` and apply with `--auto-yes`. For older or handwritten files, choose a separate generation path or import an explicit symbol mapping before switching.

## Clean up unused XML drawables

Run `iconwire cleanup` for a preview. After reviewing the listed `ic_*` resources, use `iconwire cleanup --apply --auto-yes` from a clean Git worktree.
