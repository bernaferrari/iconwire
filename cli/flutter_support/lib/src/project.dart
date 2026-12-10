/// The Flutter project being scanned, migrated, or edited, and its entry point.
library;

import 'dart:io';

import 'package:analyzer/dart/analysis/analysis_context_collection.dart';
import 'package:analyzer/dart/analysis/results.dart';
import 'package:path/path.dart' as p;
import 'package:yaml/yaml.dart';

import 'ast.dart';
import 'editor.dart';
import 'files.dart';
import 'generated_icons.dart';
import 'migration.dart';
import 'model.dart';
import 'runtime_source.dart';
import 'verification.dart';

class FlutterProject {
  final String root;
  final String package;
  final Map<String, Object?> request;
  final FileLayout fileLayout;
  final NameCase fileCase;
  final Map<String, Icon> icons = {};
  final Map<String, ResolvedUnitResult> units = {};
  final Map<String, ResolvedUnitResult> generatedConsumers = {};
  final Map<String, List<Edit>> edits = {};
  final outputs = <Symbol, Future<IconOutput>>{};
  final directoryEntries = <String, Future<Map<String, String>>>{};

  FlutterProject(this.root, this.package, this.request, this.fileLayout)
    : fileCase = NameCase.fromRequest(request['file_case'], NameCase.snakeCase);

  static Future<FlutterProject> open(Map<String, Object?> request) async {
    final root = await Directory(
      request['project'] as String,
    ).resolveSymbolicLinks();
    final pubspec = await File(p.join(root, 'pubspec.yaml')).readAsString();
    final yaml = loadYaml(pubspec);
    if (yaml is! YamlMap ||
        yaml['name'] is! String ||
        yaml['dependencies'] is! YamlMap ||
        yaml['dependencies']['flutter'] is! YamlMap ||
        yaml['dependencies']['flutter']['sdk'] != 'flutter') {
      throw const FormatException(
        'Expected a Flutter package with a Flutter SDK dependency in pubspec.yaml.',
      );
    }
    final layout = switch (request['file_layout']) {
      'style_directories' => FileLayout.styleDirectories,
      'flat_prefix' => FileLayout.flatPrefix,
      _ => FileLayout.compact,
    };
    return FlutterProject(root, yaml['name'] as String, request, layout);
  }

  Future<Map<String, Object?>> run() async {
    final operation = request['action'];
    if (operation == 'editor') return editorPlan();
    if (operation == 'info') {
      final directory = Directory(p.join(root, iconDirectory));
      final files = await directory.exists()
          ? await directory
                .list(recursive: true, followLinks: false)
                .where((entry) => entry is File && entry.path.endsWith('.dart'))
                .map((file) => p.relative(file.path, from: root))
                .toList()
          : <String>[];
      return {
        'package': package,
        'icons_directory': iconDirectory,
        'file_layout': request['file_layout'] ?? 'compact',
        'file_case': request['file_case'] ?? 'snake_case',
        'files': files..sort(),
      };
    }

    final scan = operation == 'scan' || operation == 'migrate';
    final usages = <Map<String, Object?>>[];

    if (scan) {
      if (!hasPackageConfig()) {
        throw const FormatException(
          'Run flutter pub get in this project before scanning.',
        );
      }
      final collection = AnalysisContextCollection(includedPaths: [root]);
      try {
        for (final context in collection.contexts) {
          final files =
              context.contextRoot
                  .analyzedFiles()
                  .where(
                    (file) => isSource(
                      file,
                      includeGenerated: operation == 'migrate',
                    ),
                  )
                  .toList()
                ..sort();
          for (final file in files) {
            final unit = await context.currentSession.getResolvedUnit(file);
            if (unit is! ResolvedUnitResult) {
              throw FormatException(
                'Could not resolve ${p.relative(file, from: root)}.',
              );
            }
            if (isGeneratedConsumer(file)) {
              generatedConsumers[file] = unit;
            } else {
              units[file] = unit;
            }
          }
        }
        for (final unit in units.values) {
          final visitor = IconVisitor();
          unit.unit.accept(visitor);
          final library = unit.libraryElement.firstFragment.source.fullName;
          for (final reference in visitor.references) {
            final source = reference.symbol == null ? 'icons' : 'symbols';
            if (request['source'] != null && request['source'] != source) {
              continue;
            }
            usages.add(await record(unit, library, reference));
          }
        }
      } finally {
        await collection.dispose();
      }
    } else {
      final names = (request['names'] as List).cast<String>();
      for (final name in names) {
        final icon = makeIcon(
          name,
          style: request['style'] as String,
          filled: request['filled'] as bool,
          size: request['size'] as int,
        );
        if (icon == null) {
          throw FormatException(
            'Unknown Material Symbol "$name". Use iconwire search to find an exact name.',
          );
        }
        addIcon(icon);
      }
    }

    final result = <String, Object?>{
      'project': root,
      'package': package,
      'icons_directory': iconDirectory,
      'usages': usages,
    };
    if (operation == 'scan') return result;
    final changes = <Map<String, Object?>>[];
    final generated = <String, String>{};
    final members = <String>[];
    if (icons.isNotEmpty) {
      final runtime = await readRuntime();
      addChange(changes, runtimeFile, runtime, runtimeSource);
      generated[p.join(root, runtimeFile)] = runtimeSource;
      for (final icon in icons.values) {
        final output = await iconOutput(icon.symbol);
        members.add(output.name);
        // Existing files were verified by readGeneratedIcon and stay as they are.
        final contents =
            output.contents ??
            generateIcon(icon, output.name, pathPlaceholder, output.path);
        addChange(
          changes,
          output.path,
          output.contents,
          contents,
          glyph: {
            'style': icon.font.style,
            'filled': icon.font.filled,
            'size': icon.font.size,
            'codepoint': icon.codepoint,
          },
        );
        generated[p.join(root, output.path)] = contents;
      }
    }
    for (final MapEntry(key: owner, value: imports) in pendingImports.entries) {
      final library = units[owner]!;
      (edits[owner] ??= []).add(
        importEdit(library.unit, imports, library.content),
      );
    }
    final projectedSources = <String, String>{};
    for (final MapEntry(key: file, value: replacements) in edits.entries) {
      final ordered = replacements..sort((a, b) => b.start.compareTo(a.start));
      var after = units[file]!.content;
      for (final edit in ordered) {
        after = after.replaceRange(edit.start, edit.end, edit.replacement);
      }
      projectedSources[file] = after;
    }
    if (bindings.isNotEmpty) {
      await useSymbolIconWidgets(projectedSources, generated);
      await removeNewUnusedImports(projectedSources, generated);
    }
    for (final MapEntry(key: file, value: after) in projectedSources.entries) {
      addChange(
        changes,
        p.relative(file, from: root),
        units[file]!.content,
        after,
      );
    }
    result['changes'] = changes;
    result['members'] = members..sort();
    return result;
  }

