# IconWire for Android Studio

[Browse symbols on the IconWire website](https://iconwire.vercel.app/)

Browse Material Symbols, add an icon to a Compose project, or migrate existing icon references. The plugin is built against Android Studio 2025.1.2 and declares compatibility starting at platform build 251. [Android Studio 2025.1.2 release notes](https://developer.android.com/studio/releases/past-releases/as-narwhal-feature-drop-release-notes)

## Set up

1. In Android Studio or IntelliJ IDEA, open **Settings → Plugins → Marketplace**, search for [IconWire](https://plugins.jetbrains.com/plugin/37413-iconwire), and click **Install**. Restart if prompted.
2. The Marketplace package includes the CLI for macOS (Apple silicon and Intel), Linux x64, and Windows x64. For a source build or the original GitHub v0.0.1 ZIP, install the [matching CLI](../README.md#install) and check `iconwire --version`.
3. Open your Gradle project. If Android Studio cannot find the CLI, set its full path in **Settings → Tools → IconWire**. To choose the module or icons folder, copy [the example configuration](../iconwire.toml.example) to `iconwire.toml`; without it, icons go to `src/main/kotlin/ui/icons` in your app module.
4. Choose **Tools → IconWire → Open Material Symbols** to open the picker. Refresh the symbol index if the catalog is empty.

## Browse and insert

<p>
  <img src="images/android-studio-browse.png" width="47%" alt="Android Studio in dark mode with the filled Favorite symbol selected in Grid with Names.">
  <img src="images/android-studio-search.png" width="47%" alt="Android Studio in light mode showing 17 results for heart and the OutlinedMapPinHeart reference.">
</p>

Browse popular icons or search for `heart` to find **Favorite** and **Map Pin Heart**. Change the style, **Fill**, and optical size below the search field. Select a symbol to preview its Kotlin reference.

- In the title bar, click the star to browse **Favorites** or the clock to see your 12 most recent inserts. Click the active filter again to return to the full catalog. The refresh action updates the catalog and fonts.
- The browser opens in **Grid with Names** by default. Use the grid button beside the filters or the tool window options menu to switch to **Icons Only** or **List**. IconWire remembers your choice.
- The star beside the selected symbol’s name saves it to Favorites. Hover over the name for its identifier and codepoint or the reference for its file path. The copy button copies the Kotlin reference.
- **Insert icon** reuses an existing symbol. **Add & insert** generates a missing icon before inserting it. Both add the import when needed. Open the arrow beside the button for **Import only** and **Copy name**.
- Open a writable Kotlin file with one cursor to insert a symbol. If the preview fails, check the CLI and project settings, then choose **Retry preview**.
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
