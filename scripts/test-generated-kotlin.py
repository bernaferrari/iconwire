#!/usr/bin/env python3
"""Compile migrated and incrementally generated Kotlin against small API fixtures.

Requires git, kotlinc, and a built CLI. This validates Kotlin syntax and reference
resolution; it does not replace an Android/Compose application build.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
CLI = ROOT / 'cli/target/debug/iconwire'


def command(args, **kwargs):
    return subprocess.run(args, check=True, text=True, capture_output=True, **kwargs)


with tempfile.TemporaryDirectory(prefix='iconwire-kotlin-') as temporary:
    root = Path(temporary)
    app = root / 'app'
    cache = root / 'cache'
    app.mkdir()
    (cache / 'fonts').mkdir(parents=True)
    (cache / 'fonts/codepoints.txt').write_text('home e88a\nsearch e8b6\n')
    (cache / 'symbols-index.json').write_text(json.dumps({
        'version': 2, 'updated_at': 'fixture', 'icons': [
            {'name': name, 'codepoint': codepoint, 'styles': ['outlined', 'rounded', 'sharp']}
            for name, codepoint in [('home', 'e88a'), ('search', 'e8b6')]
        ]}))
    (root / '.gitignore').write_text('cache/\n')
    (root / 'iconwire.toml').write_text('module = ":app"\npackage = "example"\napp_icons_path = "AppIcons.kt"\noutput_mode = "library"\n')
    (app / 'build.gradle.kts').write_text('dependencies {\n implementation("androidx.compose.material:material-icons-extended:1.0")\n}\n')
    (app / 'Screen.kt').write_text('''package example
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.ui.graphics.vector.ImageVector
fun Icon(imageVector: ImageVector, contentDescription: String?) = Unit
fun screen() { Icon(Icons.Filled.Home, contentDescription = null) }
''')
    command(['git', 'init', '-q', str(root)])

    def commit():
        command(['git', '-C', str(root), 'add', '.'])
        command(['git', '-C', str(root), '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', 'commit', '-qm', 'fixture'])

    def cli(*args):
        return command([str(CLI), *args, '--project', str(root)], env=dict(os.environ, ICONWIRE_CACHE_DIR=str(cache)))

    commit()
    json.loads(cli('agent').stdout)
    json.loads(cli('scan', '--json').stdout)
    cli('migrate', '--dry-run')
    cli('migrate', '--auto-yes')
    commit()
    cli('import', 'search', '--style', 'rounded', '--dry-run')
    cli('import', 'search', '--style', 'rounded', '--auto-yes')
    selective = app / 'Selective.kt'
    selective.write_text("""package example
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.HomeWork
val selected = Icons.Filled.Home
val skipped = Icons.Filled.HomeWork
""")
    commit()
    cli('replace', 'Home', '--import', '--dry-run')
    cli('replace', 'Home', '--import', '--auto-yes')
    assert 'val skipped = Icons.Filled.HomeWork' in selective.read_text()
    assert [u['compose_name'] for u in json.loads(cli('scan', '--json').stdout)['usages']] == ['HomeWork']
    # Minimal APIs matching the generated code's types and extension properties.
    fixtures = {
        'LegacyIcons.kt': 'package androidx.compose.material.icons\nobject Icons { object Filled }\n',
        'LegacyHomeWork.kt': 'package androidx.compose.material.icons.filled\nimport androidx.compose.material.icons.Icons\nimport androidx.compose.ui.graphics.vector.ImageVector\nval Icons.Filled.HomeWork: ImageVector get() = ImageVector()\n',
        'ImageVector.kt': 'package androidx.compose.ui.graphics.vector\nclass ImageVector\n',
        'MaterialSymbols.kt': 'package com.composables.icons.materialsymbols\nobject MaterialSymbols { object OutlinedFilled; object Rounded }\n',
        'Home.kt': 'package com.composables.icons.materialsymbols.outlinedfilled\nimport com.composables.icons.materialsymbols.MaterialSymbols\nimport androidx.compose.ui.graphics.vector.ImageVector\nval MaterialSymbols.OutlinedFilled.Home: ImageVector get() = ImageVector()\n',
        'Search.kt': 'package com.composables.icons.materialsymbols.rounded\nimport com.composables.icons.materialsymbols.MaterialSymbols\nimport androidx.compose.ui.graphics.vector.ImageVector\nval MaterialSymbols.Rounded.Search: ImageVector get() = ImageVector()\n',
    }
    for name, text in fixtures.items():
        (app / name).write_text(text)
    try:
        command(['kotlinc', *map(str, app.glob('*.kt')), '-d', str(root / 'compiled.jar')])
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.stderr) from error
    print('Generated Kotlin compiles after migration, incremental import and selective replacement.')
