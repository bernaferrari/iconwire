#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
export ICONWIRE_CACHE_DIR="${ICONWIRE_CACHE_DIR:-$scratch/cache}"
export CI=true
cargo build --quiet --manifest-path "$root/cli/Cargo.toml"
iconwire="$root/cli/target/debug/iconwire"

flutter create --empty --project-name iconwire_consumer --platforms web "$scratch/app"
cd "$scratch/app"
material_import="package:flutter/material.dart"
if flutter --version --machine | python3 -c 'import json,re,sys; version=json.load(sys.stdin)["frameworkVersion"]; sys.exit(tuple(map(int,re.match(r"(\d+)\.(\d+)",version).groups())) < (3,47))'; then
    flutter pub add material_ui
    material_import="package:material_ui/material_ui.dart"
fi
cat > lib/main.dart <<DART
// ignore_for_file: deprecated_member_use

import '$material_import';

part 'screen_icons.dart';

void main() => runApp(const MaterialApp(home: Scaffold(
  body: Row(children: [Icon(Icons.home), Icon(Icons.favorite_outline), Icon(back)]),
)));
DART
cat > lib/screen_icons.dart <<'DART'
part of 'main.dart';

const back = Icons.arrow_back_rounded;
DART
cat > lib/alias.dart <<'DART'
// ignore_for_file: deprecated_member_use

import 'package:flutter/material.dart' as material;

const search = material.Icons.search_outlined;
DART
cat > lib/local.dart <<'DART'
class Icons {
  static const home = 'a local value';
}

const local = Icons.home;
const example = 'Icons.home';
DART

plugin_path="$("$iconwire" flutter lint-path)"
python3 - "$plugin_path" <<'PY'
from pathlib import Path
import json
import sys
Path("analysis_options.yaml").write_text(
    'plugins:\n  iconwire_flutter:\n    path: '
    + json.dumps(sys.argv[1]) + '\n    diagnostics:\n      prefer_material_symbols: true\n'
)
PY

git init --quiet
git config user.name IconWire
git config user.email tests@iconwire.dev
git add .
git commit --quiet -m "Clean Flutter consumer"

"$iconwire" agent --project . | python3 -c 'import json,sys; report=json.load(sys.stdin); assert report["project"]["kind"] == "flutter"; assert report["commands"]["scan"]["argv"][1] == "scan"'
"$iconwire" scan --json | python3 -c 'import json,sys; refs=json.load(sys.stdin)["usages"]; assert sorted(x["name"] for x in refs) == ["arrow_back_rounded", "favorite_outline", "home", "search_outlined"], refs; assert any(x["mirrored"] for x in refs if x["name"]=="arrow_back_rounded"), refs'
diff <("$iconwire" flutter info --json) <("$iconwire" config)
analyze=(dart analyze --fatal-infos)
if dart analyze --help | grep -q -- '--trust-plugins'; then
    analyze+=(--trust-plugins)
fi
lint_status=0
"${analyze[@]}" > "$scratch/lints.log" 2>&1 || lint_status=$?
cat "$scratch/lints.log"
test "$lint_status" -eq 1
test "$(grep -c 'prefer_material_symbols' "$scratch/lints.log")" -eq 4
"$iconwire" migrate --dry-run --map favorite_outline=favorite
test -z "$(git status --porcelain)"
"$iconwire" migrate --auto-yes --map favorite_outline=favorite
"$iconwire" flutter scan --json | python3 -c 'import json,sys; assert not json.load(sys.stdin)["usages"]'
git diff --quiet HEAD -- pubspec.yaml
test ! -e assets
grep -q 'matchTextDirection: true' lib/iconwire/rounded_filled_rtl/arrow_back.dart
grep -q "class ArrowBackIcon extends SymbolIcon {" lib/iconwire/rounded_filled_rtl/arrow_back.dart
grep -q "static const data = SymbolIconData(" lib/iconwire/rounded_filled_rtl/arrow_back.dart
grep -q 'children: \[HomeIcon(), FavoriteIcon(), SymbolIcon(back)\]' lib/main.dart
grep -q 'const back = ArrowBackIcon.data;' lib/screen_icons.dart
grep -q 'const search = SearchIcon.data;' lib/alias.dart
grep -q "import 'iconwire/filled/home.dart';" lib/main.dart
grep -q "import 'iconwire/symbol_icon.dart';" lib/main.dart
grep -q "import 'iconwire/search.dart';" lib/alias.dart
test "$(grep -c 'import ' lib/alias.dart)" -eq 1
grep -q "const local = Icons.home;" lib/local.dart
dart format --output=none --set-exit-if-changed lib/iconwire

