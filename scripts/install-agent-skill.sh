#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
SOURCE_DIR="$(cd "$SCRIPT_DIR/../skills/iconwire" && pwd)"
TARGET_ROOT="${1:-${CODEX_HOME:-$HOME/.codex}/skills}"
TARGET_DIR="$TARGET_ROOT/iconwire"

mkdir -p "$TARGET_ROOT"
if [[ -e "$TARGET_DIR" ]]; then
  BACKUP_DIR="$TARGET_DIR.backup.$(date +%Y%m%d%H%M%S)"
  mv "$TARGET_DIR" "$BACKUP_DIR"
  printf 'Existing skill moved to %s\n' "$BACKUP_DIR"
fi

cp -R "$SOURCE_DIR" "$TARGET_DIR"
printf 'Installed IconWire skill at %s\n' "$TARGET_DIR"