  /// Returns the shared runtime, or throws if a user file took its place.
  Future<String?> readRuntime() async {
    final contents = await readOptional(p.join(root, runtimeFile));
    if (contents != null && !contents.startsWith(header)) {
      throw const FormatException(
        '$runtimeFile already exists and was not generated by IconWire.',
      );
    }
    return contents;
  }

  bool hasPackageConfig() {
    var directory = root;
    for (;;) {
      if (File(
        p.join(directory, '.dart_tool', 'package_config.json'),
      ).existsSync())
        return true;
      final parent = p.dirname(directory);
      if (parent == directory) return false;
      directory = parent;
    }
  }

  bool isGeneratedConsumer(String file) =>
      RegExp(r'\.(g|freezed|mocks|gr)\.dart$').hasMatch(file);

  bool isSource(String file, {bool includeGenerated = false}) {
    if (!p.isWithin(root, file) || p.extension(file) != '.dart') return false;
    final relative = p.relative(file, from: root);
    final components = p.split(relative);
    if (components.any((part) => part.startsWith('.') || part == 'build') ||
        p.isWithin(p.join(root, iconDirectory), file) ||
        (!includeGenerated && isGeneratedConsumer(relative)))
      return false;
    for (var dir = p.dirname(file); dir != root; dir = p.dirname(dir)) {
      if (File(p.join(dir, 'pubspec.yaml')).existsSync()) return false;
    }
    return true;
  }

  final bindings = <String, Map<Symbol, String>>{};
  final pendingImports = <String, List<String>>{};

  String iconFile(Symbol symbol) {
    final style = symbol.font.style;
    final modifiers = [
      if (symbol.font.filled) 'filled',
      if (symbol.font.size != 24) '${symbol.font.size}dp',
      if (symbol.mirrored) 'rtl',
    ];
    final variant = [style, ...modifiers].join('_');
    final filename = '${fileCase.format(symbol.name)}.dart';
    return switch (fileLayout) {
      FileLayout.compact => p.url.join(
        iconDirectory,
        [if (style != 'outlined') style, ...modifiers].join('_'),
        filename,
      ),
      FileLayout.styleDirectories => p.url.join(
        iconDirectory,
        variant,
        filename,
      ),
      // Symbol names use single underscores. The extra separator keeps variants distinct.
      FileLayout.flatPrefix => p.url.join(
        iconDirectory,
        modifiers.isEmpty
            ? '${fileCase.format('${style}_${symbol.name}')}.dart'
            : '${fileCase.format(variant)}__$filename',
      ),
    };
  }

  void addIcon(Icon icon) {
    final path = iconFile(icon.symbol);
    final key = path.toLowerCase();
    final previous = icons[key];
    if (previous != null && previous.symbol != icon.symbol) {
      throw FormatException(
        '${previous.name} and ${icon.name} both map to $path. Choose a different file_case.',
      );
    }
    icons[key] = icon;
  }

  Future<IconOutput> iconOutput(
    Symbol symbol,
  ) => outputs.putIfAbsent(symbol, () async {
    final requested = iconFile(symbol);
    final directory = p.url.dirname(requested);
    final files = await directoryEntries.putIfAbsent(directory, () async {
      final folder = Directory(p.join(root, directory));
      final entries = <String, String>{};
      if (await folder.exists()) {
        await for (final entry in folder.list(followLinks: false)) {
          final name = p.basename(entry.path);
          final key = name.toLowerCase();
          if (entries.containsKey(key)) {
            // Exact matches are still usable in projects on case-sensitive file systems.
            entries[key] = '';
          } else {
            entries[key] = name;
          }
        }
      }
      return entries;
    });
    final basename = p.url.basename(requested);
    final actual = files[basename.toLowerCase()];
    final path = actual == null || actual.isEmpty
        ? requested
        : p.url.join(directory, actual);
    final contents = await readOptional(p.join(root, path));
    if (actual == '' && contents == null) {
      throw FormatException(
        'Multiple files differ only by case at $path. Choose a different file_case.',
      );
    }
    final name = contents == null
        ? className(symbol.name)
        : readGeneratedIcon(contents, symbol, path);
    return (path: path, name: name, contents: contents);
  });
}
