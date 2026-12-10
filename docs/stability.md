# Stability and versioning

IconWire writes into your repository, so this page lists what can change between versions and how you will hear about it.

## Before 1.0

IconWire is at 0.x. A minor release (0.1 → 0.2) can change any surface below, and the [changelog](../CHANGELOG.md) lists each change under **Changed** or **Removed** with the migration step. Patch releases (0.1.0 → 0.1.1) only fix bugs.

## Stable surfaces

These are the interfaces other tools and your project depend on. From 1.0, a breaking change to any of them requires a major version.

| Surface | Where it's defined | Compatibility rule |
| --- | --- | --- |
| Agent manifest | `iconwire agent`, versioned by `schema_version` and `tool.interface` | New fields can be added. Removing or renaming a field bumps `schema_version`. |
| JSON output | `scan --json`, `search --json`, `config --export` ([contract](../skills/iconwire/references/cli-contract.md)) | Same as the agent manifest. |
| Command-line flags | `iconwire <command> --help` | Flags are not removed without a deprecation release that warns on use. |
| `iconwire.toml` keys | [`iconwire.toml.example`](../iconwire.toml.example) | Unknown or renamed keys fail with a message that names the replacement. |
| Generated files | The `// iconwire:` and `// <iconwire-icon …>` metadata headers | Newer versions keep reading files that older versions generated. |

The editor extensions call the CLI only through these surfaces. CI checks that every flag the Android Studio plugin sends is accepted by the CLI it ships with.

## Not covered

Human-readable terminal output, the layout of IconWire's download cache, and the internals of `cli/flutter_support` can change in any release.

## Deprecation

When a stable surface changes, the old form keeps working for at least one minor release, prints a warning that names the replacement, and appears under **Deprecated** in the changelog before it is removed.
