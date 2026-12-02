import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/element/element.dart';

/// Match the resolved Flutter member so local classes, comments and strings
/// never become migration candidates.
FieldElement? flutterIcon(SimpleIdentifier identifier) {
  final field = staticConstant(identifier);
  final owner = field?.enclosingElement;
  const materialIconsLibraries = {
    'package:flutter/src/material/icons.dart',
    'package:material_ui/src/icons.dart',
  };
  return owner?.name == 'Icons' &&
          materialIconsLibraries.contains(owner?.library.uri.toString())
      ? field
      : null;
}

FieldElement? flutterSymbol(SimpleIdentifier identifier) {
  final field = staticConstant(identifier);
  final owner = field?.enclosingElement;
  return owner?.name == 'Symbols' &&
          owner?.library.uri.toString() ==
              'package:material_symbols_icons/symbols.dart'
      ? field
      : null;
}

FieldElement? staticConstant(SimpleIdentifier identifier) {
  final element = identifier.element;
  final field = switch (element) {
    GetterElement(variable: final FieldElement field) => field,
    FieldElement field => field,
    _ => null,
  };
  return field != null && field.isStatic && field.isConst ? field : null;
}

Expression? iconExpression(SimpleIdentifier identifier) {
  final parent = identifier.parent;
  return switch (parent) {
    PrefixedIdentifier() when identical(parent.identifier, identifier) =>
      parent,
    PropertyAccess() when identical(parent.propertyName, identifier) => parent,
    DotShorthandPropertyAccess()
        when identical(parent.propertyName, identifier) =>
      parent,
    _ => null,
  };
}
