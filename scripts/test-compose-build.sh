#!/usr/bin/env bash
# Migrate a valid Android consumer and compile it against the published libraries.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
temp="$(mktemp -d)"
trap 'rm -rf -- "$temp"' EXIT
export ICONWIRE_CACHE_DIR="$temp/cache"
cargo build --quiet --manifest-path "$root/cli/Cargo.toml"
iconwire="$root/cli/target/debug/iconwire"

project="$temp/consumer"
mkdir -p "$project/app/src/main/kotlin/example"
cd "$project"
cat > settings.gradle.kts <<'GRADLE'
pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "iconwire-consumer"
include(":app")
GRADLE
cat > gradle.properties <<'GRADLE'
android.useAndroidX=true
org.gradle.jvmargs=-Xmx2048m
GRADLE
cat > app/build.gradle.kts <<'GRADLE'
buildscript {
    dependencies {
        // This handler is separate from the app's Compose dependencies.
    }
}
plugins {
    id("com.android.library") version "9.4.1"
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21"
}
android {
    namespace = "example"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
    buildFeatures { compose = true }
}
dependencies {
    implementation("androidx.compose.material3:material3:1.4.0")
    implementation("androidx.compose.material:material-icons-core:1.7.8")
}
GRADLE
cat > app/src/main/AndroidManifest.xml <<'XML'
<manifest />
XML
cat > app/src/main/kotlin/example/Screen.kt <<'KOTLIN'
package example

import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable

@Composable
fun Screen() {
    Icon(
        imageVector = androidx.compose.material.icons.Icons.Filled.Home,
        contentDescription = "Home",
    )
}
KOTLIN
cat > .gitignore <<'GIT'
.gradle/
.kotlin/
build/
GIT

git init --quiet
git config user.name IconWire
git config user.email tests@iconwire.dev
if (( $# == 0 )); then
    set -- vector xml library font
fi
for mode in "$@"; do
    cat > iconwire.toml <<CONFIG
module = ":app"
package = "example"
app_icons_path = "src/main/kotlin/example/AppIcons.kt"
output_mode = "$mode"
CONFIG
    git add .
    git commit --quiet --allow-empty -m "Clean $mode consumer"
    "$iconwire" agent --project "$project" > "$temp/agent.json"
    "$iconwire" migrate --project "$project" --dry-run
    test -z "$(git status --porcelain)"
    "$iconwire" migrate --project "$project" --auto-yes
    "$iconwire" scan --project "$project" --json | python3 -c 'import json, sys; report = json.load(sys.stdin); assert not report["usages"] and not report["deprecated_deps"], report'
    "$root/plugin/gradlew" -p "$project" :app:compileDebugKotlin
    git restore -- app/build.gradle.kts app/src/main/kotlin/example/Screen.kt
    git clean -fdq -- app/src/main
done
