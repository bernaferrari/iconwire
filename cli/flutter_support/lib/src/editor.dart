/// Planning a single editor insertion (the `editor` operation).
library;

import 'dart:io';

import 'package:analyzer/dart/analysis/analysis_context_collection.dart';
import 'package:analyzer/dart/analysis/results.dart';
import 'package:analyzer/dart/analysis/utilities.dart';
import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/element/element.dart';
import 'package:analyzer/file_system/overlay_file_system.dart';
import 'package:analyzer/file_system/physical_file_system.dart';
import 'package:path/path.dart' as p;

import 'ast.dart';
import 'model.dart';
import 'project.dart';
import 'runtime_source.dart';

extension EditorPlan on FlutterProject {
  Future<Map<String, Object?>> editorPlan() async {
    final symbol = readSymbol(request);
    final output = await iconOutput(symbol);
    if (request['describe'] == true) {
      return {'code': '${output.name}()', 'icon_file': output.path};
    }
    final source = request['source'] as String;
    final offset = request['offset'] as int;
    final selectionEnd = request['end_offset'] as int? ?? offset;
    final sourceFile = request['file'] as String? ?? 'lib/main.dart';
    final file = File(p.normalize(p.join(root, sourceFile)));
    final exists = await file.exists();
    final filename = exists
        ? await file.resolveSymbolicLinks()
        : p.join(
            await file.parent.resolveSymbolicLinks(),
            p.basename(file.path),
          );
    if (!isSource(filename)) {
      throw const FormatException(
        'Open a Dart source file outside generated folders to insert an icon.',
      );
    }
    final original = parseString(
      content: source,
      throwIfDiagnostics: false,
    ).unit;
    if (offset < 0 ||
        selectionEnd < offset ||
        selectionEnd > source.length ||
        offset < (original.directives.lastOrNull?.end ?? 0)) {
      throw const FormatException('Move the caret below the Dart directives.');
    }

    final isPart = original.directives.any((node) => node is PartOfDirective);
    final hasConfig = hasPackageConfig();
    if (isPart && (request['file'] is! String || !exists || !hasConfig)) {
      throw const FormatException(
        'Open a saved Dart part in a resolved Flutter package.',
      );
    }
    AnalysisContextCollection? collection;
    try {
      LibraryFragment? fragment;
      InstanceCreationExpression? selectedIcon;
      final insideIcon =
          enclosingIconArguments(original, offset, selectionEnd) != null;
      if (insideIcon && !hasConfig) {
        throw const FormatException(
          'Run flutter pub get so IconWire can resolve the selected Icon constructor.',
        );
      }
      if (hasConfig &&
          (isPart ||
              insideIcon ||
              original.directives.whereType<ImportDirective>().any(
                (directive) => directive.prefix == null,
              ))) {
        final provider = OverlayResourceProvider(
          PhysicalResourceProvider.INSTANCE,
        );
        provider.setOverlay(filename, content: source, modificationStamp: 1);
        collection = AnalysisContextCollection(
          includedPaths: [root],
          resourceProvider: provider,
        );
        final session = collection.contextFor(filename).currentSession;
        if (insideIcon) {
          final result = await session.getResolvedUnit(filename);
          if (result is! ResolvedUnitResult)
            throw const FormatException('Could not resolve the selected Icon.');
          fragment = result.libraryFragment;
          final call = enclosingIconArguments(
            result.unit,
            offset,
            selectionEnd,
          )?.parent;
          if (call is InstanceCreationExpression && isFlutterIcon(call))
            selectedIcon = call;
        } else {
          final result = await session.getUnitElement(filename);
          if (result is UnitElementResult) fragment = result.fragment;
        }
      }
      String? ownerPath;
      var ownerSource = source;
      var owner = original;
      if (isPart) {
        final path = fragment?.element.firstFragment.source.fullName;
        if (path == null || path == filename || !isSource(path)) {
          throw const FormatException(
            'Could not find the Dart part’s owning library.',
          );
        }
        ownerPath = path;
        ownerSource = await File(path).readAsString();
        owner = parseString(
          content: ownerSource,
          throwIfDiagnostics: false,
        ).unit;
      }
      final fragments = <LibraryFragment>[];
      for (
        var current = fragment;
        current != null;
        current = current.enclosingFragment
      ) {
        fragments.add(current);
      }
      final binding = bindIcon(
        owner,
        ownerPath ?? filename,
        symbol,
        output,
        [owner, if (isPart) original],
        const [],
        fragments,
      );
      final directive = binding.directive;
      final edit = directive == null
          ? null
          : importEdit(owner, [directive], ownerSource);
      if (ownerPath == null && edit != null && offset < edit.start) {
        throw const FormatException(
          'Move the caret below the Dart import directives.',
        );
      }
      final reference = binding.reference;
      var code = '$reference()';
      final call = selectedIcon;
      if (call != null) {
        final args = call.argumentList;
        final unsupported = [
          for (final arg in args.arguments.whereType<NamedArgument>())
            if (!supportedIconArguments.contains(arg.name.lexeme))
              arg.name.lexeme,
        ];
        if (unsupported.isNotEmpty) {
          throw FormatException(
            '${output.name} has no ${unsupported.join(', ')} argument.',
          );
        }
        final argument = args.arguments.whereType<Expression>().firstOrNull;
        if (argument != null &&
            !(offset == argument.offset && selectionEnd == argument.end) &&
            argument is! NullLiteral &&
            argument is! SimpleIdentifier &&
            argument is! PrefixedIdentifier) {
          throw const FormatException(
            'Select the entire icon argument to replace this expression.',
          );
        }
        // `Icon(null, size: 32)` becomes `DeleteIcon(size: 32)`.
        final next = argument == null
            ? null
            : args.arguments.indexOf(argument) + 1 < args.arguments.length
            ? args.arguments[args.arguments.indexOf(argument) + 1].offset
            : args.rightParenthesis.offset;
        code =
            reference +
            (argument == null || next == null
                ? source.substring(call.constructorName.type.end, call.end)
                : source.substring(
                        call.constructorName.type.end,
                        argument.offset,
                      ) +
                      source.substring(next, call.end));
      }
      return {
        'code': code,
        if (call != null) 'replace_start': call.constructorName.type.offset,
        if (call != null) 'replace_end': call.end,
        'icon_file': output.path,
        'requires_setup':
            output.contents == null || await readRuntime() != runtimeSource,
        if (edit != null) ...{
          'import_offset': edit.start,
          'import_text': edit.replacement,
          if (ownerPath != null)
            'import_file': p.relative(ownerPath, from: root),
          if (ownerPath != null) 'import_source': ownerSource,
        },
      };
    } finally {
      await collection?.dispose();
    }
  }

