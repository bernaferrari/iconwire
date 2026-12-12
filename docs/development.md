# Develop and package IconWire

The Rust CLI lives in `cli/`. The VS Code extension in `vscode/` and the Android Studio plugin in `plugin/` call the CLI for project changes. The standalone Dart analyzer integration lives in `cli/flutter_support/` and ships inside the CLI.

## Verify a change

Run the checks for the component you changed from the repository root. Use stable Rust for CLI checks, Node.js 22 for VS Code, and JDK 21 for Android Studio.

```sh
(cd cli && cargo fmt --all -- --check && cargo test && cargo clippy --all-targets -- -D warnings)
./scripts/smoke-test.sh
(cd vscode && npm ci && npm test && npm run lint)
(cd plugin && ./gradlew test buildPlugin)
```

Run `./scripts/test-vscode-host.sh` to test registration, scans and offline diagnostics in an isolated VS Code profile. Set `CODE_BIN` to the editor executable if needed. Run `python3 scripts/test-symbol-browser.py` with Python Playwright and Chromium installed for light and dark keyboard and layout checks. An optional output directory receives screenshots. Set `CHROMIUM_BIN` to use an existing Chromium installation.

Run `python3 scripts/benchmark.py [project]` to measure first and repeated discovery, scans and read-only previews. Pass `--cli cli/target/release/iconwire` for release measurements. The benchmark keeps existing caches intact.

The plugin's `CliArgsTest` checks every flag the plugin sends against the CLI's `--help`. It runs when `cli/target/debug/iconwire` exists (or `ICONWIRE_CLI` points at a binary) and is skipped otherwise, so build the CLI first when you change either side.

The consumer tests exercise generated code. Run the Flutter test with Flutter and Dart on `PATH`. Run the Compose test with JDK 21 and Android SDK 36. The focused Kotlin generation test also requires `kotlinc` and Python 3.

```sh
./scripts/test-flutter.sh
./scripts/test-compose-build.sh
python3 scripts/test-generated-kotlin.py
```

## Prepare a GitHub release

1. Move the **Unreleased** entries in [CHANGELOG.md](../CHANGELOG.md) under the new version and date. Any change to a surface listed in the [stability policy](stability.md) belongs under **Changed**, **Deprecated**, or **Removed**, with its migration step.
2. Check the version in `cli/Cargo.toml`, `vscode/package.json`, and `plugin/gradle.properties`. Keep the packages and lockfiles in sync if you change a version.
3. Confirm the repository, homepage, and issue URLs in the package metadata point at the project you are publishing. Confirm the publisher in `vscode/package.json` and the vendor details in `plugin/src/main/resources/META-INF/plugin.xml` before submitting either editor package to a marketplace.
4. Build the CLI and editor packages locally. Use the [VS Code packaging instructions](../vscode/README.md#build-from-source) and the [Android Studio build instructions](../plugin/README.md#build-from-source). Install each package in its editor and test a scan, an insert, and a migration preview in a sample project.
5. Push a `v*` version tag to trigger the [Release workflow](../.github/workflows/release.yml). It builds the CLI for four targets, the Android Studio plugin ZIP, and `iconwire-vscode.vsix`. The workflow attaches `SHA256SUMS` for the downloads. Check the assets and release notes before sharing the release.

The release workflow stages CLI binaries under each editor's `bin/` directory. The editors prefer an explicitly configured executable, then the matching bundled binary, then local installations. The workflow generates `iconwire.rb` from the release tag and SHA-256 digests of the macOS and Linux assets. To install with a local Homebrew tap, copy the formula to the tap's `Formula/` directory and run `brew install <owner>/<tap>/iconwire`.

The GitHub release workflow attaches packages to the release. A listing in the Visual Studio Marketplace or JetBrains Marketplace requires a separate submission. [VS Code extension publishing](https://code.visualstudio.com/api/working-with-extensions/publishing-extension) · [JetBrains plugin publishing](https://plugins.jetbrains.com/docs/intellij/publishing-plugin.html)
