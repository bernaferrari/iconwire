#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CLI="$ROOT/cli/target/debug/iconwire"
FIXTURE="$ROOT/fixtures/sample-compose-app"

cd "$ROOT/cli"
cargo build --quiet

echo "==> iconwire config --export"
"$CLI" config --project "$FIXTURE" --export /tmp/iconwire-config.json
test -s /tmp/iconwire-config.json

echo "==> iconwire scan"
SCAN_OUT="$("$CLI" scan --project "$FIXTURE" 2>&1)"
echo "$SCAN_OUT"
echo "$SCAN_OUT" | grep -q "Favorite"
echo "$SCAN_OUT" | grep -q "Settings"
echo "$SCAN_OUT" | grep -q "material-icons"

echo "==> iconwire migrate --dry-run"
MIGRATE_OUT="$("$CLI" migrate --project "$FIXTURE" --dry-run --force 2>&1)"
echo "$MIGRATE_OUT"
echo "$MIGRATE_OUT" | grep -qi "preview complete"

echo "==> All smoke tests passed"