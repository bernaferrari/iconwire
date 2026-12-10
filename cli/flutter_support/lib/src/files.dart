/// Reading project files and recording planned file changes.
library;

import 'dart:io';

Future<String?> readOptional(String path) async {
  final file = File(path);
  return await file.exists() ? file.readAsString() : null;
}

void addChange(
  List<Map<String, Object?>> changes,
  String path,
  String? before,
  String after, {
  Map<String, Object?>? glyph,
}) {
  if (before != after) {
    changes.add({
      'path': path,
      'before': before,
      'after': after,
      if (glyph != null) 'glyph': glyph,
    });
  }
}