git add .
git commit --quiet -m "Migrated icons"
"$iconwire" import delete --style sharp --size 32 --dry-run --json | python3 -c 'import json,sys; plan=json.load(sys.stdin); assert plan["members"] == ["DeleteIcon"]; assert "fonts" not in plan; assert [c["path"] for c in plan["changes"]] == ["lib/iconwire/sharp_32dp/delete.dart"], plan'
test -z "$(git status --porcelain)"
"$iconwire" import delete --style sharp --size 32 --auto-yes
git diff --quiet HEAD -- pubspec.yaml
grep -q 'class FavoriteIcon extends SymbolIcon' lib/iconwire/favorite.dart
grep -Eq "^    'M [0-9. MLQCZ-]+Z',$" lib/iconwire/sharp_32dp/delete.dart
mkdir -p lib/screens
python3 - "$iconwire" <<'PY'
import json
from pathlib import Path
import subprocess
import sys

def editor(source, file='lib/screens/details.dart', offset=None, name='delete', style='sharp', size=32):
    return subprocess.run(
        [sys.argv[1], 'flutter', 'editor', '--project', '.', '--json'],
        input=json.dumps(dict(source=source, offset=source.index('null') if offset is None else offset,
                              name=name, style=style, filled=False, size=size, file=file)),
        text=True, capture_output=True,
    )

source = 'const value = null;\n'
plan = json.loads(editor(source).stdout)
assert plan['code'] == 'DeleteIcon()' and plan['requires_setup'] is False, plan
assert plan['import_text'].strip() == "import '../iconwire/sharp_32dp/delete.dart';", plan

nested = "import 'package:flutter/widgets.dart';\nconst Widget value = Icon(null, size: 32);\n"
plan = json.loads(editor(nested).stdout)
updated = nested[:plan['replace_start']] + plan['code'] + nested[plan['replace_end']:]
updated = updated[:plan['import_offset']] + plan['import_text'] + updated[plan['import_offset']:]
assert 'const Widget value = DeleteIcon(size: 32);' in updated, updated
Path('lib/screens/nested.dart').write_text(updated)

shadowed = "import '../iconwire/sharp_32dp/delete.dart';\nObject? f(Object DeleteIcon) => null;\n"
plan = json.loads(editor(shadowed).stdout)
assert plan['code'] == 'delete_symbol.DeleteIcon()' and 'as delete_symbol;' in plan['import_text'], plan

runtime_shadowed = 'class SymbolIcon {}\nconst value = null;\n'
plan = json.loads(editor(runtime_shadowed).stdout)
assert plan['code'] == 'DeleteIcon()', plan

dropped = "import 'package:flutter/widgets.dart';\nconst Widget value = Icon(null, size: 32, weight: 300);\n"
assert 'DeleteIcon has no weight argument.' in editor(dropped).stderr

definitions = Path('lib/screens/definitions.dart')
definitions.write_text('const DeleteIcon = 1;\nconst marker = 2;\n')
Path('lib/screens/exports.dart').write_text("export 'definitions.dart';\n")
collision = "import 'exports.dart';\nconst value = null;\nconst unrelated = marker;\n"
plan = json.loads(editor(collision).stdout)
assert plan['code'] == 'delete_symbol.DeleteIcon()' and 'as delete_symbol;' in plan['import_text'], plan
offset = plan['import_offset']
Path('lib/screens/details.dart').write_text(
    collision[:offset] + plan['import_text'] + collision[offset:].replace('null', plan['code'])
)

filtered = collision.replace("'exports.dart';", "'exports.dart' show marker;")
plan = json.loads(editor(filtered).stdout)
assert plan['code'] == 'DeleteIcon()', plan

