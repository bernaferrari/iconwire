/// Re-analyzing projected sources so a migration never introduces errors.
library;

import 'dart:io';

import 'package:analyzer/dart/analysis/analysis_context_collection.dart';
import 'package:analyzer/dart/analysis/results.dart';
import 'package:analyzer/dart/analysis/utilities.dart';
import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/element/element.dart';
import 'package:analyzer/diagnostic/diagnostic.dart';
import 'package:analyzer/file_system/overlay_file_system.dart';
import 'package:analyzer/file_system/physical_file_system.dart';
import 'package:path/path.dart' as p;

import 'ast.dart';
import 'editor.dart';
import 'model.dart';
import 'project.dart';

extension Verification on FlutterProject {
  AnalysisContextCollection overlay(
    Map<String, String> projected,
    Map<String, String> generated,
  ) {
    final provider = OverlayResourceProvider(PhysicalResourceProvider.INSTANCE);
    for (final MapEntry(key: file, value: content) in projected.entries) {
      provider.setOverlay(file, content: content, modificationStamp: 1);
    }
    for (final MapEntry(key: file, value: content) in generated.entries) {
      provider.setOverlay(file, content: content, modificationStamp: 1);
    }
    return AnalysisContextCollection(
      includedPaths: [root],
      resourceProvider: provider,
    );
  }

  Future<ResolvedUnitResult> resolveOverlay(
    AnalysisContextCollection collection,
    String file,
  ) async {
    final result = await collection
        .contextFor(file)
        .currentSession
        .getResolvedUnit(file);
    if (result is! ResolvedUnitResult) {
      throw FormatException(
        'Could not verify the migrated icons in ${p.relative(file, from: root)}.',
      );
    }
    return result;
  }

  /// Icons kept in variables become `HomeIcon.data`, which Flutter's Icon
  /// cannot paint, so every `Icon(x)` that now receives one becomes
  /// `SymbolIcon(x)`.
  Future<void> useSymbolIconWidgets(
    Map<String, String> projected,
    Map<String, String> generated,
  ) async {
    final runtime = p.join(root, runtimeFile);
    final collection = overlay(projected, generated);
    final imports = <String, Set<String>>{};
    try {
      for (final file in units.keys) {
        final next = await resolveOverlay(collection, file);
        final finder = SymbolIconCalls(runtime);
        next.unit.accept(finder);
        if (finder.calls.isEmpty) continue;
        final widget = widgetReference(next, runtime);
        final owner = next.libraryElement.firstFragment.source.fullName;
        if (widget.directive case final directive?) {
          (imports[owner] ??= {}).add(directive);
        }
        var content = next.content;
        for (final call in finder.calls.reversed) {
          final type = call.constructorName.type;
          content = content.replaceRange(
            type.offset,
            type.end,
            widget.reference,
          );
        }
        projected[file] = content;
      }
    } finally {
      await collection.dispose();
    }
    for (final MapEntry(key: owner, value: directives) in imports.entries) {
      final source = projected[owner] ?? await File(owner).readAsString();
      final edit = importEdit(
        parseString(content: source, throwIfDiagnostics: false).unit,
        directives.toList(),
        source,
      );
      projected[owner] = source.replaceRange(
        edit.start,
        edit.end,
        edit.replacement,
      );
    }
  }

