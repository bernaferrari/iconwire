# IconWire agent instructions

For any task that inspects, imports, replaces, migrates, or switches Compose Material icon backends, read and follow [skills/iconwire/SKILL.md](skills/iconwire/SKILL.md).

Use `iconwire agent --project <root>` as the canonical machine-readable discovery interface. Prefer `scan --json`, `search --json`, and JSON config over parsing human-readable output. Preview mutations before applying them, retain the clean-git gate, and never use `--force` without explicit user authorization.

When changing IconWire itself, verify the affected surfaces:

- Rust: `cd cli && cargo fmt --all -- --check && cargo test && cargo clippy --all-targets -- -D warnings`
- End to end: `./scripts/smoke-test.sh`
- VS Code: `cd vscode && npm test && npm run lint`
- Android Studio: `cd plugin && ./gradlew test buildPlugin`

Do not edit generated build output under `cli/target`, `vscode/out`, or `plugin/build`.
