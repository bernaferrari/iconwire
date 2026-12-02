# IconWire for Android Studio

Browse Material Symbols, add an icon to a Compose project, or migrate existing icon references. The plugin is built against Android Studio 2025.1.2 and declares compatibility starting at platform build 251. [Android Studio 2025.1.2 release notes](https://developer.android.com/studio/releases/past-releases/as-narwhal-feature-drop-release-notes)

## Set up

1. Install the [IconWire CLI](../README.md#install) and check `iconwire --version`.
2. Download the plugin ZIP from the [latest release](https://github.com/bernaferrari/iconwire/releases/latest). In Android Studio, open **Settings → Plugins**, click the gear, and choose **Install Plugin from Disk**. Select the ZIP and restart if prompted.
3. Open your Gradle project. If Android Studio cannot find the CLI, set its full path in **Settings → Tools → IconWire**. To choose the module or icons folder, copy [the example configuration](../iconwire.toml.example) to `iconwire.toml`; without it, icons go to `src/main/kotlin/ui/icons` in your app module.
4. Choose **Tools → IconWire → Open Material Symbols** to open the picker. Refresh the symbol index if the catalog is empty.

## Browse and insert

Search the catalog in the **Material Symbols** tool window. Use the style, Fill, and optical-size controls to choose a variant. Select **Insert at Cursor** when the icon already exists in the project, or **Import & Insert** to generate its Kotlin file and insert a reference such as `OutlinedHome`, with its import. The import step uses the backend in `iconwire.toml` and requires a clean Git worktree.

## Migrate existing icons

- Choose **Tools → IconWire → Scan for Deprecated Icons** to see Compose icon references and old Gradle dependencies.
- Open **Settings → Tools → IconWire → Migrate Icons…**. Choose **Compose Material Icons** to migrate to Kotlin vectors, Android drawable XML, or `compose-icons`. Choose **Material Symbols Library** to move direct `compose-icons` references into Kotlin or XML. Choose **Generated Material Symbols** to switch icons already wired by IconWire. Review the preview before applying from a clean worktree.
- To approve icons individually, choose **Tools → IconWire → Migrate Icons… → Individual Icons**.
- Choose **Switch Icon Backend…** to regenerate the icon files as Kotlin vectors, `compose-icons`, or Android XML. The names stay the same, so your code keeps compiling.

For module paths, output modes, and selective CLI commands, see the [Compose guide](../docs/compose.md).

## Build from source

From the `plugin` directory, use JDK 21 and run `./gradlew test buildPlugin`. Gradle writes the plugin ZIP under `plugin/build/distributions/` in the checkout.
