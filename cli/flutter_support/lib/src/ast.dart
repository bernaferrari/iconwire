/// Analyzer visitors and queries over `Icon(...)` call sites.
library;

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/dart/constant/value.dart';
import 'package:analyzer/dart/element/element.dart';
import 'package:iconwire_flutter/references.dart';

import 'model.dart';

class SourceBindings extends GeneralizingAstVisitor<void> {
  final argumentLabels = <int>{};
  final declarations = <String>{};

  @override
  void visitNode(AstNode node) {
    if (node case NamedArgument(:final name)) argumentLabels.add(name.offset);
    final name = switch (node) {
      VariableDeclaration(:final name) => name,
      DeclaredIdentifier(:final name) => name,
      DeclaredVariablePattern(:final name) => name,
      FormalParameter(:final name) => name,
      FunctionDeclaration(:final name) => name,
      ClassDeclaration(:final namePart) => namePart.typeName,
      EnumDeclaration(:final namePart) => namePart.typeName,
      ExtensionTypeDeclaration(:final namePart) => namePart.typeName,
      MixinDeclaration(:final name) => name,
      TypeAlias(:final name) => name,
      MethodDeclaration(:final name) => name,
      CatchClauseParameter(:final name) => name,
      TypeParameter(:final name) => name,
      _ => null,
    };
    if (name != null) declarations.add(name.lexeme);
    super.visitNode(node);
  }
}

class IconVisitor extends RecursiveAstVisitor<void> {
  final references = <Reference>[];

  @override
  void visitSimpleIdentifier(SimpleIdentifier node) {
    final icon = flutterIcon(node);
    final field = icon ?? flutterSymbol(node);
    final expression = iconExpression(node);
    if (field != null && expression != null) {
      final value = field.computeConstantValue();
      final mirrored = iconDataField(
        value,
        'matchTextDirection',
      )?.toBoolValue();
      if (mirrored != null) {
        final codepoint = iconDataField(value, 'codePoint')?.toIntValue();
        final style = switch (iconDataField(
          value,
          'fontFamily',
        )?.toStringValue()) {
          'MaterialSymbolsOutlined' => 'outlined',
          'MaterialSymbolsRounded' => 'rounded',
          'MaterialSymbolsSharp' => 'sharp',
          _ => null,
        };
        if (icon == null && (style == null || codepoint == null)) return;
        references.add((
          expression: expression,
          name: node.name,
          mirrored: mirrored,
          symbol: icon == null ? (style: style!, codepoint: codepoint!) : null,
        ));
      }
    }
  }
}

DartObject? iconDataField(DartObject? value, String name) {
  // Analyzer stores inherited constant fields in the superclass object.
  for (
    var instance = value;
    instance != null;
    instance = instance.getField('(super)')
  ) {
    final field = instance.getField(name);
    if (field != null) return field;
  }
  return null;
}

bool hasVariationArguments(Expression expression) {
  AstNode? parent = expression.parent;
  while (parent is Expression) {
    parent = parent.parent;
  }
  return parent is ArgumentList &&
      parent.arguments.whereType<NamedArgument>().any(
        (argument) => const {
          'fill',
          'weight',
          'grade',
          'opticalSize',
        }.contains(argument.name.lexeme),
      );
}

/// Named arguments of the enclosing `Icon(...)` that icon widgets lack.
List<String> unsupportedIconArguments(Expression expression) {
  AstNode? parent = expression.parent;
  while (parent is Expression) {
    parent = parent.parent;
  }
  final call = parent?.parent;
  if (parent is! ArgumentList ||
      call is! InstanceCreationExpression ||
      !isFlutterIcon(call)) {
    return const [];
  }
  return [
    for (final argument in parent.arguments.whereType<NamedArgument>())
      if (!supportedIconArguments.contains(argument.name.lexeme))
        argument.name.lexeme,
  ];
}

/// The `Icon(...)` call whose icon argument is exactly [expression].
InstanceCreationExpression? directIconCall(Expression expression) {
  final arguments = expression.parent;
  final call = arguments?.parent;
  return arguments is ArgumentList &&
          call is InstanceCreationExpression &&
          isFlutterIcon(call) &&
          identical(
            arguments.arguments.whereType<Expression>().firstOrNull,
            expression,
          )
      ? call
      : null;
}

bool isFlutterIcon(InstanceCreationExpression call) {
  final element = call.constructorName.type.element;
  return call.constructorName.name == null &&
      element is ClassElement &&
      element.name == 'Icon' &&
      element.library.uri.toString() == 'package:flutter/src/widgets/icon.dart';
}

/// Find the argument list before resolution, then verify the constructor's identity
/// in the resolved AST. Unrelated insertions only need the library's import scope.
ArgumentList? enclosingIconArguments(CompilationUnit unit, int start, int end) {
  for (
    var node = unit.nodeCovering(offset: start, length: end - start);
    node != null;
    node = node.parent
  ) {
    if (node is! ArgumentList) continue;
    final call = node.parent;
    final name = switch (call) {
      MethodInvocation() => call.methodName.name,
      InstanceCreationExpression() => call.constructorName.type.endToken.lexeme,
      _ => null,
    };
    if (name != 'Icon') continue;
    final argument = node.arguments.whereType<Expression>().firstOrNull;
    final first = argument?.offset ?? node.leftParenthesis.end;
    final last =
        argument?.end ??
        node.arguments.firstOrNull?.offset ??
        node.rightParenthesis.offset;
    if (start >= first && end <= last) return node;
  }
  return null;
}

/// Finds `Icon(x)` calls whose icon is now SymbolIconData.
class SymbolIconCalls extends RecursiveAstVisitor<void> {
  final String runtime;
  final calls = <InstanceCreationExpression>[];
  SymbolIconCalls(this.runtime);

  @override
  void visitInstanceCreationExpression(InstanceCreationExpression node) {
    final icon = node.argumentList.arguments
        .whereType<Expression>()
        .firstOrNull;
    final type = icon?.staticType?.element;
    if (isFlutterIcon(node) &&
        type?.name == dataClass &&
        type?.library?.firstFragment.source.fullName == runtime) {
      calls.add(node);
    }
    super.visitInstanceCreationExpression(node);
  }
}
