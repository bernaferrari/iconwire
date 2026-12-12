#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
cargo build --locked --quiet --manifest-path "$root/cli/Cargo.toml"
(cd "$root/vscode" && npm run compile)
cp -R "$root/fixtures/sample-compose-app" "$scratch/project"
mkdir -p "$scratch/project/.vscode"
python3 - "$root/cli/target/debug/iconwire" "$scratch/project/.vscode/settings.json" <<'PY'
import json,sys
with open(sys.argv[2], 'w') as out:
    json.dump({'iconwire.cliPath':sys.argv[1]}, out)
PY
export ICONWIRE_OFFLINE=1 ICONWIRE_CACHE_DIR="$scratch/cache"
if [[ -z "${CODE_BIN:-}" && -x "/Applications/Visual Studio Code.app/Contents/MacOS/Code" ]]; then
    CODE_BIN="/Applications/Visual Studio Code.app/Contents/MacOS/Code"
fi
"${CODE_BIN:-code}" --user-data-dir="$scratch/user" --extensions-dir="$scratch/extensions" \
    --disable-extensions --disable-workspace-trust --skip-welcome --skip-release-notes \
    --extensionDevelopmentPath="$root/vscode" --extensionTestsPath="$root/scripts/vscode-host-test.cjs" "$scratch/project" &
host=$!
# The command-line wrapper may return before the test runs. Some desktop
# builds also linger after the extension host exits. Require the test marker.
for ((i=0; i<120; i++)); do
    if [[ -f "$scratch/project/.tested" ]]; then
        echo "VS Code scan and incomplete-scan diagnostics passed"
        break
    fi
    sleep 1
done
if kill -0 "$host" 2>/dev/null; then
    kill "$host" 2>/dev/null || true
    for ((i=0; i<5; i++)); do
        kill -0 "$host" 2>/dev/null || break
        sleep 1
    done
    kill -KILL "$host" 2>/dev/null || true
fi
wait "$host" || true
test -f "$scratch/project/.tested"