  ({String reference, String? directive}) bindIcon(
    CompilationUnit unit,
    String owner,
    Symbol symbol,
    IconOutput output,
    Iterable<CompilationUnit> sources,
    Iterable<String> planned,
    Iterable<LibraryFragment> fragments,
  ) {
    final name = output.name;
    final path = output.path;
    final destination = p.join(root, path);
    final ownerUri = p.toUri(owner);
    final iconUri = p.toUri(destination);
    final packageUri =
        'package:$package/${p.url.split(path).skip(1).join('/')}';
    bool importsIcon(ImportDirective directive) {
      final value = directive.uri.stringValue;
      final uri = value == null ? null : Uri.tryParse(value);
      return value == packageUri ||
          (uri != null &&
              !uri.hasScheme &&
              ownerUri.resolveUri(uri) == iconUri);
    }

    final unprefixed = fragments
        .expand((fragment) => fragment.libraryImports)
        .where((entry) => entry.prefix == null);
    bool occupied(String identifier) =>
        unprefixed.any((entry) => entry.namespace.get2(identifier) != null);
    final conflicts = fragments.isEmpty
        ? unit.directives.whereType<ImportDirective>().any(
            (entry) => entry.prefix == null && !importsIcon(entry),
          )
        : unprefixed.any((entry) {
            final library = entry.importedLibrary;
            return library == null ||
                (!p.equals(
                      library.firstFragment.source.fullName,
                      destination,
                    ) &&
                    entry.namespace.get2(name) != null);
          });
    final declarations = <String>{};
    final names = <String>{};
    for (final source in sources) {
      final bindings = SourceBindings();
      source.accept(bindings);
      declarations.addAll(bindings.declarations);
      var previous = '';
      for (var token = source.beginToken; !token.isEof; token = token.next!) {
        if (token.isIdentifier &&
            !bindings.argumentLabels.contains(token.offset) &&
            !const {'.', '?.', '..', '?..'}.contains(previous)) {
          names.add(token.lexeme);
        }
        previous = token.lexeme;
      }
    }
    for (final directive in unit.directives.whereType<ImportDirective>()) {
      if (importsIcon(directive) &&
          directive.combinators.isEmpty &&
          directive.configurations.isEmpty) {
        final prefix = directive.prefix?.name;
        if (!declarations.contains(prefix ?? name) &&
            (prefix != null || !conflicts)) {
          return (
            reference: prefix == null ? name : '$prefix.$name',
            directive: null,
          );
        }
      }
    }
    names.addAll(declarations);
    names.addAll(planned.map((reference) => reference.split('.').first));
    final relative = p.relative(destination, from: p.dirname(owner));
    final target = Uri(pathSegments: p.split(relative));
    if (!names.contains(name) && !conflicts) {
      return (reference: name, directive: "import '$target';");
    }
    final base =
        '${RegExp(r'^\d').hasMatch(symbol.name) ? 'icon_' : ''}${symbol.name}_symbol';
    var prefix = base;
    for (var suffix = 2; names.contains(prefix) || occupied(prefix); suffix++) {
      prefix = '${base}_$suffix';
    }
    return (
      reference: '$prefix.$name',
      directive: "import '$target' as $prefix;",
    );
  }

