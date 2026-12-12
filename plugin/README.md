# IconWire for Android Studio

Browse Material Symbols, add an icon to a Compose project, or migrate existing icon references. The plugin is built against Android Studio 2025.1.2 and declares compatibility starting at platform build 251. [Android Studio 2025.1.2 release notes](https://developer.android.com/studio/releases/past-releases/as-narwhal-feature-drop-release-notes)

> These screenshots and controls reflect `main`. To try them before the next release, [build the plugin from source](#build-from-source).

## Set up

1. For v0.0.1 or a source build, install the [matching CLI](../README.md#install) and check `iconwire --version`. The release workflow on `main` bundles the CLI in the plugin ZIP.
2. Download the plugin ZIP from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest). In Android Studio, open **Settings → Plugins**, click the gear, and choose **Install Plugin from Disk**. Select the ZIP and restart if prompted.
3. Open your Gradle project. If Android Studio cannot find the CLI, set its full path in **Settings → Tools → IconWire**. To choose the module or icons folder, copy [the example configuration](../iconwire.toml.example) to `iconwire.toml`; without it, icons go to `src/main/kotlin/ui/icons` in your app module.
4. Choose **Tools → IconWire → Open Material Symbols** to open the picker. Refresh the symbol index if the catalog is empty.

## Browse and insert

<p>
  <img src="images/browser-dark.png" width="344" alt="Islands Dark with Favorite selected in a five-column grid">
  <img src="images/browser-light.png" width="260" alt="Islands Light with a four-column grid">
</p>

These previews show the plugin panel rendered with Android Studio 2026.2.1’s Islands themes. The IDE adds the tool window title bar above it.

Browse the icons or type in **Search symbols**. Hover over an icon for its name. Use the style, optical size and **Fill** controls below search to change the variant.

- In the title bar, click the star to browse **Favorites** or the clock to see your 12 most recent inserts. Click the active filter again to return to the full catalog. The refresh action updates the catalog and fonts.
- In the tool window options menu, choose **Icons Only**, **Grid with Names** or **List**. IconWire remembers your choice.
- Select a symbol to preview it. The star beside its name saves it to Favorites. Hover over the name for its identifier and codepoint or the reference for its file path. The copy button copies the Kotlin reference.
- **Insert Icon** reuses an existing symbol. **Add and Insert** generates a missing icon before inserting it. Both add the import when needed. Open the arrow beside the button for **Import Only** and **Copy Name**.
- Press **Down** or **Enter** in search to focus results. Use the arrow keys to browse, **Enter** or double-click to insert, **/** to return to search and **Esc** to close the preview or clear a search.

If you change tabs, edit the file or move the caret during import, choose the insertion point again. Import uses the backend in `iconwire.toml` and requires a clean Git worktree.

## Migrate existing icons

- Choose **Tools → IconWire → Scan for Deprecated Icons** to see Compose icon references and old Gradle dependencies.
- Open **Settings → Tools → IconWire → Migrate Icons…**. Choose **Compose Material Icons** to migrate to Kotlin vectors, Android drawable XML, or `compose-icons`. Choose **Material Symbols Library** to move direct `compose-icons` references into Kotlin or XML. Choose **Generated Material Symbols** to switch icons already wired by IconWire. Review the preview before applying from a clean worktree.
- To approve icons individually, choose **Tools → IconWire → Migrate Icons… → Individual Icons**.
- Choose **Switch Icon Backend…** to regenerate the icon files as Kotlin vectors, `compose-icons`, or Android XML. The names stay the same, so your code keeps compiling.

For module paths, output modes, and selective CLI commands, see the [Compose guide](../docs/compose.md).

## Build from source

From the `plugin` directory, use JDK 21 and run `./gradlew test buildPlugin`. Gradle writes the plugin ZIP under `plugin/build/distributions/` in the checkout.
