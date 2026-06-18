#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CLI="$ROOT/cli/target/debug/iconwire"
FIXTURE="$ROOT/fixtures/sample-compose-app"

cd "$ROOT/cli"
cargo build --quiet
cargo test --quiet

echo "==> iconwire bootstrap (cached)"
"$CLI" bootstrap 2>&1 | grep -qi "cached\|ready\|icons"

echo "==> iconwire config --export"
"$CLI" config --project "$FIXTURE" --export /tmp/iconwire-config.json
test -s /tmp/iconwire-config.json

echo "==> iconwire scan"
SCAN_OUT="$("$CLI" scan --project "$FIXTURE" 2>&1)"
echo "$SCAN_OUT"
echo "$SCAN_OUT" | grep -q "Favorite"
echo "$SCAN_OUT" | grep -q "Settings"
echo "$SCAN_OUT" | grep -q "material-icons"
echo "$SCAN_OUT" | grep -q "Search\|Menu"

echo "==> iconwire migrate --dry-run"
MIGRATE_OUT="$("$CLI" migrate --project "$FIXTURE" --dry-run --force 2>&1)"
echo "$MIGRATE_OUT"
echo "$MIGRATE_OUT" | grep -qi "preview complete"
echo "$MIGRATE_OUT" | grep -q "AppIcons"

echo "==> iconwire replace Favorite --dry-run --import --force"
REPLACE_OUT="$("$CLI" replace Favorite --project "$FIXTURE" --dry-run --import --force 2>&1)"
echo "$REPLACE_OUT"
echo "$REPLACE_OUT" | grep -qi "preview complete\|Code replacements"

echo "==> iconwire cleanup (dry-run)"
CLEANUP_OUT="$("$CLI" cleanup --project "$FIXTURE" 2>&1)"
echo "$CLEANUP_OUT"

echo "==> All smoke tests passed"