  Edit importEdit(
    CompilationUnit unit,
    List<String> statements,
    String source,
  ) {
    final directives = unit.directives;
    final imports = directives.whereType<ImportDirective>();
    final library = directives.whereType<LibraryDirective>().lastOrNull;
    final after = imports.lastOrNull ?? library;
    final newline = source.contains('\r\n') ? '\r\n' : '\n';
    final insertion = (statements..sort()).join(newline);
    var offset = after?.end ?? unit.beginToken.offset;
    if (after != null) {
      final lineEnd = source.indexOf('\n', offset);
      final end = lineEnd == -1 ? source.length : lineEnd;
      if (source.substring(offset, end).trimLeft().startsWith('//')) {
        offset = end;
        if (offset > 0 && source[offset - 1] == '\r') offset--;
      }
    }
    return (
      start: offset,
      end: offset,
      replacement: after == null
          ? '$insertion$newline$newline'
          : '$newline$insertion',
    );
  }

  Icon? makeIcon(
    String name, {
    required String style,
    required bool filled,
    bool mirrored = false,
    int size = 24,
  }) {
    final code = (request['codepoints'] as Map?)?[name];
    if (code is! String ||
        !RegExp(r'^[a-z0-9]+(?:_[a-z0-9]+)*$').hasMatch(name))
      return null;
    final value = int.tryParse(code, radix: 16);
    if (value == null ||
        value > 0x10ffff ||
        (value >= 0xd800 && value <= 0xdfff)) {
      throw FormatException('Invalid Unicode code point for $name.');
    }
    return Icon(name, value, (
      style: style,
      filled: filled,
      size: size,
    ), mirrored);
  }
}
