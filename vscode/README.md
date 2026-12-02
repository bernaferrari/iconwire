# IconWire for VS Code

**Find any of the 4,300+ Material Symbols, drop it into your Flutter or Compose code, and migrate old `Icons.*` usages — without leaving the editor.**

![The IconWire symbol browser in dark and light themes. Left: the Popular section with Favorite selected and Fill on, showing the code it inserts and the Insert Icon action. Right: a search for "arrow" in the Rounded style, with the matching part of each name highlighted and Arrow Forward selected.](images/symbol-browser.png)

- **Browse and search** every Material Symbol in Outlined, Rounded, or Sharp, with Fill and optical size, right in the sidebar. Tiles show readable names with search matches highlighted. Select a tile to see its exact identifier.
- **Insert in one click.** IconWire writes the icon reference at your cursor and adds the import for you.
- **Add icons on demand.** Flutter gets one small Dart file per icon, holding the outline extracted from the Material Symbols font; Compose gets the icon generated in the backend you configured (local Kotlin vectors, Android drawable XML, or `compose-icons`).
- **Migrate safely.** Preview every change in the Output panel before anything is written, and apply only on a clean Git worktree.
- **Catch stragglers.** Deprecated `Icons.*` usages are flagged as you save, each with a Quick Fix.

## Requirements

- The [`iconwire` CLI](https://github.com/bernaferrari/iconwire#install) on your `PATH` (or set `iconwire.cliPath`).
- **Flutter:** a Flutter SDK with Dart 3.11 or later, and `dart` on the extension host's `PATH`.
- **Compose:** nothing extra. To choose the module or icons folder, add an `iconwire.toml` at your Gradle project root (copy [`iconwire.toml.example`](https://github.com/bernaferrari/iconwire/blob/main/iconwire.toml.example)).
- Git. IconWire only changes project files when the worktree is clean, so every change is easy to review and undo.

## Getting started

1. Download the CLI and `iconwire-vscode.vsix` from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest). Add the CLI to your `PATH` and check it with `iconwire --version`.
2. Install the extension: **Extensions → ⋯ → Install from VSIX…** and pick `iconwire-vscode.vsix`, or run:

   ```sh
   code --install-extension iconwire-vscode.vsix
   ```

3. Open your project folder. For Flutter, run `flutter pub get` first.
4. Click **IconWire** in the Activity Bar (or run **IconWire: Open Material Symbols Browser**). The first load downloads the symbol index and preview fonts, which takes a few seconds.

## Using the symbol browser

Type to search. Results are ranked by how well the name matches, and the matching part of each name is highlighted. Small typos are forgiven (`serach` finds `search`), and common synonyms work too (`heart` finds `favorite`, `user` finds `person`). With an empty search, the **Popular** icons come first, followed by the full catalog.

Each icon is labelled with its real identifier, such as `arrow_back_ios`, so you can learn the naming patterns and guess the next one. Prefer a denser grid? Use the layout switch at the right of the toolbar to show icons only; the choice is saved in the `iconwire.showNames` setting.

Pick a style (**Outlined**, **Rounded**, **Sharp**), toggle **Fill**, and choose an **Optical size**. Optical size tunes the glyph's stroke and detail for the size it will be shown at — it doesn't set the rendered size, which you still control in your app code.

Select an icon to open its details: a large preview, its codepoint, and the exact code IconWire will insert, with a button to copy it. Then:

| Button | What it does |
| --- | --- |
| **Insert Icon** | Inserts the icon at the cursor in the active Dart or Kotlin file. |
| **Add and insert** | Generates a missing Kotlin symbol and inserts it into the active project. |
| **Add multiple…** | Select Flutter symbols to preview and generate together using the current style, fill, and optical size. |

Both actions are also in the editor's right-click menu, using whichever icon is selected in the browser.

### Keyboard

| Key | Action |
| --- | --- |
| <kbd>/</kbd> | Focus search |
| <kbd>↓</kbd> / <kbd>Enter</kbd> in search | Jump into the results |
| Arrow keys, <kbd>Home</kbd>, <kbd>End</kbd> | Move through the grid |
| <kbd>Enter</kbd> or double-click | Insert the selected icon |
| <kbd>Esc</kbd> | Clear the search (while typing), or close the details panel |

## Inserting icons

**Flutter.** **Insert Icon** writes one Dart file per icon under `lib/iconwire/`, holding an icon widget drawn from the Material Symbols outline, and adds a relative import to your Dart source. For example, from a file directly under `lib/`, an outlined Home icon is inserted as:

```dart
import 'iconwire/home.dart';

HomeIcon()
```

With the caret inside an existing `Icon(...)`, the whole call is replaced and its `size`, `color`, and `semanticLabel` are kept: `Icon(Icons.home, size: 20)` becomes `HomeIcon(size: 20)`. Icon widgets follow `IconTheme` like `Icon` does. IconWire adds no font assets or `pubspec.yaml` entries. If another import already provides the same name, IconWire adds an import prefix. To change `file_layout` or `file_case`, run **IconWire: Open Flutter Settings**, which opens your package's `iconwire.toml`.

**Kotlin / Compose.** The picker shows **Insert Icon** for an existing symbol and **Add and insert** when it needs to generate the symbol first. Each Compose icon is its own Kotlin file in `icons_dir` (by default `src/main/kotlin/ui/icons`), and IconWire adds its import. An outlined Home icon is inserted as:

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
| `iconwire.cliPath` | *(empty)* | Full path to the `iconwire` CLI. Leave empty to find it on your `PATH`. |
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