generated = Path('lib/iconwire/sharp_32dp/delete.dart')
contents = generated.read_text()
assert 'outside generated folders' in editor(contents, str(generated), len(contents)).stderr

runtime = Path('lib/iconwire/symbol_icon.dart')
missing = runtime.with_suffix('.saved')
runtime.rename(missing)
try:
    plan = json.loads(editor(source).stdout)
    assert plan['requires_setup'] is True, plan
finally:
    missing.rename(runtime)

config = Path('iconwire.toml')
for layout, expected in {
    'style_directories': 'lib/iconwire/outlined/home.dart',
    'flat_prefix': 'lib/iconwire/outlined_home.dart',
}.items():
    config.write_text(f'[flutter]\nfile_layout = "{layout}"\n')
    plan = json.loads(editor(source, name='home', style='outlined', size=24).stdout)
    assert plan['code'] == 'HomeIcon()' and plan['icon_file'] == expected, plan
    assert plan['import_text'].strip() == f"import '../{expected.removeprefix('lib/')}';", plan
    preview = subprocess.check_output(
        [sys.argv[1], 'flutter', 'import', 'home', '--dry-run', '--json'],
        text=True,
    )
    paths = [change['path'] for change in json.loads(preview)['changes']]
    assert expected in paths, paths
config.unlink()

config.write_text('[flutter]\nfile_layout = "flat_prefix"\nfile_case = "pascal_case"\n')
plan = json.loads(editor(source, name='arrow_back', style='outlined', size=24).stdout)
assert plan['code'] == 'ArrowBackIcon()' and plan['icon_file'] == 'lib/iconwire/OutlinedArrowBack.dart', plan
config.write_text('[flutter]\nfile_case = "pascal_case"\n')
plan = json.loads(editor(source).stdout)
assert plan['code'] == 'DeleteIcon()' and plan['icon_file'] == 'lib/iconwire/sharp_32dp/delete.dart', plan
plan = json.loads(editor(source, name='image', style='outlined', size=24).stdout)
assert plan['code'] == 'ImageSymbolIcon()', plan
config.unlink()
PY
flutter analyze

git add .
git commit --quiet -m "Inserted icons"
cat > lib/typed.dart <<DART
// ignore_for_file: deprecated_member_use

import '$material_import';

const IconData typed = Icons.add;
const Widget heavy = Icon(Icons.star, weight: 300);
DART
git add lib/typed.dart
git commit --quiet -m "Typed IconData"
"$iconwire" flutter migrate --dry-run --only star --json | python3 -c 'import json,sys; refs=json.load(sys.stdin)["usages"]; assert [x.get("skipped") for x in refs if x["name"]=="star"] == ["The generated icon widget has no weight argument."], refs'
if "$iconwire" flutter migrate --dry-run --only add > "$scratch/typed.log" 2>&1; then
    cat "$scratch/typed.log"
    exit 1
fi
grep -q 'lib/typed.dart:5: ' "$scratch/typed.log"
git rm --quiet lib/typed.dart
git commit --quiet -m "Remove typed IconData"
flutter build web --release

mkdir -p test
cat > test/symbol_icon_test.dart <<'DART'
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:iconwire_consumer/iconwire/filled/home.dart';

void main() {
  testWidgets('centers the icon and respects accessibility scaling', (tester) async {
    for (final scaling in [false, true]) {
      await tester.pumpWidget(
        MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(1.5)),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Center(
              child: SizedBox(
                width: 120,
                height: 48,
                child: IconTheme(
                  data: IconThemeData(applyTextScaling: scaling),
                  child: const HomeIcon(size: 24),
                ),
              ),
            ),
          ),
        ),
      );
      final widget = find.byType(HomeIcon);
      final paint = find.descendant(of: widget, matching: find.byType(CustomPaint));
      expect(tester.getSize(paint), Size.square(scaling ? 36 : 24));
      expect(tester.getCenter(paint), tester.getCenter(widget));
    }
  });
}
DART
flutter test --no-pub test/symbol_icon_test.dart
