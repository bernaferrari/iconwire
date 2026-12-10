/// Naming, generating, and re-reading the Dart file for one icon.
library;

import 'dart:convert';

import 'package:path/path.dart' as p;

import 'model.dart';

/// The widget class for a symbol: `arrow_back` → `ArrowBackIcon`.
String className(String name) {
  final normalized = RegExp(r'^\d').hasMatch(name) ? 'icon_$name' : name;
  final base = NameCase.pascalCase.format(normalized);
  // `image` would clash with Flutter's ImageIcon, so it becomes ImageSymbolIcon.
  return takenClassNames.contains('${base}Icon')
      ? '${base}SymbolIcon'
      : '${base}Icon';
}

/// Flutter widgets and the IconWire runtime that generated names must avoid.
const takenClassNames = {
  widgetClass,
  'AnimatedIcon',
  'BackButtonIcon',
  'CloseButtonIcon',
  'DrawerButtonIcon',
  'EndDrawerButtonIcon',
  'ExpandIcon',
  'ImageIcon',
};

String generateIcon(Icon icon, String name, String pathData, String file) {
  final fields = [
    icon.name,
    icon.codepoint,
    icon.font.style,
    icon.font.filled,
    icon.font.size,
    icon.mirrored,
  ];
  final variant = [
    icon.font.style,
    if (icon.font.filled) 'filled',
    if (icon.font.size != 24) '${icon.font.size}dp',
  ].join(', ');
  final runtime = p.url.relative(runtimeFile, from: p.url.dirname(file));
  return (StringBuffer(header)
        ..writeln('$metadata${jsonEncode(fields)}')
        ..writeln('// Material Symbols are licensed under Apache-2.0.')
        ..writeln('// dart format off')
        ..writeln("import '$runtime';")
        ..writeln()
        ..writeln('/// The `${icon.name}` Material Symbol ($variant).')
        ..writeln('class $name extends $widgetClass {')
        ..writeln('  const $name({')
        ..writeln('    super.key,')
        ..writeln('    super.size,')
        ..writeln('    super.color,')
        ..writeln('    super.semanticLabel,')
        ..writeln('    super.textDirection,')
        ..writeln('  }) : super(data);')
        ..writeln()
        ..writeln('  /// The outline, for code that stores icons as values.')
        ..writeln('  static const data = $dataClass(')
        ..writeln("    '$pathData',")
        ..write(icon.mirrored ? '    matchTextDirection: true,\n' : '')
        ..writeln('  );')
        ..writeln('}'))
      .toString();
}

String readGeneratedIcon(String contents, Symbol expected, String path) {
  final lines = const LineSplitter().convert(contents);
  if (contents.startsWith(header) &&
      lines.length > 1 &&
      lines[1].startsWith(metadata)) {
    final fields = jsonDecode(lines[1].substring(metadata.length));
    final outline = RegExp(
      "^ +'([MLQCZ0-9. -]*)',\$",
      multiLine: true,
    ).firstMatch(contents)?[1];
    if (fields is List &&
        fields.length == 6 &&
        fields[1] is int &&
        outline != null) {
      final icon = Icon(
        expected.name,
        fields[1] as int,
        expected.font,
        expected.mirrored,
      );
      final name = className(icon.name);
      if (generateIcon(icon, name, outline, path) == contents) return name;
    }
  }
  throw FormatException(
    '$path already exists and differs from the generated IconWire file.',
  );
}