  /// Finds how a library can name SymbolIcon, importing the runtime if needed.
  ({String reference, String? directive}) widgetReference(
    ResolvedUnitResult unit,
    String runtime,
  ) {
    bool fromRuntime(Element? element) =>
        element?.library?.firstFragment.source.fullName == runtime;
    final imports = <LibraryImport>[
      for (
        LibraryFragment? fragment = unit.libraryFragment;
        fragment != null;
        fragment = fragment.enclosingFragment
      )
        ...fragment.libraryImports,
    ];
    for (final entry in imports) {
      if (fromRuntime(entry.namespace.get2(widgetClass))) {
        final prefix = entry.prefix?.name;
        return (
          reference: prefix == null ? widgetClass : '$prefix.$widgetClass',
          directive: null,
        );
      }
    }
    final owner = unit.libraryElement.firstFragment.source.fullName;
    final target = Uri(
      pathSegments: p.split(p.relative(runtime, from: p.dirname(owner))),
    );
    final taken =
        unit.libraryElement.exportNamespace.get2(widgetClass) != null ||
        imports.any(
          (entry) =>
              entry.prefix == null && entry.namespace.get2(widgetClass) != null,
        );
    if (!taken) {
      return (reference: widgetClass, directive: "import '$target';");
    }
    final prefixes = imports.map((entry) => entry.prefix?.name).toSet();
    var prefix = 'iconwire';
    for (var suffix = 2; prefixes.contains(prefix); suffix++) {
      prefix = 'iconwire_$suffix';
    }
    return (
      reference: '$prefix.$widgetClass',
      directive: "import '$target' as $prefix;",
    );
  }

  Future<void> removeNewUnusedImports(
    Map<String, String> projected,
    Map<String, String> generated,
  ) async {
    final collection = overlay(projected, generated);
    final broken = <String>[];
    try {
      for (final entry in [...units.entries, ...generatedConsumers.entries]) {
        final file = entry.key;
        final original = entry.value;
        final next = await resolveOverlay(collection, file);
        final before = <String, int>{};
        for (final error in errors(original)) {
          before.update(error.key, (count) => count + 1, ifAbsent: () => 1);
        }
        for (final error in errors(next)) {
          final remaining = before[error.key] ?? 0;
          before[error.key] = remaining - 1;
          if (remaining <= 0) {
            // Only directive edits add lines, so map back to the user's file.
            final directives = next.unit.directives.lastOrNull?.end ?? 0;
            final added = error.value.offset > directives
                ? next.lineInfo.lineCount - original.lineInfo.lineCount
                : 0;
            final line =
                next.lineInfo.getLocation(error.value.offset).lineNumber -
                added;
            broken.add(
              '${p.relative(file, from: root)}:$line: ${error.value.message}',
            );
          }
        }
        if (!projected.containsKey(file)) continue;
        final alreadyUnused = unusedImports(
          original,
        ).map((directive) => directive.toSource()).toSet();
        var content = projected[file]!;
        for (final directive in unusedImports(next).toList().reversed) {
          if (!alreadyUnused.contains(directive.toSource())) {
            final lineEnd = content.indexOf('\n', directive.end);
            final lineStart = directive.offset == 0
                ? 0
                : content.lastIndexOf('\n', directive.offset - 1) + 1;
            final trailing = lineEnd == -1 ? content.length : lineEnd;
            final alone =
                content.substring(lineStart, directive.offset).trim().isEmpty &&
                content.substring(directive.end, trailing).trim().isEmpty;
            content = content.replaceRange(
              alone ? lineStart : directive.offset,
              alone && lineEnd >= 0 ? lineEnd + 1 : directive.end,
              '',
            );
          }
        }
        projected[file] = content;
      }
    } finally {
      await collection.dispose();
    }
    if (broken.isNotEmpty) {
      throw FormatException(
        'Migrating would break code that uses these icons as IconData '
        'outside Icon(...):\n${broken.take(20).join('\n')}\n'
        'Change those usages by hand, or limit the migration with --only.',
      );
    }
  }

  Iterable<MapEntry<String, Diagnostic>> errors(
    ResolvedUnitResult result,
  ) => result.diagnostics
      .where((diagnostic) => diagnostic.severity == Severity.error)
      .map(
        (diagnostic) => MapEntry(
          '${diagnostic.diagnosticCode.lowerCaseName} ${diagnostic.message}',
          diagnostic,
        ),
      );

  Iterable<ImportDirective> unusedImports(ResolvedUnitResult result) {
    final offsets = result.diagnostics
        .where(
          (diagnostic) =>
              diagnostic.diagnosticCode.lowerCaseName == 'unused_import',
        )
        .map((diagnostic) => diagnostic.offset)
        .toSet();
    return result.unit.directives.whereType<ImportDirective>().where(
      (directive) => offsets.any(
        (offset) => offset >= directive.offset && offset < directive.end,
      ),
    );
  }
}
