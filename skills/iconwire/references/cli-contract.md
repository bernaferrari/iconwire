# IconWire CLI contract

## Commands for automation

| Operation | Command | Writes project |
|---|---|---:|
| Agent discovery | `iconwire agent --project <root>` | No |
| Resolved config | `iconwire config --project <root>` | No |
| Scan | `iconwire scan --project <root> --json` | No |
| Symbol search | `iconwire search <query> --json` | No |
| Migration preview | `iconwire migrate --project <root> --dry-run` | No |
| Safe migration | `iconwire migrate --project <root> --auto-yes` | Yes |
| Backend switch preview | `iconwire switch <vector\|xml\|library> --project <root> --dry-run` | No |
| Safe backend switch | `iconwire switch <vector\|xml\|library> --project <root> --auto-yes` | Yes |
| Cleanup preview | `iconwire cleanup --project <root>` | No |
| Safe cleanup | `iconwire cleanup --project <root> --apply --auto-yes` | Yes |

`agent`, `config` without `--export`, `scan --json`, and `search --json` write only JSON to stdout on success. Commands that preview Compose mutations can produce human-readable output. Treat a nonzero exit code as failure and preserve stderr in the report.

## Agent manifest

`iconwire agent` returns `schema_version: 1` and `tool.interface: "agent-json-v1"`. Each entry under `commands` contains:

- `argv`: arguments ready for direct subprocess execution.
- `mutates_project`: whether the command may write project files.
- `may_require_network`: whether uncached assets can trigger downloads.
- `purpose`: a short behavioral description.

The manifest also includes resolved configuration, key paths, cache readiness, output-mode descriptions, and the required safe sequence.

## Scan report

The scan object contains:

- `usages`: every deprecated icon reference, including `compose_name`, `symbol_name`, `style`, `filled`, `auto_mirrored`, `file`, `line`, `column`, `match_text`, and `suggested_drawable`.
- `unique_icons`: distinct Compose icon names.
- `deprecated_deps`: dependency coordinates within the migration scope, with source file and line.
- `out_of_scope_deprecated_deps`: dependencies in other modules and shared catalog declarations preserved by module-scoped migration.

Do not infer success from `unique_icons` alone. A completed migration requires both `usages` and `deprecated_deps` to be empty.

## Safety and failures

- `--dry-run` previews project edits and can run with pending Git changes.
- `--auto-yes` skips prompts and requires a Git repository with a clean worktree.
- Compose supports `--force` on mutation commands for an explicit, user-authorized bypass of prompts and the clean-worktree gate. Flutter apply commands require a clean worktree.
- Network may be needed for the first index, vector, XML, font, or Gradle library resolution. Cached scans and all `--dry-run` switch previews remain offline.
- `switch` requires an IconWire-managed `AppIcons.kt` with per-icon metadata. Do not guess arbitrary hand-written drawable semantics; import or map the symbol explicitly first.
- `switch ... --cleanup-source` deletes only the old managed drawable files and must be used only when the user asks for source cleanup.
- If a symbol is unknown, use `search --json`; prefer an explicit `icon_mappings` entry over guessing.
- Material Icons `TwoTone` has no equivalent Material Symbols variant and is migrated as outlined; surface this semantic change to the user.


## Flutter

For a Flutter package, the agent manifest includes `project.kind: "flutter"` and supplies `iconwire flutter` argv arrays. `flutter scan --json` returns `project`, `package`, `icons_directory`, and `usages`. Each usage has the Flutter constant `name`, proposed `symbol`, `style`, `filled`, `mirrored`, source `file`, and 1-based UTF-16 `line`, `column`, `end_line`, and exclusive `end_column`. A usage can carry `skipped` with the reason. A migration preview also includes `replacement` for selected, mappable usages and lists changed files. Generated icons are `const SymbolIconData` path data with a shared `lib/iconwire/symbol_icon.dart` widget; IconWire never writes font assets or `pubspec.yaml`. `flutter import <name> --json` reports the requested constant under `members` and its generated file under `changes` when the file needs to be written. First use may populate the external IconWire cache, including in read-only operations.

`flutter info --json` reports `file_layout`, `file_case`, and `constant_case` from the package's `[flutter]` section in `iconwire.toml`. Use the paths and names returned by the CLI when adding relative imports and references. Files that already exist can export a constant from an earlier setting.
