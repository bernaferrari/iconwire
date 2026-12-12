# IconWire for VS Code

Search Material Symbols, insert a Dart widget or Kotlin reference, and preview migrations from `Icons.*`. The browser supports Flutter, Jetpack Compose, and Compose Multiplatform.

![The IconWire symbol browser in dark and light themes. Left: the Popular section with Favorite selected and Fill on, showing the code it inserts and the Insert Icon action. Right: a search for "arrow" in the Rounded style, with the matching part of each name highlighted and Arrow Forward selected.](images/symbol-browser.png)

> This guide shows the development version on `main`. To try the updated browser before the next release, [build the extension from source](#build-from-source).

## Requirements

- For v0.0.1 or a source build, put the [`iconwire` CLI](https://github.com/bernaferrari/iconwire#install) on your `PATH` or set `iconwire.cliPath`. The release workflow on `main` bundles the CLI in the VSIX.
- **Flutter:** a Flutter SDK with Dart 3.11 or later, and `dart` on the extension host's `PATH`.
- **Compose:** nothing extra. To choose the module or icons folder, add an `iconwire.toml` at your Gradle project root (copy [`iconwire.toml.example`](https://github.com/bernaferrari/iconwire/blob/main/iconwire.toml.example)).
- Git with a clean worktree when generating new icons or applying a migration.

## Getting started

1. Download `iconwire-vscode.vsix` from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest).
2. Choose **Extensions → ⋯ → Install from VSIX…** and select the downloaded file. You can also install it from your terminal.

   ```sh
   code --install-extension iconwire-vscode.vsix
   ```

3. Open your project folder. For Flutter, run `flutter pub get` first.
4. Click **IconWire** in the Activity Bar (or run **IconWire: Open Material Symbols Browser**). The first load downloads the symbol index and preview fonts, which takes a few seconds.

## Using the symbol browser

Type to search. Results are ranked by how well the name matches, and the matching part of each name is highlighted. Small typos are forgiven (`serach` finds `search`), and common synonyms work too (`heart` finds `favorite`, `user` finds `person`). Clear the search to see favorites and recent inserts, then popular icons and the full catalog.

Use the grid button at the right of the toolbar to hide or show names. IconWire remembers your choice in `iconwire.showNames`.

Pick a style (**Outlined**, **Rounded**, **Sharp**), toggle **Fill**, and choose an **Optical size**. Optical size tunes the glyph's stroke and detail for the size it will be shown at — it doesn't set the rendered size, which you still control in your app code.

Select an icon to preview it and copy its code. Click the star to save it as a favorite. Hover over the name to see the identifier and Unicode codepoint, or over the code to see the destination file when available.

| Button | What it does |
| --- | --- |
| **Insert icon** | Inserts the icon at the cursor in the active Dart or Kotlin file. |
| **Add & insert** | Generates a missing Kotlin symbol and inserts it into the active project. |
| **Add multiple…** | Select Flutter symbols to preview and generate together using the current style, fill, and optical size. |

You can also insert the selected icon from the editor’s right-click menu.

### Keyboard

| Key | Action |
| --- | --- |
| <kbd>/</kbd> | Focus search |
| <kbd>↓</kbd> / <kbd>Enter</kbd> in search | Jump into the results |
| Arrow keys, <kbd>Home</kbd>, <kbd>End</kbd> | Move through the grid |
| <kbd>Enter</kbd> or double-click | Insert the selected icon |
| <kbd>Esc</kbd> | Clear the search (while typing), or close the details panel |

## Inserting icons

**Flutter.** **Insert icon** writes one Dart file per icon under `lib/iconwire/`, holding an icon widget drawn from the Material Symbols outline, and adds a relative import to your Dart source. For example, from a file directly under `lib/`, an outlined Home icon is inserted as:

```dart
import 'iconwire/home.dart';

HomeIcon()
```

With the caret inside an existing `Icon(...)`, the whole call is replaced and its `size`, `color`, and `semanticLabel` are kept: `Icon(Icons.home, size: 20)` becomes `HomeIcon(size: 20)`. Icon widgets follow `IconTheme` like `Icon` does. IconWire adds no font assets or `pubspec.yaml` entries. If another import already provides the same name, IconWire adds an import prefix. To change `file_layout` or `file_case`, run **IconWire: Open Flutter Settings**, which opens your package's `iconwire.toml`.

**Kotlin / Compose.** The picker shows **Insert icon** for an existing symbol and **Add & insert** when it needs to generate the symbol first. Each Compose icon is its own Kotlin file in `icons_dir` (by default `src/main/kotlin/ui/icons`), and IconWire adds its import. An outlined Home icon is inserted as:

```kotlin
import com.example.ui.icons.OutlinedHome

Icon(OutlinedHome, contentDescription = "Home")
```

IconWire inserts the `OutlinedHome` reference at the cursor; the `Icon` call is yours.

> Adding a new icon changes project files, so it needs a clean Git worktree. Save your edits and commit or stash them first. If the worktree isn't clean, IconWire offers to open Source Control.

## Migrating existing icons

Click the gear in the IconWire sidebar and choose **Migrate Icons…** (or run the same command from the Command Palette, or use the migration link in `iconwire.toml`).

- **Flutter:** migrate `Icons.*`, `Symbols.*` from `material_symbols_icons`, or both. IconWire generates individual Dart files and relative imports.
- **Compose:** choose what you're migrating from:
  - **Compose Material Icons** → local Kotlin vectors, Android drawable XML, or `compose-icons`.
  - **Material Symbols Library** → moves direct `compose-icons` references into local Kotlin or XML.
  - **Generated Material Symbols** → switches icons IconWire already wired to another backend.

Every migration is previewed in **Output → IconWire** first. Select **Apply** once you've reviewed it and your worktree is clean.

To handle a single icon instead, run **IconWire: Scan for Material Icons** and open the **Quick Fix** menu (<kbd>⌘.</kbd> / <kbd>Ctrl+.</kbd>) on the highlighted usage.

## Commands

| Command | Description |
| --- | --- |
| **IconWire: Open Material Symbols Browser** | Show the symbol browser. |
| **IconWire: Insert Icon** | Insert the selected symbol at the cursor. |
| **IconWire: Add Kotlin Icon to Project and Insert** | Generate the selected symbol, then insert it. |
| **IconWire: Scan for Material Icons** | Highlight `Icons.*` usages, each with a Quick Fix. |
| **IconWire: Migrate Icons…** | Choose a migration, preview it, then apply. |
| **IconWire: Preview Full Migration** | Preview a full migration without changing files. |
| **IconWire: Switch Icon Backend** | *Compose.* Preview or switch between local Kotlin vectors, `compose-icons`, and Android XML. |
| **IconWire: Cleanup Unused ic_\* Drawables** | *Compose.* Find unused Android XML icon resources. |
| **IconWire: Refresh Symbol Index** | Re-download the catalog (also the ⟳ button in the sidebar). |
| **IconWire: Open Settings** | Open IconWire's settings (also the gear in the sidebar). |
| **IconWire: Open Flutter Settings** | Open your Flutter package's `iconwire.toml`. |

## Settings

| Setting | Default | Description |
| --- | --- | --- |
| `iconwire.cliPath` | *(empty)* | Full path to the `iconwire` CLI. Leave empty to use the bundled binary or a local installation. |
| `iconwire.scanOnSave` | `true` | Scan Kotlin and Flutter Dart files for Material Icons usages when you save. |
| `iconwire.defaultStyle` | `outlined` | Style the browser starts with: `outlined`, `rounded`, or `sharp`. |
| `iconwire.defaultSize` | `24` | Optical size, in dp, the browser starts with (20–48). |
| `iconwire.showNames` | `true` | Show each symbol's name under its icon. Also toggled by the layout switch in the browser. |
| `iconwire.preferFilled` | `false` | Start the browser with Fill turned on. |

## Troubleshooting

- **"Symbols unavailable" or an empty browser.** Make sure a project folder is open, then click ⟳ in the sidebar header (**IconWire: Refresh Symbol Index**).
- **The extension can't find the CLI.** Set `iconwire.cliPath` to the binary's full path.
- **Flutter uses the wrong Dart.** Set `ICONWIRE_DART` in the extension host's environment to the Dart executable you want.
- **"Commit or stash your changes".** Adding or migrating icons needs a clean Git worktree. Commit or stash, then try again.

## Build from source

With Node.js 22:

```sh
cd vscode
npm ci
npm run compile
```

- **Package:** `npm run package -- -o iconwire-vscode.vsix`, then install it with **Extensions: Install from VSIX…**.
- **Develop:** run `code --extensionDevelopmentPath="$PWD"` from the `vscode` folder.
- **Test:** `npm test && npm run lint`.
