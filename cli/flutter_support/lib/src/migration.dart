/// Recording icon references and choosing their replacements.
library;

import 'package:analyzer/dart/analysis/results.dart';
import 'package:path/path.dart' as p;

import 'ast.dart';
import 'editor.dart';
import 'model.dart';
import 'project.dart';

extension Migration on FlutterProject {
  Future<Map<String, Object?>> record(
    ResolvedUnitResult unit,
    String owner,
    Reference reference,
  ) async {
    final location = unit.lineInfo.getLocation(reference.expression.offset);
    final end = unit.lineInfo.getLocation(reference.expression.end);
    final name = reference.name;
    final symbol = reference.symbol;
    final variant = symbol == null
        ? RegExp(
            r'_(outlined|outline|rounded|sharp|two_tone)$',
          ).firstMatch(name)
        : null;
    final base = switch (symbol) {
      (style: final style, codepoint: _) when style != 'outlined' =>
        name.endsWith('_$style')
            ? name.substring(0, name.length - style.length - 1)
            : name,
      _ => variant == null ? name : name.substring(0, variant.start),
    };
    final style =
        symbol?.style ??
        switch (variant?[1]) {
          'rounded' => 'rounded',
          'sharp' => 'sharp',
          _ => 'outlined',
        };
    final filled =
        symbol == null && !const {'outlined', 'outline'}.contains(variant?[1]);
    final mappings = (request['mappings'] as Map?) ?? {};
    final override = (mappings[name] ?? mappings[base]) as String?;
    final exact = symbol == null ? base : symbolName(base, symbol.codepoint);
    final target = override ?? exact ?? base;
    final icon = makeIcon(
      target,
      style: style,
      filled: filled,
      mirrored: reference.mirrored,
    );
    final selected = (request['names'] as List?) ?? [];
    String? skipped;
    if (variant?[1] == 'two_tone') {
      skipped = 'Material Symbols has no TwoTone variant.';
    } else if (symbol != null && hasVariationArguments(reference.expression)) {
      skipped =
          'The icon uses font variations. Keep the variable font for this usage.';
    } else if (unsupportedIconArguments(reference.expression) case final names
        when names.isNotEmpty) {
      skipped =
          'The generated icon widget has no ${names.join(', ')} argument.';
    } else if (!units.containsKey(owner)) {
      skipped = 'The owning Dart library is outside the migration scope.';
    } else if ((icon == null || (exact == null && override == null)) &&
        request['codepoints'] != null) {
      skipped =
          'No exact Material Symbol "$target". Supply --map $name=SYMBOL.';
    }

    String? replacement;
    if (request['action'] == 'migrate' &&
        (selected.isEmpty || selected.contains(name)) &&
        skipped == null &&
        icon != null) {
      addIcon(icon);
      final widget = referenceFor(
        owner,
        icon.symbol,
        await iconOutput(icon.symbol),
      );
      if (directIconCall(reference.expression) case final call?) {
        // `Icon(Icons.home, size: 20)` becomes `HomeIcon(size: 20)`.
        final arguments = call.argumentList.arguments;
        final index = arguments.indexOf(reference.expression);
        final rest = index + 1 < arguments.length
            ? arguments[index + 1].offset
            : call.argumentList.rightParenthesis.offset;
        final start = call.constructorName.type.offset;
        replacement = '$widget(${unit.content.substring(rest, call.end)}';
        (edits[unit.path] ??= []).add((
          start: start,
          end: rest,
          replacement: '$widget(',
        ));
      } else {
        // Icons kept in variables or collections keep their outline as data.
        replacement = '$widget.data';
        (edits[unit.path] ??= []).add((
          start: reference.expression.offset,
          end: reference.expression.end,
          replacement: replacement,
        ));
      }
    }
    return {
      'file': p.relative(unit.path, from: root),
      'source': symbol == null ? 'icons' : 'symbols',
      'name': name,
      'symbol': target,
      'style': style,
      'filled': filled,
      'mirrored': reference.mirrored,
      'line': location.lineNumber,
      'column': location.columnNumber,
      'end_line': end.lineNumber,
      'end_column': end.columnNumber,
      if (skipped != null) 'skipped': skipped,
      if (replacement != null) 'replacement': replacement,
    };
  }

  String? symbolName(String name, int codepoint) {
    final codes = request['codepoints'] as Map?;
    if (codes == null) return name;
    final code = codepoint.toRadixString(16);
    if (codes[name] == code) return name;
    final matches = codes.keys.where((key) => codes[key] == code);
    return matches.length == 1 ? matches.single as String : null;
  }

  String referenceFor(String owner, Symbol symbol, IconOutput output) {
    final library = units[owner]!;
    final references = bindings.putIfAbsent(owner, () => {});
    return references.putIfAbsent(symbol, () {
      final libraries = units.values.where(
        (unit) => unit.libraryElement.firstFragment.source.fullName == owner,
      );
      final binding = bindIcon(
        library.unit,
        owner,
        symbol,
        output,
        libraries.map((unit) => unit.unit),
        references.values,
        libraries.map((unit) => unit.libraryFragment),
      );
      if (binding.directive case final directive?) {
        (pendingImports[owner] ??= []).add(directive);
      }
      return binding.reference;
    });
  }
}
