#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CLI="$ROOT/cli/target/debug/iconwire"
FIXTURE="$ROOT/fixtures/sample-compose-app"
TEST_CACHE="$(mktemp -d)"
trap 'rm -rf -- "$TEST_CACHE"' EXIT
export ICONWIRE_CACHE_DIR="$TEST_CACHE"

mkdir -p "$TEST_CACHE/fonts"
printf '%s\n' 'delete e872' 'home e88a' 'search e8b6' > "$TEST_CACHE/fonts/codepoints.txt"
printf 'test-font' > "$TEST_CACHE/fonts/MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf"
printf '%s\n' \
  '{"version":2,"updated_at":"fixture","icons":[' \
  '{"name":"delete","codepoint":"e872","styles":["outlined","rounded","sharp"]},' \
  '{"name":"home","codepoint":"e88a","styles":["outlined","rounded","sharp"]},' \
  '{"name":"search","codepoint":"e8b6","styles":["outlined","rounded","sharp"]}' \
  ']}' > "$TEST_CACHE/symbols-index.json"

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
echo "$SCAN_OUT" | grep -q "ArrowBack"

echo "==> iconwire search serach --json"
SEARCH_OUT="$("$CLI" search serach --json 2>/dev/null)"
echo "$SEARCH_OUT" | grep -q '"name": "search"'

echo "==> iconwire search tras --json (local alias + prefix)"
ALIAS_SEARCH_OUT="$("$CLI" search tras --json 2>/dev/null)"
echo "$ALIAS_SEARCH_OUT" | grep -q '"name": "delete"'

echo "==> iconwire migrate --dry-run"
MIGRATE_OUT="$("$CLI" migrate --project "$FIXTURE" --dry-run 2>&1)"
echo "$MIGRATE_OUT"
echo "$MIGRATE_OUT" | grep -qi "preview complete"
echo "$MIGRATE_OUT" | grep -q "Icons.Outlined.Settings → OutlinedSettings"

echo "==> iconwire replace Favorite --dry-run --import"
REPLACE_OUT="$("$CLI" replace Favorite --project "$FIXTURE" --dry-run --import 2>&1)"
echo "$REPLACE_OUT"
echo "$REPLACE_OUT" | grep -qi "preview complete\|Code replacements"

echo "==> iconwire cleanup (dry-run)"
CLEANUP_OUT="$("$CLI" cleanup --project "$FIXTURE" 2>&1)"
echo "$CLEANUP_OUT"

echo "==> All smoke tests passed"
