# IconWire for VS Code

Browse Material Symbols, insert icons into Flutter or Kotlin files, and preview migrations before changing your project. IconWire uses a separate CLI for project changes.

## Set up

1. Download the CLI and `iconwire-vscode.vsix` from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest). Add the CLI to your `PATH` and run `iconwire --version`. [CLI installation](https://github.com/bernaferrari/iconwire#install)
2. Open **Extensions → More Actions → Install from VSIX** and choose `iconwire-vscode.vsix`. If you have the `code` command, run `code --install-extension iconwire-vscode.vsix` instead.
3. Open your project folder. For Flutter, use a Flutter SDK with Dart 3.11 or later and run `flutter pub get`. For Compose, copy `iconwire.toml.example` to the Gradle project root as `iconwire.toml` and set the target module and source paths.
4. Select **IconWire** in the Activity Bar, or run **IconWire: Open Material Symbols Browser** from the Command Palette. The first load may download the index and preview fonts.

If the extension cannot find the CLI, set `iconwire.cliPath` to its full path in VS Code settings. The Flutter integration uses `dart` on the extension host's `PATH`. Set `ICONWIRE_DART` in the extension host's environment when you need a specific Dart executable.

## Insert a symbol

Open a Dart or Kotlin file. Scroll through the catalog or search by name. Choose Outlined, Rounded, or Sharp, then set Fill and the optical size. The optical size changes the glyph design. Set the widget size in your app code.

- **Flutter.** Select **Insert Icon**. IconWire writes one `const IconData` file per icon under `lib/iconwire/` and adds a relative import to your Dart source. For example, an outlined Home icon can be inserted as `Icon(home)` with `import 'iconwire/home.dart';` from a file directly under `lib/`.
- **Kotlin.** Use **Insert Icon** for a symbol already in your project. Use **Add to project & insert** to generate the symbol in the configured backend and insert its reference.

Adding a new symbol requires a clean Git worktree. Save your edits and commit or stash them before adding the symbol. In Flutter, the first use of a font variant adds a local font entry to `pubspec.yaml`. Run **IconWire: Open Flutter Settings** to set `file_layout`, `file_case`, and `constant_case` in your package's `iconwire.toml`. IconWire adds an import prefix when another import already provides the icon's name.

## Migrate existing icons

Open the IconWire sidebar and select the gear → **Migrate Icons…**. Select the same command from the Command Palette or the migration link in `iconwire.toml`.

- In Flutter, choose `Icons.*`, `Symbols.*` from `material_symbols_icons`, or both. IconWire generates individual Dart files and relative imports.
- In Compose, choose **Compose Material Icons** to migrate to local Kotlin vectors, Android drawable XML, or `compose-icons`. Choose **Material Symbols Library** to move direct `compose-icons` references into local Kotlin or XML. Choose **Generated Material Symbols** to switch icons already wired by IconWire.

Review the proposed changes in **Output → IconWire**. Select **Apply** when your worktree is clean. To preview one icon, run **IconWire: Scan for Material Icons** and open the match's **Quick Fix** menu.

Use **IconWire: Refresh Symbol Index** to refresh the catalog. For Compose projects, **IconWire: Switch Icon Backend** previews or switches between local Kotlin vectors, `compose-icons`, and Android XML. **IconWire: Cleanup Unused ic_* Drawables** scans for unused Android XML resources.

## Settings

| Setting | Default | Purpose |
| --- | --- | --- |
| `iconwire.cliPath` | Empty | Use an explicit path to the CLI. An empty value enables discovery. |
| `iconwire.scanOnSave` | `true` | Scan Kotlin and Flutter Dart files after a save. |
| `iconwire.defaultStyle` | `outlined` | Choose the starting style. |
| `iconwire.defaultSize` | `24` | Choose the starting optical size in dp. |
| `iconwire.preferFilled` | `false` | Start the picker with Fill enabled. |

## Build from source

With Node.js 22, run the following from the checkout:

```sh
cd vscode
npm ci
npm run compile
```

To create an installable package from the `vscode` folder, run `npm run package -- -o iconwire-vscode.vsix`. Install it using **Extensions: Install from VSIX…**. For a live development session, run `code --extensionDevelopmentPath="$PWD"` from the same folder.
